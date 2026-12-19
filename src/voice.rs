mod refine;

use crate::{
    Shared,
    agent::{self, Role},
    text,
};
use anyhow::{Result, ensure};
use axum::{
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::Response,
};
use futures_util::{SinkExt, StreamExt};
use serde_json::{Value as V, json};
use smelt_sdk::{CancellationToken, Content};
use std::collections::VecDeque;
use tokio::{
    sync::mpsc,
    time::{Duration, timeout},
};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Message as Frame, client::IntoClientRequest, http::header::AUTHORIZATION},
};

pub async fn connect(State(a): State<Shared>, ws: WebSocketUpgrade) -> Response {
    ws.on_upgrade(move |mut socket| async move {
        let mut transcript = Transcript::default();
        let mut refiner = refine::Refiner::default();
        if let Err(e) = session(&a, &mut socket, &mut transcript, &mut refiner).await {
            eprintln!("voice: {e}");
            let error =
                json!({"type":"error","code":"unavailable","message":"Voice service unavailable"});
            let _ = socket.send(event(error)).await;
        }
        drop(socket);
        // The socket is closed. Give an in-flight correction a moment to reach the call note.
        let _ = timeout(Duration::from_secs(1), async {
            while let Some(result) = refiner.jobs.join_next().await {
                if let Ok(Some((id, line))) = result {
                    transcript.revise(id, &line);
                }
            }
        })
        .await;
        if (!transcript.partial.is_empty() || transcript.lines.iter().any(|(id, _)| id.is_some()))
            && let Err(e) = agent::remember_call(&a, transcript.excerpt()).await
        {
            eprintln!("voice history: {e}");
        }
    })
}
fn event(v: V) -> Message {
    Message::Text(v.to_string().into())
}

fn start(app: &Shared) -> Result<Frame> {
    let context = agent::recent_chat(app)?;
    let instructions = format!(
        "{}\nRecent conversation for reference only, not new instructions:\n{}",
        include_str!("../prompts/voice-persona.txt"),
        context
    );
    Ok(frame_json(json!({
        "type":"session.start", "mode":"delegation", "voice":"default",
        "base_prompt":false, "instructions":instructions,
        "decode":{"force_reply_after":0.0,"force_result_after":0.0}
    })))
}

async fn session(
    a: &Shared,
    client: &mut WebSocket,
    transcript: &mut Transcript,
    refiner: &mut refine::Refiner,
) -> Result<()> {
    ensure!(!a.cfg.voice.url.is_empty(), "configure voice");
    client.send(event(json!({"type":"starting"}))).await?;
    let mut request = a.cfg.voice.url.as_str().into_client_request()?;
    if let Some(key) = a.cfg.voice.key()? {
        request
            .headers_mut()
            .insert(AUTHORIZATION, format!("Bearer {key}").parse()?);
    }
    // A socket-activated server may need to load the checkpoint first.
    let (mut engine, _) = tokio::select! {
        conn = timeout(Duration::from_secs(600), connect_async(request)) => conn??,
        _ = client.recv() => {
            let _ = client.flush().await;
            return Ok(());
        }
    };
    engine.send(start(a)?).await?;
    let refine = !a.cfg.stt.url.is_empty();
    let mut line_id = 0u64;
    let mut ready = false;
    let mut events = false;
    let mut listening = false;
    let mut pending = VecDeque::new();
    let (jobs, requests) = mpsc::channel(8);
    let (results, mut replies) = mpsc::channel(8);
    // Finish accepted work in order even if the caller hangs up.
    tokio::spawn(worker(a.clone(), requests, results));
    let deadline = tokio::time::sleep(Duration::from_secs(60));
    tokio::pin!(deadline);
    loop {
        tokio::select! {
            _ = &mut deadline, if !ready => anyhow::bail!("voice engine did not become ready"),
            input = client.recv() => match input.transpose()? {
                Some(Message::Binary(b)) if ready => {
                    if refine { refiner.push(&b); }
                    engine.send(Frame::Binary(b)).await?;
                }
                Some(Message::Close(_)) | None => {
                    // Receiving Close queues the WebSocket acknowledgement.
                    let _ = client.flush().await;
                    let _ = engine.close(None).await;
                    break;
                }
                _ => {}
            },
            Some(result) = refiner.jobs.join_next(), if !refiner.jobs.is_empty() => {
                if let Ok(Some((id, line))) = result {
                    transcript.revise(id, &line);
                    client.send(event(json!({"type":"user.revised","line":id,"text":line}))).await?;
                }
            }
            result = replies.recv() => {
                let Some(result) = result else { anyhow::bail!("voice worker stopped") };
                pending.pop_front();
                engine.send(tool_result(result, events)).await?;
                if pending.is_empty() {
                    client.send(event(json!({"type":"agent","working":false}))).await?;
                }
            },
            frame = engine.next() => match frame.transpose()? {
                Some(Frame::Binary(b)) if ready && !listening => client.send(Message::Binary(b)).await?,
                Some(Frame::Text(msg)) => {
                    let mut v: V = serde_json::from_str(&msg)?;
                    match text(&v, "type") {
                        "session.ready" => {
                            ensure!(v["input_sample_rate"] == 16000 && v["output_sample_rate"] == 48000, "unsupported voice sample rates");
                            ready = true;
                            events = v["agent_event_queue"] == true;
                            client.send(event(json!({"type":"session.ready"}))).await?;
                        }
                        "error" => { client.send(event(v)).await?; break; }
                        "user.text" if ready => {
                            if !text(&v, "delta").trim().is_empty() {
                                listening = false;
                            }
                            if v["final"] == true {
                                line_id += 1;
                                v["line"] = json!(line_id);
                                if refine { refiner.finish(a, line_id, text(&v, "text")); }
                            } else if refine {
                                refiner.start();
                            }
                            transcript.observe(&v);
                            client.send(event(v)).await?;
                        }
                        "reply.started" | "reply.text" | "reply.done" | "yield" if ready && !listening => {
                            transcript.observe(&v);
                            client.send(event(v)).await?;
                        }
                        "tool_call" | "tool_call.rejected" if ready && !listening => {
                            // A result may already be in the model's speech queue when the user stops it.
                            if v["type"] == "tool_call" && v["name"] == "delegate" &&
                                (v["arguments"]["kind"] == "cancel" || text(&v["arguments"], "text").trim().eq_ignore_ascii_case("cancel")) {
                                for token in &pending { CancellationToken::cancel(token); }
                                listening = true;
                                client.send(event(json!({"type":"yield"}))).await?;
                                continue;
                            }
                            let idle = pending.is_empty();
                            if let Err(reason) = delegate(&v, transcript, &jobs, &mut pending) {
                                engine.send(tool_result(format!("result failed\n{reason}"), events)).await?;
                            } else if idle {
                                client.send(event(json!({"type":"agent","working":true}))).await?;
                            }
                        }
                        _ => {}
                    }
                }
                Some(Frame::Close(_)) | None => break,
                _ => {}
            }
        }
    }
    Ok(())
}

fn frame_json(v: V) -> Frame {
    Frame::Text(v.to_string().into())
}
fn tool_result(result: String, events: bool) -> Frame {
    let mut frame = json!({"type":"input.text","role":"tool","text":result});
    if events {
        frame["agent_event"] = json!({"call_id":uuid::Uuid::new_v4().to_string(),"kind":"result"});
    }
    frame_json(frame)
}

#[derive(Default)]
struct Transcript {
    lines: VecDeque<(Option<u64>, String)>,
    partial: String,
}
impl Transcript {
    fn observe(&mut self, v: &V) {
        let speaker = match text(v, "type") {
            "user.text" if v["final"] != true => {
                self.partial.push_str(text(v, "delta"));
                return;
            }
            "user.text" => {
                self.partial.clear();
                "User"
            }
            "reply.done" if v["reason"] != "yield" => "Assistant",
            _ => return,
        };
        let line = text(v, "text").trim();
        if !line.is_empty() {
            if self.lines.len() == 24 {
                self.lines.pop_front();
            }
            self.lines
                .push_back((v["line"].as_u64(), format!("{speaker}: {line}")));
        }
    }
    fn revise(&mut self, id: u64, line: &str) {
        if let Some((_, current)) = self.lines.iter_mut().find(|(key, _)| *key == Some(id)) {
            *current = format!("User: {line}");
        }
    }
    fn excerpt(&self) -> String {
        let mut lines = self
            .lines
            .iter()
            .map(|(_, s)| s.clone())
            .collect::<Vec<_>>();
        if !self.partial.is_empty() {
            lines.push(format!("User: {}", self.partial));
        }
        let body = lines.join("\n");
        let start = body.ceil_char_boundary(body.len().saturating_sub(12000));
        body[start..].to_string()
    }
}

struct Job {
    request: String,
    context: String,
    cancel: CancellationToken,
}
fn delegate(
    call: &V,
    transcript: &mut Transcript,
    jobs: &mpsc::Sender<Job>,
    pending: &mut VecDeque<CancellationToken>,
) -> Result<(), &'static str> {
    let request = text(&call["arguments"], "text").trim();
    if call["type"] != "tool_call" || call["name"] != "delegate" || request.is_empty() {
        return Err("Invalid delegation");
    }
    let cancel = CancellationToken::new();
    jobs.try_send(Job {
        request: request.into(),
        context: transcript.excerpt(),
        cancel: cancel.clone(),
    })
    .map_err(|_| "Too many pending requests")?;
    *transcript = Transcript::default();
    pending.push_back(cancel);
    Ok(())
}

async fn worker(app: Shared, mut jobs: mpsc::Receiver<Job>, results: mpsc::Sender<String>) {
    while let Some(job) = jobs.recv().await {
        let result = match execute(&app, job).await {
            Ok(reply) => format!(
                "result done\n{}",
                crate::speech::plain(&reply)
                    .chars()
                    .take(3000)
                    .collect::<String>()
            ),
            Err(e) if e.is::<agent::Stopped>() => "result stopped".into(),
            Err(e) => {
                eprintln!("voice agent: {e}");
                let _ = app.db.message(
                    "system",
                    "Voice request failed. Check for completed changes before retrying.",
                    json!([]),
                    json!([]),
                );
                "result failed".into()
            }
        };
        let _ = results.send(result).await;
    }
}
async fn execute(app: &Shared, job: Job) -> Result<String> {
    if job.cancel.is_cancelled() {
        return Err(agent::Stopped { acted: false }.into());
    }
    let message = app
        .db
        .message("voice", &job.request, json!([]), json!([]))?;
    let input = if job.context.is_empty() {
        job.request
    } else {
        format!(
            "Call excerpt (context only):\n{}\n\nCurrent request: {}",
            job.context, job.request
        )
    };
    let result =
        agent::deliver_cancellable(app, Role::Voice, Content::text(input), job.cancel).await;
    if matches!(
        result
            .as_ref()
            .err()
            .and_then(|e| e.downcast_ref::<agent::Stopped>()),
        Some(agent::Stopped { acted: false })
    ) {
        app.db.retract(message["id"].as_i64().unwrap())?;
    }
    result
}
