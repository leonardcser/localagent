//! Persist the retry key before dispatch, then pin the submission ID that smelt
//! issued. smelt forgets a key along with its turn, so never look it up again.
use super::{
    Call, Read,
    record::{Follower, Record, deliver},
};
use crate::Shared;
use anyhow::{Result, ensure};
use futures_util::{StreamExt, stream};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use smelt_control::{ControlError, SessionError, SubmissionId, SubmissionState};
use smelt_sdk::ModelErrorKind;
use std::{collections::HashMap, sync::Mutex};

#[derive(Clone, Serialize, Deserialize)]
#[cfg_attr(test, derive(Debug, PartialEq))]
pub(super) struct Receipt {
    pub node: String,
    pub target: String,
    key: String,
    label: String,
    created: i64,
    pub submission: Option<SubmissionId>,
}
impl Record for Receipt {
    const KIND: &'static str = "coding-submission";
    fn id(&self) -> String {
        self.key.clone()
    }
}
impl Follower for Receipt {
    fn node(&self) -> &str {
        &self.node
    }
    fn target(&self) -> &str {
        &self.target
    }
}

impl Receipt {
    pub fn new(node: &str, target: &str, key: String, label: String) -> Self {
        Self {
            node: node.into(),
            target: target.into(),
            key,
            label,
            created: chrono::Utc::now().timestamp(),
            submission: None,
        }
    }
}

// Only an active caller owns delivery. Dropping the future or restarting the
// gateway leaves the durable receipt for the background monitor.
#[derive(Default)]
pub(super) struct Waiters(Mutex<HashMap<String, (String, String)>>);
struct Waiting<'a>(&'a Waiters, String);
impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        self.0.0.lock().unwrap().remove(&self.1);
    }
}
impl Waiters {
    fn begin(&self, receipt: &Receipt) -> Waiting<'_> {
        let session = (receipt.node.clone(), receipt.target.clone());
        self.0.lock().unwrap().insert(receipt.key.clone(), session);
        Waiting(self, receipt.key.clone())
    }
    fn owns(&self, key: &str) -> bool {
        self.0.lock().unwrap().contains_key(key)
    }
    pub fn active(&self, node: &str, target: &str) -> bool {
        let waiting = self.0.lock().unwrap();
        waiting.values().any(|(n, t)| n == node && t == target)
    }
}

pub(super) async fn send(
    app: &Shared,
    mut receipt: Receipt,
    call: Call,
    wait: bool,
) -> Result<Value> {
    let _waiting = wait.then(|| app.coding.waiters.begin(&receipt));
    app.db.transaction(|db, _| receipt.save(db))?;
    let id: SubmissionId = app.nodes.call(&receipt.node, call).await?;
    bind(app, &mut receipt, id.clone())?;
    let mut reply = json!({"accepted":true,"submission":id});
    if !wait {
        return Ok(reply);
    }
    let submission = id.as_str().into();
    let state = super::read(
        app,
        &receipt.node,
        &receipt.target,
        Read::Wait { submission },
    )
    .await;
    if let Ok(state) = state
        && let Some(turn) = turn(&state)
    {
        deliver(app, &receipt, None, |seen| {
            seen.insert(turn);
            None
        })?;
        reply["result"] = json!(state);
    } else {
        reply["pending"] = json!(true);
    }
    Ok(reply)
}

fn turn(state: &SubmissionState) -> Option<u64> {
    match state {
        SubmissionState::Complete(answer) => Some(answer.turn),
        SubmissionState::Failed {
            error: SessionError::Turn { turn, .. },
        } => Some(*turn),
        _ => None,
    }
}

fn bind(app: &Shared, receipt: &mut Receipt, id: SubmissionId) -> Result<()> {
    receipt.submission = Some(id);
    app.db.transaction(|db, _| {
        // The monitor and the original acknowledgment may arrive in either order.
        let Some(stored) = Receipt::get(db, &receipt.key)? else {
            return Ok(());
        };
        ensure!(
            stored.submission.is_none() || stored.submission == receipt.submission,
            "conflicting submission ID"
        );
        receipt.save(db)
    })
}

pub(super) async fn reconcile(app: &Shared, receipts: Vec<Receipt>) {
    stream::iter(receipts)
        .for_each_concurrent(4, |receipt| async move {
            if !app.coding.waiters.owns(&receipt.key)
                && let Err(e) = check(app, receipt).await
            {
                eprintln!("coding submission: {e}");
            }
        })
        .await;
}

async fn check(app: &Shared, mut receipt: Receipt) -> Result<()> {
    let id = if let Some(id) = &receipt.submission {
        id.clone()
    } else {
        let key = receipt.key.clone();
        let found = super::read(app, &receipt.node, &receipt.target, Read::Lookup { key }).await?;
        let Some(id): Option<SubmissionId> = found else {
            // Admission can race the first lookup. Allow two short request windows.
            if chrono::Utc::now().timestamp() - receipt.created > 30 {
                finish(app, &receipt, None, "outcome unknown", None)?;
            }
            return Ok(());
        };
        bind(app, &mut receipt, id.clone())?;
        id
    };
    let submission = id.as_str().into();
    let read = Read::Submission { submission };
    let state = match super::read(app, &receipt.node, &receipt.target, read).await {
        Err(e)
            if matches!(
                e.downcast_ref(),
                Some(SessionError::Control(ControlError::UnknownSubmission))
            ) =>
        {
            return finish(app, &receipt, None, "outcome unknown", None);
        }
        state => state?,
    };
    let turn = turn(&state);
    let (status, detail) = match state {
        SubmissionState::Complete(answer) => ("finished", answer.text),
        SubmissionState::Failed {
            error: SessionError::Turn { pause, .. },
        } if pause.kind == Some(ModelErrorKind::Cancelled) => ("was cancelled", None),
        SubmissionState::Failed { error } => ("failed", Some(error.to_string())),
        SubmissionState::Withdrawn => ("was withdrawn", None),
        SubmissionState::Queued | SubmissionState::Preparing | SubmissionState::Running { .. } => {
            return Ok(());
        }
    };
    finish(app, &receipt, turn, status, detail)
}

pub(super) fn close(app: &Shared, receipt: &Receipt) -> Result<()> {
    let detail = "The session closed before its result could be read.";
    finish(app, receipt, None, "outcome unknown", Some(detail.into()))
}

pub(super) fn finish(
    app: &Shared,
    receipt: &Receipt,
    turn: Option<u64>,
    status: &str,
    detail: Option<String>,
) -> Result<()> {
    let mut notice = format!("Coding task {status}: {}", receipt.label);
    if let Some(detail) = detail.filter(|s| !s.is_empty()) {
        notice.push_str("\n\n");
        notice.push_str(&detail);
    }
    deliver(app, receipt, None, |seen| {
        turn.is_none_or(|id| seen.insert(id)).then_some(notice)
    })
}

#[test]
fn late_lookup_cannot_replace_or_retire_an_acknowledged_receipt() {
    let dir = tempfile::tempdir().unwrap();
    let app = crate::App::open(dir.path()).unwrap();
    let initial = Receipt::new("dev", "live", "k".into(), "demo".into());
    let stored = || app.db.transaction(|db, _| Receipt::all(db)).unwrap();
    app.db.transaction(|db, _| initial.save(db)).unwrap();
    let mut bound = initial.clone();
    bind(&app, &mut bound, SubmissionId::new(1)).unwrap();
    finish(&app, &initial, None, "outcome unknown", None).unwrap();
    assert!(bind(&app, &mut initial.clone(), SubmissionId::new(2)).is_err());
    assert_eq!(stored(), [bound.clone()]);
    finish(&app, &bound, Some(1), "finished", None).unwrap();
    bind(&app, &mut bound, SubmissionId::new(1)).unwrap();
    assert!(stored().is_empty());
}
