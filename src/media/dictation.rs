//! Live composer dictation. Whisper needs several seconds of context to pick the
//! right language and words, so a phrase keeps growing across pauses and is only
//! split when it gets long.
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
const PREVIEW: usize = 2 * PCM_SECOND;
const LIMIT: usize = 20 * PCM_SECOND;
const STEP: usize = earshot::FRAME_SIZE * 2; // 16 ms of PCM16
const PAUSE: usize = 25; // 400 ms
const SILENCE: usize = 60; // 960 ms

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
        self.trim_silence();
    }

    /// Steps up to and including the last voiced one.
    fn voiced(&self) -> usize {
        self.scores
            .iter()
            .rposition(|s| s.is_voice())
            .map_or(0, |i| i + 1)
    }

    /// Shorten a long pause from its middle. Whisper invents words in silence.
    fn trim_silence(&mut self) {
        let start = self.voiced() + SILENCE / 2;
        let end = self.scores.len().saturating_sub(SILENCE / 2);
        if start < end {
            self.pcm.drain(start * STEP..end * STEP);
            self.scores.drain(start..end);
        }
    }

    /// Split a full phrase at its quietest point, far enough from both ends to
    /// leave context on each side.
    fn boundary(&self) -> Option<usize> {
        if self.pcm.len() < LIMIT {
            return None;
        }
        let start = 7 * PCM_SECOND / STEP;
        let (i, _) = self.scores[start..2 * start]
            .windows(PAUSE)
            .enumerate()
            .min_by_key(|(_, w)| w.iter().map(|s| u32::from(s.as_q15())).sum::<u32>())?;
        Some((start + i + PAUSE / 2) * STEP)
    }

    fn take(&mut self, bytes: usize) -> Vec<u8> {
        self.scores.drain(..(bytes / STEP).min(self.scores.len()));
        self.pcm.drain(..bytes).collect()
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
            let voiced = phrase.voiced();
            if stopping && voiced == 0 {
                let done = json!({"type":"done", "bytes":received});
                socket.send(Message::Text(done.to_string().into())).await?;
                return Ok(());
            }
            let len = phrase.pcm.len();
            let cut = phrase.boundary().or(stopping.then_some(len));
            // Refresh as speech continues, and once more when it pauses. The first
            // preview waits for enough speech, or Whisper guesses words and language.
            let speech = phrase.scores.iter().filter(|s| s.is_voice()).count() * STEP;
            let preview_due = len >= PREVIEW
                && speech >= PCM_SECOND
                && voiced * STEP > previewed
                && (len >= previewed + PREVIEW || phrase.scores.len() >= voiced + PAUSE);
            if cut.is_some() || preview_due {
                let commit = cut.is_some();
                let clip = if let Some(cut) = cut {
                    previewed = 0;
                    wav(phrase.take(cut).into_iter())
                } else {
                    previewed = len;
                    wav(phrase.pcm.iter().copied())
                };
                let app = app.clone();
                jobs.spawn(async move {
                    let response = timeout(
                        Duration::from_secs(10),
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
                if !commit && text.is_empty() {
                    continue;
                }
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
