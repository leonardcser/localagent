//! Live composer dictation. Preview the growing phrase; only commit disjoint audio.
use super::{PCM_SECOND, extract_bytes, wav};
use crate::Shared;
use anyhow::{Context, Result, bail, ensure};
use axum::{
    extract::{
        State,
        ws::{Message, WebSocket, WebSocketUpgrade},
    },
    response::Response,
};
use serde_json::json;
use tokio::{
    task::JoinSet,
    time::{Duration, timeout},
};

const FRAME: usize = PCM_SECOND * 80 / 1000;
const PREVIEW: usize = 14 * FRAME;
const LIMIT: usize = 100 * FRAME;
const STEP: usize = earshot::FRAME_SIZE * 2; // 16 ms of PCM16
const PAUSE: usize = 25; // 400 ms

pub(super) async fn connect(State(app): State<Shared>, ws: WebSocketUpgrade) -> Response {
    ws.max_message_size(FRAME)
        .max_frame_size(FRAME)
        .on_upgrade(move |mut socket| async move {
            // A close without a final acknowledgement makes the browser use its recording.
            let _ = session(&app, &mut socket).await;
            let _ = socket.send(Message::Close(None)).await;
        })
}

// Score each 16 ms exactly once, even while Whisper is decoding a preview.
#[derive(Default)]
struct Phrase {
    pcm: Vec<u8>,
    scores: Vec<earshot::Score>,
}

impl Phrase {
    fn push(&mut self, detector: &mut earshot::Detector, data: &[u8]) {
        self.pcm.extend(data);
        for frame in self.pcm[self.scores.len() * STEP..].as_chunks::<STEP>().0 {
            let mut samples = [0; earshot::FRAME_SIZE];
            for (sample, &pair) in samples.iter_mut().zip(frame.as_chunks::<2>().0) {
                *sample = i16::from_le_bytes(pair);
            }
            self.scores.push(detector.predict(&samples[..]));
        }
    }

    fn discard(&mut self, bytes: usize) {
        self.pcm.drain(..bytes);
        self.scores.drain(..bytes / STEP);
    }

    fn boundary(&self) -> Option<usize> {
        let mut last = None;
        for (i, score) in self.scores.iter().take(LIMIT / STEP).enumerate() {
            if score.is_voice() {
                last = Some(i);
            } else if last.is_some_and(|end| i - end >= PAUSE) {
                return Some((i + 1) * STEP);
            }
        }
        // Continuous speech: prefer a brief gap in the last 1.6 seconds.
        if self.pcm.len() < LIMIT {
            return None;
        }
        let start = (LIMIT - 20 * FRAME) / STEP;
        let (i, _) = self.scores[start..LIMIT / STEP]
            .iter()
            .enumerate()
            .min_by_key(|(_, score)| **score)?;
        Some((start + i + 1) * STEP)
    }
}

async fn session(app: &Shared, socket: &mut WebSocket) -> Result<()> {
    ensure!(!app.cfg.stt.url.is_empty());
    let mut detector = earshot::Detector::default_boxed();
    let mut phrase = Phrase::default();
    let mut received = 0usize;
    let mut stopping = false;
    let mut previewed = 0;
    let mut jobs = JoinSet::new();
    loop {
        if jobs.is_empty() {
            // Only keep a short pre-roll across pauses. Never submit silence as a
            // new phrase: some Whisper backends hallucinate words on empty clips.
            if !phrase.scores.iter().any(|s| s.is_voice()) {
                let skip = if stopping {
                    phrase.pcm.len()
                } else {
                    (phrase.scores.len() * STEP).saturating_sub(3 * FRAME)
                };
                phrase.discard(skip);
            }
            let pcm = &phrase.pcm;
            if stopping && pcm.is_empty() {
                let done = json!({"type":"done", "bytes":received});
                socket.send(Message::Text(done.to_string().into())).await?;
                return Ok(());
            }
            let cut = if stopping && pcm.len() <= LIMIT {
                Some(pcm.len())
            } else {
                phrase.boundary()
            };
            // Let the first words appear quickly. As the clip grows, leave
            // room for the final decode instead of queuing stale previews.
            let next = if previewed == 0 {
                PREVIEW
            } else {
                previewed + 20 * FRAME
            };
            // A pause or the hard limit will produce a commit shortly. Don't
            // occupy Whisper's single slot with an almost identical preview.
            let preview_due = pcm.len() >= next
                && pcm.len() + PAUSE * STEP < LIMIT
                && phrase.scores.iter().rev().take(10).any(|s| s.is_voice());
            if cut.is_some() || preview_due {
                let len = cut.unwrap_or(pcm.len());
                let commit = cut.is_some();
                let clip = wav(pcm[..len].iter().copied());
                if commit {
                    phrase.discard(len);
                    previewed = 0;
                } else {
                    previewed = len;
                }
                let app = app.clone();
                jobs.spawn(async move {
                    let response = timeout(
                        Duration::from_secs(6),
                        extract_bytes(&app, "stt", "speech.wav", clip),
                    )
                    .await??;
                    let text = response["text"]
                        .as_str()
                        .context("missing transcript")?
                        .trim()
                        .to_owned();
                    ensure!(text.len() <= 12000);
                    Ok::<_, anyhow::Error>((commit, text))
                });
            }
        }
        tokio::select! {
            Some(result) = jobs.join_next(), if !jobs.is_empty() => {
                let (commit, text) = result??;
                let update = json!({"type": if commit { "commit" } else { "preview" }, "text":text});
                socket.send(Message::Text(update.to_string().into())).await?;
            }
            msg = timeout(Duration::from_secs(15), socket.recv()) => match msg?.transpose()? {
                Some(Message::Binary(data)) if !stopping => {
                    ensure!(!data.is_empty() && data.len().is_multiple_of(2));
                    received += data.len();
                    ensure!(received <= 3600 * PCM_SECOND && phrase.pcm.len() < 2 * LIMIT);
                    phrase.push(&mut detector, &data);
                }
                Some(Message::Text(msg)) if msg == "finish" && !stopping => {
                    stopping = true;
                    if previewed > 0 { jobs.shutdown().await; }
                }
                Some(Message::Ping(_) | Message::Pong(_)) => (),
                Some(Message::Close(_)) | None => return Ok(()),
                _ => bail!("invalid dictation frame"),
            }
        }
    }
}
