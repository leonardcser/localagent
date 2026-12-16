//! Second-pass user captions. The live call never waits for transcription.
use crate::{Shared, text};
use anyhow::{Result, bail, ensure};
use reqwest::multipart::{Form, Part};
use serde_json::Value;
use std::{collections::VecDeque, time::Duration};
use tokio::task::JoinSet;

const SECOND: usize = 16_000 * 2; // mono PCM16
const PRE_ROLL: usize = 2 * SECOND;
const MAX_AUDIO: usize = 60 * SECOND;

#[derive(Default)]
pub(super) struct Refiner {
    pcm: VecDeque<u8>,
    active: bool,
    overflow: bool,
    pub jobs: JoinSet<Option<(u64, String)>>,
}

impl Refiner {
    pub fn push(&mut self, frame: &[u8]) {
        // Keep the onset while waiting for the first ASR token, not minutes of silence.
        if self.active && self.pcm.len() + frame.len() > MAX_AUDIO {
            self.overflow = true;
        }
        let limit = if self.active && !self.overflow {
            MAX_AUDIO
        } else {
            PRE_ROLL
        };
        let frame = &frame[frame.len().saturating_sub(limit)..];
        self.pcm
            .drain(..(self.pcm.len() + frame.len()).saturating_sub(limit));
        self.pcm.extend(frame);
    }

    pub fn start(&mut self) {
        self.active = true;
    }

    pub fn finish(&mut self, app: &Shared, id: u64, line: &str) {
        // Amphion closes a line after 800 ms without tokens. Reserve the newest
        // frames for the next line: its first syllable may already be in flight.
        let end = self.pcm.len().saturating_sub(SECOND / 2);
        self.active = false;
        if std::mem::take(&mut self.overflow)
            || line.is_empty()
            || end < SECOND / 4
            || self.jobs.len() >= 2
        {
            self.pcm.drain(..end);
            return;
        }
        let line = line.trim().to_owned();
        let clip = wav(self.pcm.drain(..end));
        let app = app.clone();
        self.jobs.spawn(async move {
            match transcribe(&app, clip).await {
                Ok(s) if !s.is_empty() && s != line => Some((id, s)),
                Ok(_) => None,
                Err(_) => {
                    eprintln!("voice: caption refinement failed");
                    None
                }
            }
        });
    }
}

fn wav(samples: impl ExactSizeIterator<Item = u8>) -> Vec<u8> {
    let len = samples.len() as u32;
    let mut buf = Vec::with_capacity(44 + samples.len());
    buf.extend(b"RIFF");
    buf.extend((36 + len).to_le_bytes());
    buf.extend(b"WAVEfmt ");
    buf.extend(16u32.to_le_bytes());
    buf.extend(1u16.to_le_bytes()); // PCM
    buf.extend(1u16.to_le_bytes());
    buf.extend(16_000u32.to_le_bytes());
    buf.extend((SECOND as u32).to_le_bytes());
    buf.extend(2u16.to_le_bytes());
    buf.extend(16u16.to_le_bytes());
    buf.extend(b"data");
    buf.extend(len.to_le_bytes());
    buf.extend(samples);
    buf
}

async fn transcribe(app: &Shared, clip: Vec<u8>) -> Result<String> {
    let svc = &app.cfg.stt;
    let audio = Part::bytes(clip)
        .file_name("speech.wav")
        .mime_str("audio/wav")?;
    let mut form = Form::new().part("file", audio).text("stream", "true");
    if !svc.model.is_empty() {
        form = form.text("model", svc.model.clone());
    }
    let response = svc
        .request(&app.http, reqwest::Method::POST, "")?
        .multipart(form)
        .timeout(Duration::from_secs(5))
        .send()
        .await?
        .error_for_status()?;
    read_stream(response).await
}

async fn read_stream(mut response: reqwest::Response) -> Result<String> {
    // vLLM streams one JSON delta per SSE data line. TCP chunks may split UTF-8.
    let mut line = Vec::new();
    let mut output = String::new();
    while let Some(chunk) = response.chunk().await? {
        for part in chunk.split_inclusive(|&b| b == b'\n') {
            line.extend_from_slice(part);
            ensure!(line.len() < 65536, "oversized transcription event");
            if !line.ends_with(b"\n") {
                continue;
            }
            if let Some(data) = std::str::from_utf8(&line)?.strip_prefix("data:") {
                if data.trim() == "[DONE]" {
                    return Ok(output.trim().to_owned());
                }
                let v: Value = serde_json::from_str(data)?;
                ensure!(v.get("error").is_none(), "transcription failed");
                let choice = &v["choices"][0];
                ensure!(choice["delta"].is_object(), "invalid transcription delta");
                ensure!(
                    choice["finish_reason"].is_null() || choice["finish_reason"] == "stop",
                    "incomplete transcription"
                );
                output.push_str(text(&choice["delta"], "content"));
                ensure!(output.len() <= 12000, "oversized transcript");
            }
            line.clear();
        }
    }
    bail!("incomplete transcription stream")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn interrupted_stream_preserves_native_caption() {
        let first = "data: {\"choices\":[{\"delta\":{\"content\":\"partial\"}}]}\n\n";
        for tail in ["", "data: {\"error\":{}}\n\ndata: [DONE]\n\n"] {
            let response = axum::http::Response::new(format!("{first}{tail}"));
            assert!(read_stream(response.into()).await.is_err());
        }
    }

    #[test]
    fn long_silence_retains_only_speech_onset_buffer() {
        let mut recorder = Refiner::default();
        recorder.push(&vec![1; PRE_ROLL]);
        recorder.push(&vec![2; SECOND]);
        recorder.start();
        recorder.push(&vec![3; SECOND]);
        assert_eq!(recorder.pcm.len(), PRE_ROLL + SECOND);
        assert_eq!(recorder.pcm[SECOND], 2);
        assert_eq!(recorder.pcm[PRE_ROLL], 3);
        recorder.push(&vec![4; MAX_AUDIO]);
        assert!(recorder.overflow);
        assert_eq!(recorder.pcm.len(), PRE_ROLL);
    }
}
