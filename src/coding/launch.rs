//! A launch and its optional first submission are two different side effects.
//! Recover the worker by its launch ID; never store or replay the prompt.
use super::{
    Call, Change, Launch,
    approval::confirm,
    discovery,
    record::{Record, commit},
    session::Listed,
    tracking, validate_text,
};
use crate::Shared;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use smelt_control::SessionError;
use smelt_sdk::CancellationToken;
use std::collections::HashMap;

/// A launch without a known outcome.
#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Pending {
    id: String,
    pub node: String,
    project: String,
    deadline: i64,
    /// Whether an instruction was to follow.
    prompt: bool,
}
impl Record for Pending {
    const KIND: &'static str = "coding-launch";
    fn id(&self) -> String {
        self.id.clone()
    }
}

pub(super) async fn start(app: &Shared, start: Launch, cancel: CancellationToken) -> Result<Value> {
    let Launch {
        node,
        project,
        text,
    } = start;
    ensure!(app.nodes.can_control(&node), "node offline or read-only");
    let projects: Vec<String> = app.nodes.call(&node, Call::Projects).await?;
    let project = discovery::launchable(&projects, &project)?;
    let id = uuid::Uuid::now_v7().simple().to_string();
    let mut body = format!("Start headless smelt · {node} · {project}");
    let mut spoken = format!("Start a session in {project} on {node}");
    if let Some(prompt) = &text {
        validate_text(prompt)?;
        body.push_str(&format!("\n\nQueue instruction\n\n{prompt}"));
        spoken.push_str(&format!(", and tell it: {prompt}"));
    }
    confirm(app, &id, body, spoken, cancel).await?;
    let call = Call::Start {
        project: project.clone(),
        request: id.clone(),
    };
    let deadline = chrono::Utc::now().timestamp() + call.timeout().as_secs() as i64;
    let pending = Pending {
        id: id.clone(),
        node: node.clone(),
        project: project.clone(),
        deadline,
        prompt: text.is_some(),
    };
    app.db.transaction(|db, _| pending.save(db))?;
    let reply = app.nodes.call::<String>(&node, call).await;
    // A definitive node rejection does not need background recovery.
    if reply.as_ref().is_err_and(|e| e.is::<SessionError>()) {
        app.db.transaction(|db, _| pending.remove(db))?;
    }
    let target = reply?;
    let session = discovery::number(app, &node, &target)?;
    app.db.transaction(|db, _| {
        ensure!(
            Pending::get(db, &id)?.is_some(),
            "launch already reconciled"
        );
        pending.remove(db)
    })?;
    let mut result = json!({"session":session,"node":node,"project":project});
    if let Some(text) = text {
        let label = format!("#{session} · {node} · {project}");
        let call = Call::Control {
            target: target.clone(),
            request: id.clone(),
            change: Change::Send { text },
        };
        let receipt = tracking::Receipt::new(&node, &target, id, label);
        result["instruction"] = tracking::send(app, receipt, call, false)
            .await
            .with_context(|| {
                format!("session #{session} started; instruction outcome unknown, do not resend")
            })?;
    }
    Ok(result)
}

pub(super) async fn reconcile(
    app: &Shared,
    node: &str,
    live: &HashMap<&str, &Listed>,
    launches: Vec<Pending>,
) -> Result<()> {
    let now = chrono::Utc::now().timestamp();
    for pending in launches.iter().filter(|p| p.deadline < now) {
        let project = &pending.project;
        let call = Call::LaunchStatus {
            project: project.clone(),
            request: pending.id.clone(),
        };
        let Ok(started) = app.nodes.call::<Option<String>>(node, call).await else {
            continue;
        };
        let mut message = if let Some(target) = &started {
            // A launch record proves the identity, not that the worker is still alive.
            if live.contains_key(target.as_str()) {
                let session = discovery::number(app, node, target)?;
                format!("Recovered coding session #{session} · {node} · {project}.")
            } else {
                format!("Coding session already closed: {node} · {project}.")
            }
        } else {
            format!(
                "Launch outcome unknown: {node} · {project}. Check live sessions before retrying."
            )
        };
        if pending.prompt {
            message.push_str(" The first instruction was not sent.");
        }
        commit(app, pending, None, |_| Ok(Some(message)))?;
    }
    Ok(())
}
