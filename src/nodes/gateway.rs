use super::{CONTROL, HEARTBEAT, IO_TIMEOUT, LIMIT, Live, MAX_FRAME, Report, Request, token};
use crate::{Shared, coding::Call};
use anyhow::{Context, Result, bail, ensure};
use axum::{
    extract::{
        Path, State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    http::{
        HeaderMap, StatusCode,
        header::{AUTHORIZATION, ORIGIN},
    },
    response::{IntoResponse, Response},
};
use serde::{Deserialize, de::DeserializeOwned};
use serde_json::Value;
use smelt_control::SessionError;
use std::{
    collections::{BTreeMap, HashMap},
    sync::{Arc, Mutex},
};
use tokio::{
    sync::{mpsc, oneshot, watch},
    time::{Instant, interval, timeout},
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Access {
    pub key_env: String,
    #[serde(default)]
    pub allow_control: bool,
    pub approval_key_file: Option<std::path::PathBuf>,
}

#[derive(Default)]
pub struct Registry(BTreeMap<String, Node>);
struct Node {
    authorization: String,
    allow_control: bool,
    approval_seed: Option<String>,
    link: Mutex<Option<Link>>,
}
struct Link {
    inventory: watch::Receiver<Option<Arc<Live>>>,
    tx: mpsc::Sender<Job>,
    control: bool,
}
type Answer = oneshot::Sender<Result<Value, SessionError>>;
struct Job {
    call: Call,
    answer: Answer,
}

impl Registry {
    pub fn new(config: &BTreeMap<String, Access>) -> Result<Self> {
        let mut nodes = BTreeMap::new();
        for (name, access) in config {
            ensure!(
                !name.is_empty()
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b)),
                "invalid node name"
            );
            let authorization = token(&access.key_env).with_context(|| format!("node {name}"))?;
            ensure!(
                !nodes
                    .values()
                    .any(|n: &Node| n.authorization == authorization),
                "each node needs a different key"
            );
            nodes.insert(
                name.clone(),
                Node {
                    authorization,
                    allow_control: access.allow_control,
                    approval_seed: access
                        .approval_key_file
                        .as_ref()
                        .map(|path| {
                            ensure!(
                                access.allow_control && path.is_absolute(),
                                "approval key requires control and an absolute file path"
                            );
                            let seed =
                                std::fs::read_to_string(path).context("read approval key")?;
                            smelt_control::public_key(&seed)
                                .map_err(|e| anyhow::anyhow!("approval key: {e}"))?;
                            Ok(seed)
                        })
                        .transpose()?,
                    link: Mutex::default(),
                },
            );
        }
        Ok(Self(nodes))
    }
    #[cfg(test)]
    pub fn test_node(name: &str, key: &str) -> Self {
        Self(BTreeMap::from([(
            name.to_owned(),
            Node {
                authorization: format!("Bearer {key}"),
                allow_control: true,
                approval_seed: None,
                link: Mutex::default(),
            },
        )]))
    }
    #[cfg(test)]
    pub fn with_approval_seed(mut self, name: &str, seed: String) -> Self {
        self.0.get_mut(name).unwrap().approval_seed = Some(seed);
        self
    }
    pub fn can_sign(&self, name: &str) -> bool {
        self.0.get(name).is_some_and(|n| n.approval_seed.is_some())
    }
    pub fn sign(
        &self,
        name: &str,
        session: &str,
        request: &smelt_control::Request,
        allow: bool,
    ) -> Result<String> {
        let node = self.0.get(name).context("unknown node")?;
        let seed = node.approval_seed.as_ref().context("approvals disabled")?;
        smelt_control::sign(seed, session, request, allow).map_err(anyhow::Error::msg)
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }
    /// What a node last reported.
    pub fn inventory(&self, name: &str) -> Result<Arc<Live>> {
        let link = self.0.get(name).context("unknown node")?.link.lock();
        let link = link.unwrap();
        let live = link.as_ref().context("node offline")?.inventory.borrow();
        live.clone().context("node still connecting")
    }
    pub fn control_enabled(&self) -> bool {
        self.0.values().any(|n| n.allow_control)
    }
    pub fn can_control(&self, name: &str) -> bool {
        self.0
            .get(name)
            .is_some_and(|n| n.link.lock().unwrap().as_ref().is_some_and(|l| l.control))
    }

    pub async fn call<T: DeserializeOwned>(&self, name: &str, call: Call) -> Result<T> {
        let node = self.0.get(name).context("unknown node")?;
        let wait = call.timeout();
        let (answer, rx) = oneshot::channel();
        {
            let link = node.link.lock().unwrap();
            let link = link.as_ref().context("node offline")?;
            ensure!(link.control || !call.is_write(), "node is read-only");
            link.tx
                .try_send(Job { call, answer })
                .map_err(|_| anyhow::anyhow!("node busy or offline"))?;
        }
        // A lost reply is not permission to repeat a write on a new connection.
        let reply = timeout(wait, rx)
            .await
            .context("node timed out; outcome unknown, do not retry automatically")?
            .context("node disconnected; outcome unknown, do not retry automatically")?
            .map_err(anyhow::Error::new)?;
        serde_json::from_value(reply).context("unexpected node reply; outcome unknown")
    }
}

pub async fn connect(
    State(app): State<Shared>,
    Path(name): Path<String>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Response {
    let Some(node) = app.nodes.0.get(&name) else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if headers.contains_key(ORIGIN)
        || !headers.get(AUTHORIZATION).is_some_and(|h| {
            constant_time_eq::constant_time_eq(h.as_bytes(), node.authorization.as_bytes())
        })
    {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    let control = node.allow_control && headers.get(CONTROL).is_some_and(|h| h == "1");
    ws.max_message_size(MAX_FRAME)
        .max_frame_size(MAX_FRAME)
        .on_upgrade(move |socket| async move {
            let node = &app.nodes.0[&name];
            let (tx, rx) = mpsc::channel(LIMIT);
            let (updates, inventory) = watch::channel(None);
            {
                let mut link = node.link.lock().unwrap();
                if link.is_some() {
                    return;
                }
                *link = Some(Link {
                    tx,
                    control,
                    inventory: inventory.clone(),
                });
            }
            eprintln!("node {name} connected (control: {control})");
            let result = tokio::select! {
                result = serve(socket, rx, updates) => result,
                _ = crate::coding::observe(&app, &name, inventory) => Ok(()),
            };
            app.coding.confirmations.clear_node(&app, &name);
            *node.link.lock().unwrap() = None;
            eprintln!(
                "node {name} disconnected: {}",
                result
                    .err()
                    .map_or_else(|| "closed".into(), |e| e.to_string())
            );
        })
}

async fn serve(
    mut socket: WebSocket,
    mut jobs: mpsc::Receiver<Job>,
    updates: watch::Sender<Option<Arc<Live>>>,
) -> Result<()> {
    let mut pending = HashMap::<u64, Answer>::new();
    let mut id = 0;
    let mut tick = interval(HEARTBEAT);
    let mut seen = Instant::now();
    loop {
        let message = tokio::select! {
            _ = tick.tick() => {
                ensure!(seen.elapsed() < 3 * HEARTBEAT, "heartbeat timeout");
                pending.retain(|_, answer| !answer.is_closed());
                Message::Ping(Default::default())
            }
            Some(job) = jobs.recv() => {
                if job.answer.is_closed() {continue;}
                if pending.len() >= LIMIT {
                    let _ = job.answer.send(Err("too many pending requests".into()));
                    continue;
                }
                id += 1;
                let request = serde_json::to_string(&Request {id, call:job.call})?;
                if request.len() > MAX_FRAME {
                    let _ = job.answer.send(Err("request too large".into()));
                    continue;
                }
                pending.insert(id, job.answer);
                Message::Text(request.into())
            }
            frame = socket.recv() => {
                seen = Instant::now();
                match frame.transpose()? {
                    None | Some(Message::Close(_)) => return Ok(()),
                    Some(Message::Text(data)) => {
                        match serde_json::from_str(&data)? {
                            Report::Live(live) => {
                                updates.send_replace(Some(live.into()));
                            }
                            Report::Reply { id, result } => {
                                if let Some(answer) = pending.remove(&id) {
                                    let _ = answer.send(result);
                                }
                            }
                        }
                    }
                    Some(Message::Binary(_)) => bail!("unexpected binary frame"),
                    _ => {}
                }
                continue;
            }
        };
        timeout(IO_TIMEOUT, socket.send(message)).await??;
    }
}
