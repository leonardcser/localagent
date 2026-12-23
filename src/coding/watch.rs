//! A watch follows one session, across restarts, not a project name.
use super::{
    Read, discovery,
    record::{self, Follower, Record, forget_if_idle},
    session::Listed,
};
use crate::Shared;
use anyhow::{Context, Result, ensure};
use futures_util::{StreamExt, stream};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use smelt_control::{TurnPage, TurnSummary};
use std::collections::HashMap;

#[derive(Clone, Serialize, Deserialize)]
pub(super) struct Watch {
    session: i64,
    node: String,
    target: String,
    project: String,
    /// The last turn reported.
    after: u64,
    continuous: bool,
}
impl Record for Watch {
    const KIND: &'static str = "coding-watch";
    fn id(&self) -> String {
        self.session.to_string()
    }
}
impl Follower for Watch {
    fn node(&self) -> &str {
        &self.node
    }
    fn target(&self) -> &str {
        &self.target
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Scope {
    session: Option<i64>,
    node: Option<String>,
    project: Option<String>,
    #[serde(default)]
    all: bool,
    #[serde(default)]
    continuous: bool,
}

pub(super) fn list(app: &Shared) -> Result<Value> {
    let watches = app.db.transaction(|db, _| Watch::all(db))?;
    let view = |w: Watch| {
        json!({"session":w.session, "node":w.node, "project":w.project,
            "after":w.after, "continuous":w.continuous})
    };
    Ok(json!({"watches":watches.into_iter().map(view).collect::<Vec<_>>()}))
}

pub(super) fn remove(app: &Shared, session: i64) -> Result<Value> {
    let id = session.to_string();
    app.db.transaction(|db, _| {
        if let Some(watch) = Watch::get(db, &id)? {
            watch.remove(db)?;
            forget_if_idle(db, &watch)?;
        }
        Ok(())
    })?;
    Ok(json!({"unwatched":session}))
}

pub(super) fn add(app: &Shared, scope: Scope) -> Result<Value> {
    ensure!(
        usize::from(scope.session.is_some())
            + usize::from(scope.project.is_some())
            + usize::from(scope.all)
            == 1,
        "specify one of session, project or all"
    );
    let (mut found, unavailable) =
        discovery::sessions(app, scope.node.as_deref(), scope.project.as_deref())?;
    if let Some(session) = scope.session {
        found.retain(|f| f.number == session);
    }
    ensure!(
        !found.is_empty(),
        "no matching live session; unavailable nodes: {unavailable:?}"
    );
    let mut added = vec![];
    for discovery::Found {
        number,
        node,
        listed,
        ..
    } in found
    {
        let live = listed.session;
        app.db.transaction(|db, _| {
            let mut watch = Watch::get(db, &number.to_string())?.unwrap_or_else(|| Watch {
                session: number,
                node,
                target: live.target,
                project: live.project,
                after: live.last_finished_turn.unwrap_or_default(),
                continuous: scope.continuous,
            });
            watch.continuous = scope.continuous;
            watch.save(db)
        })?;
        added.push(number);
    }
    Ok(json!({"watching":added,"continuous":scope.continuous,"unavailable":unavailable}))
}

pub(super) async fn reconcile(app: &Shared, live: &HashMap<&str, &Listed>, watches: Vec<Watch>) {
    let due = watches.into_iter().filter(|watch| {
        let listed = live.get(watch.target.as_str());
        listed.is_some_and(|l| l.session.last_finished_turn > Some(watch.after))
    });
    stream::iter(due)
        .for_each_concurrent(4, |watch| async move {
            let turns = Read::Turns { after: watch.after };
            let page = super::read(app, &watch.node, &watch.target, turns).await;
            // Whoever waits for a result gets it first. Check once the page is
            // read: it can't hold turns of a later wait.
            let result = page.and_then(|page| {
                if app.coding.waiters.active(&watch.node, &watch.target) {
                    return Ok(());
                }
                deliver(app, &watch, page)
            });
            if let Err(e) = result {
                eprintln!("coding watch: {e}");
            }
        })
        .await;
}

fn label(watch: &Watch) -> String {
    format!(
        "Coding watch #{} · {} · {}",
        watch.session, watch.node, watch.project
    )
}

pub(super) fn close(app: &Shared, watch: &Watch) -> Result<()> {
    record::deliver(app, watch, None, |_| {
        Some(format!("{}\nSession closed.", label(watch)))
    })
}

fn deliver(app: &Shared, watch: &Watch, page: TurnPage) -> Result<()> {
    let mut lines = vec![];
    let mut cursor = watch.after;
    if page.expired_through.is_some_and(|n| n > watch.after) {
        lines.push((
            None,
            "Some turn results expired while disconnected.".to_owned(),
        ));
    }
    for TurnSummary { turn, outcome, .. } in page.turns {
        if !watch.continuous && !lines.is_empty() {
            break;
        }
        ensure!(turn > cursor, "invalid turn order");
        cursor = turn;
        let outcome = json!(outcome);
        let outcome = outcome.as_str().context("invalid outcome")?;
        lines.push((Some(turn), format!("Turn {turn}: {outcome}.")));
    }
    if lines.is_empty() {
        return Ok(());
    }
    let next = watch.continuous.then(|| Watch {
        after: cursor,
        ..watch.clone()
    });
    record::deliver(app, watch, next.as_ref(), |seen| {
        let lines: Vec<_> = lines
            .into_iter()
            .filter_map(|(turn, line)| turn.is_none_or(|n| seen.insert(n)).then_some(line))
            .collect();
        (!lines.is_empty()).then(|| format!("{}\n{}", label(watch), lines.join("\n")))
    })
}

#[cfg(test)]
pub(super) fn watching(app: &Shared, after: u64, continuous: bool) -> Watch {
    let watch = Watch {
        session: 3,
        node: "dev".into(),
        target: "a".into(),
        project: "demo".into(),
        after,
        continuous,
    };
    app.db.transaction(|db, _| watch.save(db)).unwrap();
    watch
}

#[cfg(test)]
fn stored(app: &Shared) -> Vec<Watch> {
    app.db.transaction(|db, _| Watch::all(db)).unwrap()
}

#[cfg(test)]
fn page(expired_through: Option<u64>, turns: &[(u64, &str)]) -> TurnPage {
    let turns: Vec<_> = turns
        .iter()
        .map(|(turn, outcome)| json!({"turn":turn,"outcome":outcome,"started_at_ms":1,"finished_at_ms":2}))
        .collect();
    serde_json::from_value(json!({"turns":turns,"more":false,"expired_through":expired_through}))
        .unwrap()
}

#[test]
fn watch_and_receipt_share_one_notice_per_turn_across_restarts() {
    use super::tracking::{self, Receipt};
    for receipt_first in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let app = crate::App::open(dir.path()).unwrap();
        let watch = watching(&app, 0, true);
        let receipt = Receipt::new("dev", "a", "k".into(), "demo".into());
        app.db.transaction(|db, _| receipt.save(db)).unwrap();
        let complete = |app: &Shared, send: bool| {
            if send {
                tracking::finish(app, &receipt, Some(2), "finished", None).unwrap();
            } else {
                let page = page(None, &[(1, "failed"), (2, "complete")]);
                deliver(app, &watch, page).unwrap();
            }
        };
        complete(&app, receipt_first);
        drop(app);
        let app = crate::App::open(dir.path()).unwrap();
        complete(&app, !receipt_first);
        let history = app.db.history(i64::MAX, 10, 0).unwrap();
        let notices = history["messages"].to_string();
        assert_eq!(notices.matches("Turn 1: failed").count(), 1);
        assert_eq!(
            notices.matches("Turn 2: complete").count()
                + notices.matches("Coding task finished").count(),
            1
        );
        assert_eq!(stored(&app)[0].after, 2);
        assert!(app.db.list(Receipt::KIND).unwrap().is_empty());
        remove(&app, 3).unwrap();
        assert!(app.db.list("coding-delivered").unwrap().is_empty());
    }
}

#[test]
fn watch_catches_up_once_and_never_delivers_after_removal() {
    let dir = tempfile::tempdir().unwrap();
    let app = crate::App::open(dir.path()).unwrap();
    let watch = watching(&app, 2, true);
    let page = page(Some(4), &[(5, "failed"), (7, "complete")]);
    deliver(&app, &watch, page.clone()).unwrap();
    drop(app);
    let app = crate::App::open(dir.path()).unwrap();
    deliver(&app, &watch, page).unwrap();
    let saved = stored(&app).remove(0);
    assert_eq!(saved.after, 7);
    remove(&app, 3).unwrap();
    close(&app, &saved).unwrap();
    let history = app.db.history(i64::MAX, 10, 0).unwrap();
    let messages = history["messages"].as_array().unwrap();
    assert_eq!(messages.len(), 1);
    let notice = crate::text(&messages[0], "content");
    assert!(
        notice.contains("expired")
            && notice.contains("Turn 5: failed")
            && notice.contains("Turn 7: complete")
    );
}

#[test]
fn one_time_watch_reports_only_the_first_turn_after_its_cursor() {
    let dir = tempfile::tempdir().unwrap();
    let app = crate::App::open(dir.path()).unwrap();
    let watch = watching(&app, 3, false);
    let page = page(None, &[(4, "cancelled"), (5, "complete")]);
    deliver(&app, &watch, page).unwrap();
    assert!(stored(&app).is_empty());
    let history = app.db.history(i64::MAX, 10, 0).unwrap();
    let notice = crate::text(&history["messages"][0], "content");
    assert!(notice.contains("Turn 4: cancelled") && !notice.contains("Turn 5"));
}
