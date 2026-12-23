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
    sync::{Mutex, MutexGuard},
    time::Duration,
};
use tokio::sync::{oneshot, watch};

enum DecisionTarget {
    Instruction(oneshot::Sender<bool>),
    Permission(Permission),
}

struct Visible {
    content: String,
    spoken: String,
    target: DecisionTarget,
}

/// A card as a call presents it.
#[derive(Clone)]
pub(crate) struct Spoken {
    pub id: String,
    pub line: String,
    pub content: String,
    /// Whether a spoken yes or no decides it. smelt permissions need a tap.
    pub answerable: bool,
}

#[derive(Default)]
struct Requests {
    visible: BTreeMap<String, Visible>,
    // Hide a tapped permission until smelt drops it from the inventory.
    answering: BTreeMap<String, Permission>,
}

#[derive(Default)]
pub struct Confirmations {
    requests: Mutex<Requests>,
    changed: watch::Sender<()>,
}

fn event(requests: &Requests) -> Value {
    let pending: Vec<_> = requests
        .visible
        .iter()
        .map(|(id, card)| {
            let permission = matches!(card.target, DecisionTarget::Permission(_));
            json!({"id":id,"content":card.content,"permission":permission})
        })
        .collect();
    json!({"type":"confirmations", "pending":pending})
}

impl Confirmations {
    pub fn snapshot(&self) -> Value {
        event(&self.lock())
    }

    /// Wakes whenever the cards change.
    pub(crate) fn subscribe(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    pub(crate) fn spoken(&self) -> Vec<Spoken> {
        let requests = self.lock();
        let cards = requests.visible.iter().map(|(id, card)| Spoken {
            id: id.clone(),
            line: card.spoken.clone(),
            content: card.content.clone(),
            answerable: matches!(card.target, DecisionTarget::Instruction(_)),
        });
        cards.collect()
    }

    fn lock(&self) -> MutexGuard<'_, Requests> {
        self.requests.lock().unwrap()
    }

    fn publish(&self, app: &Shared, requests: &Requests) {
        app.db.emit(event(requests));
        self.changed.send_replace(());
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
        let mut cards = self.lock();
        let mut changed = false;
        cards
            .answering
            .retain(|_, p| keep(p) || pending.remove(p.request()).is_some());
        cards.visible.retain(|_, card| match &card.target {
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
            let notice = format!("smelt needs permission: {}", card.label);
            app.push.notify(app, &notice, "/agent");
            let visible = Visible {
                content: card.body,
                spoken: format!("{notice}. Decide on the screen."),
                target: DecisionTarget::Permission(card.permission),
            };
            cards.visible.insert(id, visible);
            changed = true;
        }
        if changed {
            self.publish(app, &cards);
        }
    }
}

fn claim(app: &Shared, id: &str) -> Result<DecisionTarget> {
    let confirmations = &app.coding.confirmations;
    let mut cards = confirmations.lock();
    let Visible { target, .. } = cards.visible.remove(id).context("request expired")?;
    if let DecisionTarget::Permission(p) = &target {
        cards.answering.insert(id.into(), p.clone());
    }
    confirmations.publish(app, &cards);
    Ok(target)
}

/// Settle an instruction by voice. Never signs a smelt permission.
pub(crate) fn answer(app: &Shared, id: &str, allow: bool) -> Result<()> {
    let confirmations = &app.coding.confirmations;
    let mut cards = confirmations.lock();
    let sender = match cards.visible.remove(id) {
        Some(Visible {
            target: DecisionTarget::Instruction(sender),
            ..
        }) => sender,
        kept => {
            cards.visible.extend(kept.map(|card| (id.into(), card)));
            anyhow::bail!("no instruction waits for this answer");
        }
    };
    confirmations.publish(app, &cards);
    sender.send(allow).ok().context("request expired")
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
        let confirmations = &self.app.coding.confirmations;
        let mut cards = confirmations.lock();
        cards.answering.remove(id);
        if cards.visible.remove(id).is_some() {
            confirmations.publish(self.app, &cards);
        }
    }
}

/// `spoken` says in a call what `content` shows on screen.
pub(super) async fn confirm(
    app: &Shared,
    id: &str,
    content: String,
    spoken: String,
    cancel: CancellationToken,
) -> Result<()> {
    let (tx, rx) = oneshot::channel();
    let _pending = Pending { app, id: Some(id) };
    {
        let confirmations = &app.coding.confirmations;
        let mut requests = confirmations.lock();
        let visible = Visible {
            content,
            spoken,
            target: DecisionTarget::Instruction(tx),
        };
        requests.visible.insert(id.to_owned(), visible);
        confirmations.publish(app, &requests);
    }
    let allow = tokio::select! {
        biased;
        _ = cancel.cancelled() => anyhow::bail!("cancelled before confirmation"),
        answer = tokio::time::timeout(Duration::from_secs(90), rx) => answer.context("confirmation expired")??,
    };
    ensure!(allow, "user declined the change");
    Ok(())
}
