//! What a node tells the gateway about a live session. Paths and what pending
//! requests ask stay on the node.
use super::clipped;
use serde::{Deserialize, Serialize};
use smelt_control::{
    Context, Snapshot,
    public_status::{PublicReason, PublicState, PublicStatus, StatusReport},
};

#[derive(Clone, Serialize, Deserialize)]
pub struct Session {
    pub target: String,
    pub title: String,
    pub project: String,
    pub branch: String,
    pub worktree: String,
    pub state: PublicState,
    pub reason: Option<PublicReason>,
    pub running_agents: u32,
    pub running_procs: u32,
    pub turn: Option<u64>,
    pub queued: usize,
    pub history_count: usize,
    pub last_finished_turn: Option<u64>,
    pub last_finished_at_ms: Option<u64>,
    pub headless: bool,
    pub approvals: bool,
    pub pending_permissions: usize,
}

impl From<StatusReport> for Session {
    fn from(report: StatusReport) -> Self {
        let StatusReport {
            control,
            activity,
            workspace,
            session,
            ..
        } = report;
        let control = control.as_ref();
        Self {
            target: session.id,
            title: clipped(session.title.unwrap_or_default(), 200),
            project: workspace.project,
            branch: workspace.branch,
            worktree: workspace.worktree,
            state: report.state,
            reason: report.reason,
            running_agents: report.running_agents,
            running_procs: report.running_procs,
            turn: activity.turn,
            queued: activity.queued,
            history_count: activity.history_count,
            last_finished_turn: activity.last_finished_turn,
            last_finished_at_ms: activity.last_finished_at_ms,
            headless: control.is_some_and(|c| c.headless),
            approvals: control.is_some_and(|c| c.approvals),
            pending_permissions: control.map_or(0, |c| c.requests.len()),
        }
    }
}

/// A session as its node lists it.
#[derive(Clone, Serialize, Deserialize)]
pub struct Listed {
    #[serde(flatten)]
    pub session: Session,
    pub state_since_ms: u64,
    pub updated_at_ms: u64,
}

impl From<PublicStatus> for Listed {
    fn from(status: PublicStatus) -> Self {
        Self {
            session: status.report.into(),
            state_since_ms: status.state_since_ms,
            updated_at_ms: status.updated_at_ms,
        }
    }
}

/// A session as it describes itself.
#[derive(Serialize, Deserialize)]
pub struct Details {
    #[serde(flatten)]
    pub session: Session,
    pub context: Context,
    pub cost_usd: f64,
    pub read_only: bool,
    pub ephemeral: bool,
    pub unflushed: bool,
}

impl From<Snapshot> for Details {
    fn from(live: Snapshot) -> Self {
        Self {
            session: live.report.into(),
            context: live.context,
            cost_usd: live.cost_usd,
            read_only: live.read_only,
            ephemeral: live.ephemeral,
            unflushed: live.unflushed,
        }
    }
}

/// An idle session as a node lists it, with `fields` on top.
#[cfg(test)]
pub fn sample(fields: serde_json::Value) -> serde_json::Value {
    let mut row = serde_json::json!({
        "target":"live", "title":"", "project":"demo", "branch":"", "worktree":"",
        "state":"idle", "reason":null, "running_agents":0, "running_procs":0,
        "turn":null, "queued":0, "history_count":0,
        "last_finished_turn":null, "last_finished_at_ms":null,
        "headless":false, "approvals":false, "pending_permissions":0,
        "state_since_ms":0, "updated_at_ms":0
    });
    let fields = fields.as_object().unwrap().clone();
    row.as_object_mut().unwrap().extend(fields);
    row
}
