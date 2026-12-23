//! One-shot cards shared by chat and voice. Only instruction cards time out locally.
use super::permissions::{Card, Permission};
use crate::{Shared, gateway::Api};
use anyhow::{Context, Result, ensure};
use axum::{
    Json,
    extract::{Path, State},
};
use serde::Deserialize;
use serde_json::{Value, json};
use smelt_sdk::CancellationToken;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Mutex,
    time::Duration,
};
use tokio::sync::oneshot;

enum DecisionTarget {
    Instruction(oneshot::Sender<bool>),
    Permission(Permission),
}

#[derive(Default)]
struct Requests {
    visible: BTreeMap<String, (String, DecisionTarget)>,
    // Hide a tapped permission until smelt drops it from the inventory.
    answering: BTreeMap<String, Permission>,
}

#[derive(Default)]
pub struct Confirmations(Mutex<Requests>);

fn event(requests: &Requests) -> Value {
    let pending: Vec<_> = requests
        .visible
        .iter()
        .map(|(id, (content, target))| {
            let permission = matches!(target, DecisionTarget::Permission(_));
            json!({"id":id,"content":content,"permission":permission})
        })
        .collect();
    json!({"type":"confirmations", "pending":pending})
}

impl Confirmations {
    pub fn snapshot(&self) -> Value {
        event(&self.0.lock().unwrap())
    }

    pub(crate) fn clear_node(&self, app: &Shared, node: &str) {
        self.sync_permissions(app, node, BTreeMap::new(), &BTreeSet::new());
    }

    /// Replace a node's cards, except those of sessions that could not be read.
    pub(super) fn sync_permissions(
        &self,
        app: &Shared,
        node: &str,
        mut pending: BTreeMap<String, Card>,
        unread: &BTreeSet<&str>,
    ) {
        let keep = |p: &Permission| p.node != node || unread.contains(p.target.as_str());
        let mut cards = self.0.lock().unwrap();
        let mut changed = false;
        cards
            .answering
            .retain(|_, p| keep(p) || pending.remove(p.request()).is_some());
        cards.visible.retain(|_, (_, kind)| match kind {
            DecisionTarget::Permission(permission) if !keep(permission) => {
                let key = permission.request();
                if pending
                    .get(key)
                    .is_some_and(|card| card.permission == *permission)
                {
                    pending.remove(key);
                    true
                } else {
                    changed = true;
                    false
                }
            }
            _ => true,
        });
        for card in pending.into_values() {
            let id = uuid::Uuid::new_v4().simple().to_string();
            cards
                .visible
                .insert(id, (card.body, DecisionTarget::Permission(card.permission)));
            changed = true;
            let notice = format!("smelt needs permission: {}", card.label);
            app.push.notify(app, &notice, "/agent");
        }
        if changed {
            app.db.emit(event(&cards));
        }
    }
}

fn claim(app: &Shared, id: &str) -> Result<DecisionTarget> {
    let mut cards = app.coding.confirmations.0.lock().unwrap();
    let (_, target) = cards.visible.remove(id).context("request expired")?;
    if let DecisionTarget::Permission(p) = &target {
        cards.answering.insert(id.into(), p.clone());
    }
    app.db.emit(event(&cards));
    Ok(target)
}

#[derive(Deserialize)]
pub struct Decision {
    allow: bool,
}

pub async fn decide(
    State(app): State<Shared>,
    Path(id): Path<String>,
    Json(decision): Json<Decision>,
) -> Api {
    match claim(&app, &id)? {
        DecisionTarget::Instruction(sender) => sender
            .send(decision.allow)
            .ok()
            .context("request expired")?,
        DecisionTarget::Permission(permission) => {
            let mut pending = Pending {
                app: &app,
                id: Some(&id),
            };
            permission.answer(&app, decision.allow).await?;
            pending.id = None;
        }
    }
    Ok(Json(json!({"ok":true})))
}

// Retire cancelled instructions and release claims on failed or aborted decisions.
struct Pending<'a> {
    app: &'a Shared,
    id: Option<&'a str>,
}
impl Drop for Pending<'_> {
    fn drop(&mut self) {
        let Some(id) = self.id else { return };
        let mut cards = self.app.coding.confirmations.0.lock().unwrap();
        cards.answering.remove(id);
        if cards.visible.remove(id).is_some() {
            self.app.db.emit(event(&cards));
        }
    }
}

pub(super) async fn confirm(
    app: &Shared,
    id: &str,
    body: String,
    cancel: CancellationToken,
) -> Result<()> {
    let (tx, rx) = oneshot::channel();
    let _pending = Pending { app, id: Some(id) };
    {
        let mut requests = app.coding.confirmations.0.lock().unwrap();
        requests
            .visible
            .insert(id.to_owned(), (body, DecisionTarget::Instruction(tx)));
        app.db.emit(event(&requests));
    }
    let allow = tokio::select! {
        biased;
        _ = cancel.cancelled() => anyhow::bail!("cancelled before confirmation"),
        answer = tokio::time::timeout(Duration::from_secs(90), rx) => answer.context("confirmation expired")??,
    };
    ensure!(allow, "user declined the change");
    Ok(())
}
