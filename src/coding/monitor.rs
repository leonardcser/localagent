//! Follow one connected node. Inventory changes may coalesce; only retained
//! outcomes, never the current state, establish completion.
use super::{
    launch, permissions,
    record::{Follower, Record},
    tracking, watch,
};
use crate::{Shared, nodes::Live};
use anyhow::Result;
use std::{
    collections::{BTreeSet, HashMap},
    sync::Arc,
    time::Duration,
};
use tokio::{sync::watch::Receiver, time::Instant};

pub(crate) type Inventory = Receiver<Option<Arc<Live>>>;

/// A restart takes seconds and keeps the session's ID and results.
const CLOSED: Duration = Duration::from_secs(5 * 60);

pub(crate) async fn observe(app: &Shared, node: &str, updates: Inventory) {
    // A slow result must not delay a permission card.
    tokio::join!(
        permissions::follow(app, node, updates.clone()),
        follow(app, node, updates)
    );
}

/// What runs on the node after a change, or every ten seconds to pick up new watches and
/// retry failed reads. Nothing once the node disconnects.
pub(super) async fn next(updates: &mut Inventory) -> Option<Arc<Live>> {
    loop {
        if let Ok(Err(_)) = tokio::time::timeout(Duration::from_secs(10), updates.changed()).await {
            return None;
        }
        if let Some(live) = updates.borrow_and_update().clone() {
            return Some(live);
        }
    }
}

async fn follow(app: &Shared, node: &str, mut updates: Inventory) {
    let mut absent = HashMap::new();
    while let Some(live) = next(&mut updates).await {
        if let Err(e) = reconcile(app, node, &live, &mut absent).await {
            eprintln!("coding monitor {node}: {e}");
        }
    }
}

async fn reconcile(
    app: &Shared,
    node: &str,
    Live {
        sessions,
        incompatible,
    }: &Live,
    absent: &mut HashMap<String, Instant>,
) -> Result<()> {
    let (mut watches, mut receipts, mut launches) = app.db.transaction(|db, _| {
        Ok((
            watch::Watch::all(db)?,
            tracking::Receipt::all(db)?,
            launch::Pending::all(db)?,
        ))
    })?;
    watches.retain(|w| w.node() == node);
    receipts.retain(|r| r.node() == node);
    launches.retain(|l| l.node == node);
    let live: HashMap<_, _> = sessions
        .iter()
        .map(|listed| (listed.session.target.as_str(), listed))
        .collect();
    // Still running, just not readable by this node.
    let running = |target: &str| {
        live.contains_key(target) || incompatible.iter().any(|other| other.session == target)
    };
    let gone: BTreeSet<_> = watches
        .iter()
        .map(|w| w.target())
        .chain(receipts.iter().map(|r| r.target()))
        .filter(|target| !running(target))
        .map(str::to_owned)
        .collect();
    absent.retain(|target, _| gone.contains(target));
    for target in gone {
        absent.entry(target).or_insert_with(Instant::now);
    }
    let closed = |target: &str| absent.get(target).is_some_and(|at| at.elapsed() > CLOSED);
    for watch in watches.iter().filter(|w| closed(w.target())) {
        watch::close(app, watch)?;
    }
    for receipt in receipts.iter().filter(|r| closed(r.target())) {
        tracking::close(app, receipt)?;
    }
    watches.retain(|w| live.contains_key(w.target()));
    receipts.retain(|r| live.contains_key(r.target()));
    let ((), (), launches) = tokio::join!(
        watch::reconcile(app, &live, watches),
        tracking::reconcile(app, receipts),
        launch::reconcile(app, node, &live, launches)
    );
    launches
}

/// What a notice says before any answer it quotes.
pub(crate) fn headline(notice: &str) -> &str {
    notice.split_once("\n\n").map_or(notice, |(line, _)| line)
}

#[tokio::test(start_paused = true)]
async fn results_wait_for_a_restarting_session_but_not_for_a_closed_one() {
    use crate::coding::session::sample;
    use serde_json::{Value, json};
    let dir = tempfile::tempdir().unwrap();
    let app = crate::App::open(dir.path()).unwrap();
    watch::watching(&app, 0, true);
    let receipt = tracking::Receipt::new("dev", "a", "k".into(), "demo".into());
    app.db.transaction(|db, _| receipt.save(db)).unwrap();
    let mut absent = HashMap::new();
    let messages = || app.db.history(i64::MAX, 10, 0).unwrap()["messages"].to_string();
    let live = |sessions: Value, unreadable: &str| -> Live {
        let other = json!({"pid":7,"version":"9.0.0","session":unreadable});
        serde_json::from_value(json!({"sessions":sessions,"incompatible":[other]})).unwrap()
    };
    let gone = live(json!([]), "other");
    let upgraded = live(json!([]), "a");
    let back = live(json!([sample(json!({"target":"a"}))]), "other");
    // The time away counts anew after each return.
    for now in [&gone, &upgraded, &gone, &back, &gone] {
        reconcile(&app, "dev", now, &mut absent).await.unwrap();
        assert_eq!(messages(), "[]");
        tokio::time::advance(CLOSED * 2 / 3).await;
    }
    reconcile(&app, "dev", &back, &mut absent).await.unwrap();
    reconcile(&app, "dev", &gone, &mut absent).await.unwrap();
    assert_eq!(messages(), "[]");
    tokio::time::advance(CLOSED * 2).await;
    reconcile(&app, "dev", &gone, &mut absent).await.unwrap();
    assert!(messages().contains("Coding watch #3") && messages().contains("outcome unknown"));
    assert!(app.db.list(watch::Watch::KIND).unwrap().is_empty());
    assert!(app.db.list(tracking::Receipt::KIND).unwrap().is_empty());
}
