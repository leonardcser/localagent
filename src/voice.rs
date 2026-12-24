mod consent;
mod handoff;
mod log;
mod pause;
mod refine;
mod requests;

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
use requests::{Requests, State as Status};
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
            eprintln!("voice: {e:#}");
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

/// Adds what the agent can do to the prompt the voice model was trained on, which
/// teaches it when to delegate. `instructions` would replace that prompt.
///
/// The call starts without earlier chat, which the agent has. Shown past requests
/// or replies, the voice model repeats them as if they were new.
fn start() -> Frame {
    frame_json(json!({
        "type":"session.start", "mode":"delegation", "voice":"default",
        "scene_instructions":include_str!("../prompts/voice-persona.txt").trim(),
        // The call log then holds the prompt the model really got.
        "show_prompt":true,
        // The end of a reply then means that the user heard it.
        "playback_feedback":true,
        // The model decides when to speak. Talking over it always stops it.
        "decode":{"force_reply_after":0.0,"force_result_after":0.0,"force_yield_after":1.5}
    }))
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
    engine.send(start()).await?;
    let refine = !a.cfg.stt.url.is_empty();
    let mut line_id = 0u64;
    let mut ready = false;
    let mut requests = Requests::default();
    let mut handoff = handoff::Handoff::default();
    let mut log = log::Log::open(&a.root);
    let (jobs, queue) = mpsc::channel(8);
    let (updates, mut progress) = mpsc::channel(8);
    let mut coding = a.coding.updates.subscribe();
    let mut cards = a.coding.confirmations.subscribe();
    // Cards from before the call are on its screen too.
    cards.mark_changed();
    // Finish accepted work in order even if the caller hangs up.
    tokio::spawn(worker(a.clone(), queue, updates));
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
                Some(Message::Text(msg)) if ready => {
                    let v: V = serde_json::from_str(&msg)?;
                    if v["type"] == "playback.drained" {
                        log.write("browser", &v);
                        engine.send(drained(&v["id"])).await?;
                    }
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
                    let v = json!({"type":"user.revised","line":id,"text":line});
                    log.write("gateway", &v);
                    client.send(event(v)).await?;
                }
            }
            Some(result) = handoff.checks.join_next(), if !handoff.checks.is_empty() => {
                if let Ok(Some(request)) = result && !requests.is_answer(&request) {
                    log.write("gateway", &json!({"type":"request.recovered","text":request}));
                    transcript.handed_over(&request);
                    submit(&mut requests, &jobs, &request);
                }
            }
            update = progress.recv() => match update {
                Some(Update::Working(id)) => requests.working(id),
                Some(Update::Finished(id, status, reply)) => requests.finish(id, status, &reply),
                None => anyhow::bail!("voice worker stopped"),
            },
            Ok(notice) = coding.recv() => requests.announce(crate::coding::headline(&notice), &notice),
            Ok(()) = cards.changed(), if ready => requests.confirm(a.coding.confirmations.spoken()),
            frame = engine.next() => match frame.transpose()? {
                Some(Frame::Binary(b)) if ready && !requests.quiet => client.send(Message::Binary(b)).await?,
                Some(Frame::Text(msg)) => {
                    let mut v: V = serde_json::from_str(&msg)?;
                    log.write("engine", &v);
                    handoff.observe(&v);
                    if let Some(end) = requests.observe(&v) {
                        log.write("gateway", &json!({"type":"result.spoken","end":end}));
                    }
                    match text(&v, "type") {
                        "session.ready" => {
                            ensure!(v["input_sample_rate"] == 16000 && v["output_sample_rate"] == 48000, "unsupported voice sample rates");
                            ensure!(v["result_speech"] == true && v["agent_event_queue"] == true, "voice engine cannot speak results");
                            ready = true;
                            client.send(event(json!({"type":"session.ready"}))).await?;
                        }
                        "error" => {
                            eprintln!("voice engine: {}", text(&v, "message"));
                            client.send(event(v)).await?;
                            break;
                        }
                        "user.text" if ready => {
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
                        // Nothing is playing, so the browser has nothing to confirm.
                        "audio.end" if requests.quiet => engine.send(drained(&v["id"])).await?,
                        "reply.started" | "reply.text" | "reply.done" | "yield" | "audio.end" if ready && !requests.quiet => {
                            transcript.observe(&v);
                            client.send(event(v)).await?;
                        }
                        "tool_call" if ready && !requests.quiet => {
                            let args = &v["arguments"];
                            let request = text(args, "text").trim();
                            if v["name"] != "delegate" {
                                requests.reject("Invalid delegation");
                            } else if cancels(args) {
                                requests.cancel();
                                client.send(event(json!({"type":"yield"}))).await?;
                            } else if request.is_empty() {
                                requests.reject("Invalid delegation");
                            } else if requests.is_answer(request) {
                                log.write("gateway", &json!({"type":"answer.relayed"}));
                            } else {
                                transcript.handed_over(request);
                                submit(&mut requests, &jobs, request);
                            }
                        }
                        "tool_call.rejected" if ready && !requests.quiet => requests.reject("Invalid delegation"),
                        _ => {}
                    }
                }
                Some(Frame::Close(_)) | None => {
                    log.write("gateway", &json!({"type":"engine.closed"}));
                    anyhow::bail!("the engine ended the call");
                }
                _ => {}
            }
        }
        if let Some((card, allow)) = requests.decision() {
            handoff.settle();
            log.write(
                "gateway",
                &json!({"type":"confirmation.answered","allow":allow}),
            );
            // A tap or the time limit can settle the card first.
            if let Err(e) = crate::coding::answer(a, &card, allow) {
                eprintln!("voice confirmation: {e}");
            }
        }
        // Microphone audio keeps this loop turning, so nothing here needs a timer.
        if handoff.due() {
            handoff.check(a, transcript.recent());
        }
        if let Some(v) = requests.due() {
            log.write("gateway", &v);
            engine.send(frame_json(v)).await?;
        }
        if let Some(v) = requests.update() {
            log.write("gateway", &v);
            client.send(event(v)).await?;
        }
    }
    Ok(())
}

/// Queues work for the agent.
fn submit(requests: &mut Requests, jobs: &mpsc::Sender<Job>, request: &str) {
    let (id, cancel) = requests.add(request);
    let job = Job {
        id,
        request: request.into(),
        cancel,
    };
    if jobs.try_send(job).is_err() {
        requests.finish(id, Status::Failed, "Too many pending requests");
    }
}

fn frame_json(v: V) -> Frame {
    Frame::Text(v.to_string().into())
}
/// The voice model cancels with the kind of its call, or in one word.
fn cancels(args: &V) -> bool {
    args["kind"] == "cancel" || text(args, "text").trim().eq_ignore_ascii_case("cancel")
}

fn drained(id: &V) -> Frame {
    frame_json(json!({"type":"playback.drained","id":id}))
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
            self.push(v["line"].as_u64(), format!("{speaker}: {line}"));
        }
    }
    /// Captions can arrive after the request they belong to.
    fn handed_over(&mut self, request: &str) {
        self.push(None, format!("Handed to the agent: {request}"));
    }
    fn push(&mut self, id: Option<u64>, line: String) {
        if self.lines.len() == 24 {
            self.lines.pop_front();
        }
        self.lines.push_back((id, line));
    }
    fn revise(&mut self, id: u64, line: &str) {
        if let Some((_, current)) = self.lines.iter_mut().find(|(key, _)| *key == Some(id)) {
            *current = format!("User: {line}");
        }
    }
    /// The last few lines, for what the user's last words refer to.
    fn recent(&self) -> String {
        let lines = self.lines.iter().map(|(_, line)| line.as_str());
        let skip = self.lines.len().saturating_sub(10);
        lines.skip(skip).collect::<Vec<_>>().join("\n")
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
    id: u64,
    request: String,
    cancel: CancellationToken,
}
enum Update {
    Working(u64),
    Finished(u64, Status, String),
}

async fn worker(app: Shared, mut jobs: mpsc::Receiver<Job>, updates: mpsc::Sender<Update>) {
    while let Some(job) = jobs.recv().await {
        let id = job.id;
        let _ = updates.send(Update::Working(id)).await;
        let (status, reply) = match execute(&app, job).await {
            Ok(reply) => (Status::Done, crate::speech::plain(&reply)),
            Err(e) if e.is::<agent::Stopped>() => (Status::Stopped, String::new()),
            Err(e) => {
                eprintln!("voice agent: {e}");
                let _ = app.db.message(
                    "system",
                    "Voice request failed. Check for completed changes before retrying.",
                    json!([]),
                    json!([]),
                );
                (Status::Failed, String::new())
            }
        };
        let _ = updates.send(Update::Finished(id, status, reply)).await;
    }
}
async fn execute(app: &Shared, job: Job) -> Result<String> {
    if job.cancel.is_cancelled() {
        return Err(agent::Stopped { acted: false }.into());
    }
    let message = app
        .db
        .message("voice", &job.request, json!([]), json!([]))?;
    let input = Content::text(job.request);
    let result = agent::deliver_cancellable(app, Role::Voice, input, job.cancel).await;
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
