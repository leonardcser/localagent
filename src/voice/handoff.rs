//! Catches requests the voice model answered itself instead of delegating them.
//!
//! Once it refuses or chats about one request, it tends to repeat that for the next.
use crate::{Shared, text};
use anyhow::Result;
use serde_json::Value as V;
use smelt_sdk::Budget;
use std::time::{Duration, Instant};
use tokio::task::JoinSet;

/// How long the voice model has to delegate after everyone stopped talking.
const GRACE: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(super) struct Handoff {
    /// When someone last stopped talking since the user said something that was
    /// not delegated.
    open: Option<Instant>,
    listening: bool,
    replying: bool,
    pub checks: JoinSet<Option<String>>,
}

impl Handoff {
    /// Follows the conversation, as the engine reports it.
    pub fn observe(&mut self, v: &V) {
        match text(v, "type") {
            "user.text" if v["final"] == true => {
                self.listening = false;
                if !text(v, "text").trim().is_empty() {
                    self.open = Some(Instant::now());
                }
            }
            "user.text" if !text(v, "delta").trim().is_empty() => self.listening = true,
            "reply.started" => self.replying = true,
            "reply.done" => {
                self.replying = false;
                self.open = self.open.map(|_| Instant::now());
            }
            "tool_call" => self.settle(),
            _ => {}
        }
    }

    /// The user's last words need no check.
    pub fn settle(&mut self) {
        self.open = None;
        self.checks.abort_all();
    }

    /// Whether the user's last words are due for a check, once for each turn.
    pub fn due(&mut self) -> bool {
        !self.listening && !self.replying && self.open.take_if(|at| at.elapsed() >= GRACE).is_some()
    }

    /// Asks the agent's model for the request in the last words of `call`.
    pub fn check(&mut self, app: &Shared, call: String) {
        let app = app.clone();
        self.checks.spawn(async move {
            read(&app, &call).await.unwrap_or_else(|e| {
                eprintln!("voice handoff: {e:#}");
                None
            })
        });
    }
}

async fn read(app: &Shared, call: &str) -> Result<Option<String>> {
    let outcome = app
        .client
        .agent(&app.model)
        .system_prompt(include_str!("../../prompts/voice-handoff.txt").trim())
        .session_id("voice-handoff")
        .budget(Budget::new().max_rounds(1).timeout(Duration::from_secs(20)))
        .turn(call)
        .run()
        .await;
    let request = outcome.final_text()?.trim().to_owned();
    let none = request
        .trim_matches(|c: char| !c.is_alphanumeric())
        .eq_ignore_ascii_case("none");
    Ok((!none && !request.is_empty()).then_some(request))
}
