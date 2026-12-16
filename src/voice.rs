use crate::{
    Shared,
    agent::{self, Role},
    media, text,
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
use tokio_tungstenite::{
    connect_async,
    tungstenite::{Message as Frame, client::IntoClientRequest, http::header::AUTHORIZATION},
};

pub async fn connect(State(a): State<Shared>, ws: WebSocketUpgrade) -> Response {
    ws.on_upgrade(move |mut socket| async move {
        if let Err(e) = session(a, &mut socket).await {
            eprintln!("voice: {e}");
            let error =
                json!({"type":"error","code":"unavailable","message":"Voice service unavailable"});
            let _ = socket.send(event(error)).await;
        }
    })
}
fn event(v: V) -> Message {
    Message::Text(v.to_string().into())
}
// Mono PCM16, 24 kHz. End a transcription after 600 ms of silence.
#[derive(Default)]
struct Segment {
    audio: Vec<u8>,
    quiet: usize,
}
impl Segment {
    fn feed(&mut self, data: &[u8]) -> Option<Vec<u8>> {
        let loud = data
            .as_chunks::<2>()
            .0
            .iter()
            .any(|v| i16::from_le_bytes([v[0], v[1]]).unsigned_abs() > 900);
        if loud {
            self.quiet = 0;
        } else if self.audio.is_empty() {
            return None;
        } else {
            self.quiet += data.len();
        }
        self.audio.extend(data);
        if self.quiet < 28800 && self.audio.len() < 48000 * 30 {
            return None;
        }
        self.quiet = 0;
        let size = self.audio.len() as u32;
        let mut wav = b"RIFF".to_vec();
        wav.extend((size + 36).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        for x in [16u32, 65537, 24000, 48000, 1048578] {
            wav.extend(x.to_le_bytes())
        }
        wav.extend(b"data");
        wav.extend(size.to_le_bytes());
        wav.append(&mut self.audio);
        Some(wav)
    }
}
async fn session(a: Shared, client: &mut WebSocket) -> Result<()> {
    ensure!(
        !a.cfg.voice.url.is_empty() && !a.cfg.stt.url.is_empty(),
        "configure voice and STT"
    );
    let mut request = a.cfg.voice.url.as_str().into_client_request()?;
    if let Some(key) = a.cfg.voice.key()? {
        request
            .headers_mut()
            .insert(AUTHORIZATION, format!("Bearer {key}").parse()?);
    }
    let (mut engine, _) =
        tokio::time::timeout(Duration::from_secs(15), connect_async(request)).await??;
    let mut segment = Segment::default();
    let mut playback = Playback::default();
    let mut ready = false;
    let mut last_audio = Instant::now();
    let mut clock = tokio::time::interval(Duration::from_millis(80));
    clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let (out, mut updates) = mpsc::channel(16);
    let (pcm, clips) = mpsc::channel(8);
    let (requests, turns) = mpsc::channel(16);
    let listen = listen(&a, clips, requests, out.clone());
    let answer = answer(&a, turns, out);
    tokio::pin!(listen, answer);
    // Keep all futures scoped to this call. Disconnect cancels STT and model work.
    loop {
        tokio::select! {
            result=&mut listen=>return result,
            result=&mut answer=>return result,
            Some(update)=updates.recv()=>match update {
                Update::Browser(v)=>client.send(event(v)).await?,
                Update::Speak(s)=>playback.waiting.push_back((Instant::now(),s)),
            },
            _=clock.tick(),if ready=>{
                if last_audio.elapsed()>=Duration::from_millis(80){
                    engine.send(Frame::Binary(vec![0;3840].into())).await?;
                    last_audio=Instant::now();
                }
                if let Some(frame)=playback.next(){engine.send(frame).await?;}
            }
            // When transcription falls behind, apply backpressure only to the mic.
            input=client.recv(),if pcm.capacity()>0=>match input.transpose()?{
                Some(Message::Binary(b)) if ready=>{
                    let clip=segment.feed(&b);
                    let speaking=!segment.audio.is_empty();
                    if speaking!=playback.user {
                        if let Some(cancel)=playback.speech(speaking){engine.send(cancel).await?;}
                        client.send(event(json!({"type":"speaking","role":"user","speaking":speaking}))).await?;
                    }
                    if let Some(wav)=clip{pcm.send(wav).await?;}
                    engine.send(Frame::Binary(b)).await?;
                    last_audio=Instant::now();
                }
                Some(Message::Close(_))|None=>break,_=>{}
            },
            frame=engine.next()=>match frame.transpose()?{
                Some(Frame::Binary(b))=>client.send(Message::Binary(b)).await?,
                Some(Frame::Text(msg))=>{
                    let mut v:V=serde_json::from_str(&msg)?;
                    match text(&v,"type"){
                        "hello"=>{
                            client.send(event(json!({"type":"starting"}))).await?;
                            let cfg=json!({"type":"config","audio":"pcm16","voice":a.cfg.voice.model,"persona":include_str!("../prompts/voice-persona.txt")});
                            engine.send(frame_json(cfg)).await?;
                        }
                        "ready"=>{ready=true;client.send(event(v)).await?;}
                        "error"=>{client.send(event(v)).await?;break;}
                        "inject_done" if playback.active.as_ref().is_some_and(|(id,_)|id==text(&v,"id"))=>playback.active=None,
                        "transcript"=>client.send(event(json!({"type":"caption","role":"assistant","text":v["text"],"inject":v["inject"].is_string()}))).await?,
                        "speaking"=>{playback.model=v["speaking"]==true;v["role"]=json!("assistant");client.send(event(v)).await?;}
                        _=>{}
                    }
                }
                Some(Frame::Close(_))|None=>break,_=>{}
            }
        }
    }
    Ok(())
}

use std::collections::VecDeque;
use tokio::{
    sync::mpsc,
    time::{Duration, Instant},
};
fn frame_json(v: V) -> Frame {
    Frame::Text(v.to_string().into())
}
#[derive(Default)]
struct Playback {
    waiting: VecDeque<(Instant, String)>,
    active: Option<(String, Instant)>,
    user: bool,
    model: bool,
}
impl Playback {
    fn speech(&mut self, on: bool) -> Option<Frame> {
        self.user = on;
        if !on {
            return None;
        }
        let (id, _) = self.active.take()?;
        Some(frame_json(json!({"type":"cancel_inject","id":id})))
    }
    fn next(&mut self) -> Option<Frame> {
        let (queued, _) = self.waiting.front()?;
        if self.user
            || (self.model && queued.elapsed() < Duration::from_secs(2))
            || self
                .active
                .as_ref()
                .is_some_and(|(_, at)| at.elapsed() < Duration::from_secs(60))
        {
            return None;
        }
        let (_, s) = self.waiting.pop_front()?;
        let id = uuid::Uuid::new_v4().to_string();
        let v = frame_json(json!({"type":"inject","id":id,"text":s,"interrupt":false}));
        self.active = Some((id, Instant::now()));
        Some(v)
    }
}
enum Update {
    Browser(V),
    Speak(String),
}
async fn listen(
    app: &Shared,
    mut clips: mpsc::Receiver<Vec<u8>>,
    requests: mpsc::Sender<String>,
    out: mpsc::Sender<Update>,
) -> Result<()> {
    let mut recent = VecDeque::new();
    let mut warned = false;
    while let Some(wav) = clips.recv().await {
        let text = match media::speech_to_text(app, wav).await {
            Ok(t) if t.trim().is_empty() => continue,
            Ok(t) => t,
            Err(e) => {
                eprintln!("transcription: {e}");
                continue;
            }
        };
        out.send(Update::Browser(
            json!({"type":"caption","role":"user","text":text}),
        ))
        .await?;
        if recent.len() == 6 {
            recent.pop_front();
        }
        recent.push_back(text.clone());
        match agent::triage(app, &recent.make_contiguous().join("\n")).await {
            Ok(true) => requests.send(text).await?,
            Ok(false) => {}
            Err(e) => {
                eprintln!("voice triage: {e}");
                if !warned {
                    warned = true;
                    out.send(Update::Speak(
                        "I can't reach your assistant right now.".into(),
                    ))
                    .await?;
                }
            }
        }
    }
    Ok(())
}
async fn answer(
    app: &Shared,
    mut turns: mpsc::Receiver<String>,
    out: mpsc::Sender<Update>,
) -> Result<()> {
    let mut batch = Vec::new();
    while turns.recv_many(&mut batch, 16).await > 0 {
        let request = batch.join("\n");
        batch.clear();
        out.send(Update::Browser(json!({"type":"agent","working":true})))
            .await?;
        app.db.message("voice", &request, json!([]), json!([]))?;
        let spoken = agent::deliver(app, Role::Voice, smelt_sdk::Content::text(request))
            .await
            .unwrap_or_else(|e| {
                eprintln!("voice agent: {e}");
                "I couldn't complete that request.".into()
            });
        out.send(Update::Speak(spoken)).await?;
        if turns.is_empty() {
            out.send(Update::Browser(json!({"type":"agent","working":false})))
                .await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn barge_in_cancels_the_active_injection_and_defers_the_next() {
        let mut p = Playback::default();
        for s in ["first", "second"] {
            p.waiting.push_back((Instant::now(), s.into()));
        }
        let first: V = serde_json::from_str(p.next().unwrap().to_text().unwrap()).unwrap();
        assert!(p.next().is_none());
        let cancel: V = serde_json::from_str(p.speech(true).unwrap().to_text().unwrap()).unwrap();
        assert_eq!(cancel, json!({"type":"cancel_inject","id":first["id"]}));
        assert!(p.next().is_none());
        p.speech(false);
        assert!(p.next().unwrap().to_text().unwrap().contains("second"));
    }
}
