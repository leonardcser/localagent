//! What the gateway follows until it has an outcome, across restarts. Each
//! record is replaced or retired in the transaction that reports on it.
use super::{monitor::headline, tracking::Receipt, watch::Watch};
use crate::{Shared, store};
use anyhow::Result;
use rusqlite::Connection;
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;
use std::collections::BTreeSet;

pub(super) trait Record: Serialize + DeserializeOwned {
    const KIND: &'static str;
    fn id(&self) -> String;

    fn get(db: &Connection, id: &str) -> Result<Option<Self>> {
        let found = store::get(db, Self::KIND, id)?;
        Ok(found.map(serde_json::from_value).transpose()?)
    }
    fn save(&self, db: &Connection) -> Result<()> {
        store::put(db, Self::KIND, &self.id(), &json!(self))
    }
    fn remove(&self, db: &Connection) -> Result<()> {
        store::remove(db, Self::KIND, &self.id())
    }
    fn all(db: &Connection) -> Result<Vec<Self>> {
        let found = store::list(db, Self::KIND)?.into_iter();
        Ok(found
            .map(serde_json::from_value)
            .collect::<Result<_, _>>()?)
    }
}

/// A record that reports the turns of one session.
pub(super) trait Follower: Record {
    fn node(&self) -> &str;
    fn target(&self) -> &str;
}

/// Replaces `current` and saves the notice, unless something else already
/// handled the record.
pub(super) fn commit<R: Record>(
    app: &Shared,
    current: &R,
    next: Option<&R>,
    render: impl FnOnce(&Connection) -> Result<Option<String>>,
) -> Result<()> {
    let message = app.db.transaction(|db, events| {
        if store::get(db, R::KIND, &current.id())? != Some(json!(current)) {
            return Ok(None);
        }
        match next {
            Some(next) => next.save(db)?,
            None => current.remove(db)?,
        }
        let message = render(db)?;
        if let Some(body) = &message {
            store::Store::insert_message(db, events, "reply", body, json!([]), json!([]))?;
        }
        Ok(message)
    })?;
    if let Some(body) = message {
        app.push.notify(app, headline(&body), "/agent");
        let _ = app.coding.updates.send(body);
    }
    Ok(())
}

/// Commits a report on turns. `render` gets the turns already reported for the
/// session: a receipt and a watch can report the same turn, in either order.
pub(super) fn deliver<R: Follower>(
    app: &Shared,
    current: &R,
    next: Option<&R>,
    render: impl FnOnce(&mut BTreeSet<u64>) -> Option<String>,
) -> Result<()> {
    commit(app, current, next, |db| {
        let owner = owner(current);
        let mut seen: BTreeSet<u64> = store::get(db, SEEN, &owner)?
            .map(serde_json::from_value)
            .transpose()?
            .unwrap_or_default();
        let message = render(&mut seen);
        // Only the turns a session retains can overlap another delivery.
        while seen.len() > 128 {
            seen.pop_first();
        }
        if !forget_if_idle(db, current)? && !seen.is_empty() {
            store::put(db, SEEN, &owner, &json!(seen))?;
        }
        Ok(message)
    })
}

const SEEN: &str = "coding-delivered";
fn owner(record: &impl Follower) -> String {
    json!([record.node(), record.target()]).to_string()
}

/// Drops the reported turns once nothing follows the session. True if so.
pub(super) fn forget_if_idle(db: &Connection, record: &impl Follower) -> Result<bool> {
    let followed: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM docs WHERE kind IN (?1,?2)
        AND data->>'node'=?3 AND data->>'target'=?4)",
        [Watch::KIND, Receipt::KIND, record.node(), record.target()],
        |r| r.get(0),
    )?;
    if !followed {
        store::remove(db, SEEN, &owner(record))?;
    }
    Ok(!followed)
}
