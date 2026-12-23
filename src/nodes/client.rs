use super::workers::Workers;
use super::{CONTROL, HEARTBEAT, IO_TIMEOUT, LIMIT, Live, MAX_FRAME, Report, Request, token};
use crate::coding::{Call, smelt};
use anyhow::{Context, Result, bail, ensure};
use futures_util::{SinkExt, StreamExt, stream::FuturesUnordered};
use serde::Deserialize;
use serde_json::{Value, json};
use smelt_control::SessionError;
use std::{
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};
use tokio::time::{Instant, sleep, timeout};
use tokio_tungstenite::{
    connect_async_with_config,
    tungstenite::{
        Message, client::IntoClientRequest, http::header::AUTHORIZATION, protocol::WebSocketConfig,
    },
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    url: String,
    key_env: String,
    #[serde(default)]
    allow_control: bool,
    smelt: Option<PathBuf>,
    /// Each folder directly inside is a project that can be launched.
    projects: Option<PathBuf>,
}

fn validate_url(url: &str) -> Result<()> {
    let uri: axum::http::Uri = url.parse()?;
    let local = matches!(uri.host(), Some("127.0.0.1" | "[::1]"));
    ensure!(
        uri.scheme_str() == Some("wss") || (local && uri.scheme_str() == Some("ws")),
        "node requires wss:// (ws:// only on loopback)"
    );
    ensure!(
        uri.query().is_none() && uri.authority().is_some_and(|a| !a.as_str().contains('@')),
        "credentials must not be in node URL"
    );
    Ok(())
}

pub async fn run(root: &Path) -> Result<()> {
    let config: Config =
        serde_json::from_slice(&std::fs::read(root.join("node.json")).context("read node.json")?)?;
    validate_url(&config.url)?;
    let mut auth = token(&config.key_env)?.parse::<axum::http::HeaderValue>()?;
    auth.set_sensitive(true);
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    let workers = Arc::new(Workers::new(
        root,
        config.smelt.as_deref().unwrap_or(Path::new("smelt")),
        &config.key_env,
        config.projects.as_deref(),
    )?);
    let mut delay = 1;
    loop {
        let start = Instant::now();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => return Ok(()),
            result = session(&config, &auth, &workers) => if let Err(err) = result {
                eprintln!("node: {err:#}");
            }
        }
        if start.elapsed() > 2 * HEARTBEAT {
            delay = 1;
        }
        tokio::select! {
            _ = tokio::signal::ctrl_c() => return Ok(()),
            _ = sleep(Duration::from_secs(delay)) => {}
        }
        delay = (delay * 2).min(30);
    }
}

#[test]
fn node_tokens_require_tls_outside_loopback() {
    assert!(validate_url("ws://dev.local/api/nodes/dev/v1").is_err());
    assert!(validate_url("ws://127.0.0.1@dev.local/api/nodes/dev/v1").is_err());
    assert!(validate_url("wss://dev.local/api/nodes/dev/v1?key=bad").is_err());
    assert!(validate_url("wss://dev.local/api/nodes/dev/v1").is_ok());
    assert!(validate_url("ws://127.0.0.1:18791/api/nodes/dev/v1").is_ok());
}

/// What this node agrees to run, whatever the gateway sends.
fn admit(call: Value, allow_control: bool, running: usize) -> Result<Call> {
    let call: Call = serde_json::from_value(call)
        .ok()
        .context("unknown request; update and restart the node")?;
    ensure!(allow_control || !call.is_write(), "node is read-only");
    call.validate()?;
    ensure!(running < LIMIT, "node busy");
    Ok(call)
}

async fn perform(workers: Arc<Workers>, call: Call) -> Result<Value, SessionError> {
    // Dropping a call never undoes work that smelt already accepted.
    let limit = call.timeout();
    let work = async move {
        match call {
            Call::Projects => Ok(json!(workers.projects().map_err(refused)?)),
            Call::LaunchStatus { project, request } => {
                let target = workers.status(&project, &request).map_err(refused)?;
                Ok(json!(target))
            }
            // A launch outlives the connection, so a reconnect can look up its outcome.
            Call::Start { project, request } => {
                let target = tokio::spawn(async move { workers.start(&project, &request).await })
                    .await
                    .map_err(|e| refused(e.into()))?
                    .map_err(refused)?;
                Ok(json!(target))
            }
            Call::Read { target, read } => smelt::read(target, read).await,
            Call::Control {
                target,
                request,
                change,
            } => smelt::change(target, request, change).await,
            Call::Answer {
                target,
                request,
                allow,
                signature,
            } => smelt::answer(target, request, allow, signature).await,
        }
    };
    timeout(limit, work)
        .await
        .unwrap_or_else(|_| Err("timed out; outcome unknown".into()))
}

fn refused(error: anyhow::Error) -> SessionError {
    error.to_string().into()
}

async fn session(
    config: &Config,
    auth: &axum::http::HeaderValue,
    workers: &Arc<Workers>,
) -> Result<()> {
    let mut request = config.url.as_str().into_client_request()?;
    request.headers_mut().insert(AUTHORIZATION, auth.clone());
    if config.allow_control {
        request.headers_mut().insert(CONTROL, "1".parse()?);
    }
    let options = WebSocketConfig::default()
        .max_message_size(Some(MAX_FRAME))
        .max_frame_size(Some(MAX_FRAME));
    let (mut socket, _) = timeout(
        IO_TIMEOUT,
        connect_async_with_config(request, Some(options), false),
    )
    .await??;
    eprintln!("node: connected");
    let mut inventory = smelt_control::watch();
    let mut calls = FuturesUnordered::new();
    let mut seen = Instant::now();
    loop {
        let report = tokio::select! {
            _ = tokio::time::sleep_until(seen + 3 * HEARTBEAT) => bail!("gateway heartbeat timeout"),
            live = inventory.changed() => {
                let live = live.map_err(anyhow::Error::msg)?.clone();
                Report::Live(Live {
                    sessions: live.sessions.into_iter().map(Into::into).collect(),
                    incompatible: live.incompatible,
                })
            }
            Some(reply) = calls.next() => reply,
            frame = socket.next() => {
                seen = Instant::now();
                let data = match frame.transpose()? {
                    None | Some(Message::Close(_)) => return Ok(()),
                    Some(Message::Text(data)) => data,
                    Some(Message::Ping(_)) => { timeout(IO_TIMEOUT, socket.flush()).await??; continue; }
                    Some(Message::Pong(_)) => continue,
                    _ => bail!("unexpected frame"),
                };
                let Request { id, call } = serde_json::from_str(&data)?;
                match admit(call, config.allow_control, calls.len()) {
                    Ok(call) => {
                        let workers = workers.clone();
                        calls.push(async move { Report::Reply { id, result: perform(workers, call).await } });
                        continue;
                    }
                    Err(error) => Report::Reply { id, result: Err(refused(error)) },
                }
            }
        };
        let mut data = serde_json::to_string(&report)?;
        if data.len() > MAX_FRAME {
            let Report::Reply { id, .. } = report else {
                bail!("too many live sessions to report");
            };
            let result = Err("response exceeds the node frame limit".into());
            data = serde_json::to_string(&Report::Reply { id, result })?;
        }
        timeout(IO_TIMEOUT, socket.send(Message::Text(data.into()))).await??;
    }
}
