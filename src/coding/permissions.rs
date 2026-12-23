//! Only a human decision may be signed. The signature covers the request as the
//! card showed it, so smelt refuses it if anything else would run.
use super::{
    Call, Read, discovery, monitor,
    session::{Listed, Session},
};
use crate::{Shared, text};
use anyhow::{Context, Result};
use futures_util::future::join_all;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, PartialEq)]
pub(super) struct Permission {
    pub node: String,
    pub target: String,
    details: Value,
}

impl Permission {
    pub fn request(&self) -> &str {
        text(&self.details, "request")
    }

    pub async fn answer(self, app: &Shared, allow: bool) -> Result<()> {
        let Self {
            node,
            target,
            details,
        } = self;
        let request: smelt_control::Request = serde_json::from_value(details)?;
        let call = Call::Answer {
            signature: app.nodes.sign(&node, &target, &request, allow)?,
            request: request.id().into(),
            target,
            allow,
        };
        app.nodes.call::<Value>(&node, call).await?;
        Ok(())
    }
}

pub(super) struct Card {
    pub permission: Permission,
    pub label: String,
    pub body: String,
}

pub(super) async fn follow(app: &Shared, node: &str, mut updates: monitor::Inventory) {
    while let Some(live) = monitor::next(&mut updates).await {
        if app.nodes.can_control(node) && app.nodes.can_sign(node) {
            refresh(app, node, &live.sessions).await;
        }
    }
}

async fn refresh(app: &Shared, node: &str, live: &[Listed]) {
    let sessions = live
        .iter()
        .map(|listed| &listed.session)
        .filter(|s| s.approvals && s.pending_permissions > 0)
        .map(|s| async move { (s.target.as_str(), cards(app, node, s).await) });
    let mut pending = BTreeMap::new();
    // A failed read isn't evidence that another client answered.
    let mut unread = BTreeSet::new();
    for (target, cards) in join_all(sessions).await {
        match cards {
            Ok(cards) => pending.extend(
                cards
                    .into_iter()
                    .map(|card| (card.permission.request().to_owned(), card)),
            ),
            Err(e) => {
                eprintln!("coding permissions {node}: {e}");
                unread.insert(target);
            }
        }
    }
    app.coding
        .confirmations
        .sync_permissions(app, node, pending, &unread);
}

async fn cards(app: &Shared, node: &str, session: &Session) -> Result<Vec<Card>> {
    let Session {
        target, project, ..
    } = session;
    let requests: Vec<Value> = super::read(app, node, target, Read::Requests {}).await?;
    let number = discovery::number(app, node, target)?;
    let label = format!("#{number} · {node} · {project}");
    requests
        .into_iter()
        .map(|details| {
            Ok(Card {
                body: format!("{label}\n\n{}", permission_text(&details)?),
                label: label.clone(),
                permission: Permission {
                    node: node.into(),
                    target: target.clone(),
                    details,
                },
            })
        })
        .collect()
}

fn permission_text(detail: &Value) -> Result<String> {
    if let Some(operation) = detail.get("operation") {
        return Ok(format!(
            "Session change\n{}",
            serde_json::to_string_pretty(operation)?
        ));
    }
    let tool = detail["tool"].as_str().context("missing tool name")?;
    let mut body = format!("Tool: {tool}\nAccess: {}", text(detail, "access"));
    if let Some(provider) = detail["provider"].as_str() {
        body.push_str(&format!("\nProvider: {provider}"));
    }
    let args = detail["args"]
        .as_object()
        .context("missing tool arguments")?;
    if !args.is_empty() {
        body.push_str(&format!(
            "\nArguments:\n{}",
            serde_json::to_string_pretty(args)?
        ));
    }
    Ok(body)
}
