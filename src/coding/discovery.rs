//! The gateway resolves session numbers. Raw live targets stay out of model arguments.
use super::{Call, Read, record::Record, session::Listed, tracking::Receipt, watch};
use crate::Shared;
use anyhow::{Context, Result, ensure};
use futures_util::future::join_all;
use rusqlite::OptionalExtension;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use smelt_control::{
    SubmissionId,
    public_status::{PublicReason, PublicState},
};
use std::{cmp::Reverse, collections::BTreeSet};

/// Spelling hints for speech recognition, with the names of the tools themselves.
/// Only short project labels, never paths, titles or session contents.
pub(crate) fn speech_vocabulary(app: &Shared) -> Option<String> {
    let mut projects = BTreeSet::new();
    'nodes: for live in app
        .nodes
        .names()
        .filter_map(|n| app.nodes.inventory(n).ok())
    {
        for listed in &live.sessions {
            let name = &listed.session.project;
            if name.len() <= 40
                && name.starts_with(char::is_alphanumeric)
                && name
                    .chars()
                    .all(|c| c.is_alphanumeric() || "-_.".contains(c))
            {
                projects.insert(name.to_owned());
                if projects.len() == 12 {
                    break 'nodes;
                }
            }
        }
    }
    if projects.is_empty() {
        return None;
    }
    projects.extend(["smelt".into(), "agent-mux".into()]);
    Some(projects.into_iter().collect::<Vec<_>>().join(", "))
}

#[derive(Deserialize, JsonSchema)]
#[serde(tag = "action", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Query {
    List(Filters),
    Projects { node: Option<String> },
    Watch(watch::Scope),
    Watches {},
    Unwatch { session: i64 },
    Turn { session: i64, turn: u64 },
    Requests { session: i64 },
    Get { session: i64 },
    Last { session: i64 },
    Messages { session: i64, limit: Option<u8> },
    Ask { session: i64, text: String },
    Submission { session: i64, submission: String },
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct Filters {
    node: Option<String>,
    project: Option<String>,
    status: Option<Status>,
    /// Newest status update first by default. Finished selects only finished turns.
    sort: Option<Sort>,
    limit: Option<usize>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Status {
    Running,
    Idle,
    Completed,
    Interrupted,
    NeedsAttention,
    Waiting,
}

#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum Sort {
    Active,
    Finished,
}

pub(super) fn resolve(app: &Shared, session: i64) -> Result<(String, String)> {
    app.db.transaction(|db, _| {
        db.query_row(
            "SELECT node,target FROM coding_refs WHERE id=?",
            [session],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()?
        .context("unknown session number; list sessions again")
    })
}

pub(super) async fn query(app: Shared, query: Query) -> Result<Value> {
    let (session, read) = match query {
        Query::List(filters) => return list(&app, filters),
        Query::Projects { node } => return Ok(projects(&app, node.as_deref()).await),
        Query::Watch(scope) => return watch::add(&app, scope),
        Query::Watches {} => return watch::list(&app),
        Query::Unwatch { session } => return watch::remove(&app, session),
        Query::Get { session } => (session, Read::Get {}),
        Query::Last { session } => (session, Read::Last {}),
        Query::Turn { session, turn } => (session, Read::Turn { turn }),
        Query::Requests { session } => (session, Read::Requests {}),
        Query::Messages { session, limit } => (session, Read::Messages { limit }),
        Query::Ask { session, text } => (session, Read::Ask { text }),
        Query::Submission {
            session,
            submission,
        } => (session, Read::Submission { submission }),
    };
    let (node, target) = resolve(&app, session)?;
    let status = matches!(read, Read::Get {});
    let call = Call::Read { target, read };
    call.validate()?;
    let reply = app.nodes.call(&node, call).await?;
    if status {
        return identify(reply, &node, session, app.nodes.can_control(&node));
    }
    Ok(reply)
}

fn nodes<'a>(app: &'a Shared, selected: Option<&'a str>) -> Vec<&'a str> {
    selected.map_or_else(|| app.nodes.names().collect(), |node| vec![node])
}

// One slow node must not delay starting reads on the others.
async fn projects(app: &Shared, node: Option<&str>) -> Value {
    let replies = nodes(app, node).into_iter().map(|node| async move {
        match app.nodes.call::<Value>(node, Call::Projects).await {
            Ok(names) => {
                json!({"node":node,"projects":names,"control":app.nodes.can_control(node)})
            }
            Err(e) => json!({"node":node,"error":e.to_string()}),
        }
    });
    Value::Array(join_all(replies).await)
}

/// How the model sees a session: by number, without its raw target.
fn identify(mut row: Value, node: &str, number: i64, control: bool) -> Result<Value> {
    let fields = row.as_object_mut().context("invalid session metadata")?;
    fields.remove("target");
    fields.extend([
        ("session".into(), json!(number)),
        ("node".into(), json!(node)),
        ("control".into(), json!(control)),
    ]);
    Ok(row)
}

pub(super) fn number(app: &Shared, node: &str, target: &str) -> Result<i64> {
    app.db.transaction(|db, _| number_in(db, node, target))
}

// Numbers are never reused, so an old chat reference cannot reach another session.
fn number_in(db: &rusqlite::Connection, node: &str, target: &str) -> Result<i64> {
    let existing = db
        .query_row(
            "SELECT id FROM coding_refs WHERE node=? AND target=?",
            [node, target],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = existing {
        return Ok(id);
    }
    db.execute(
        "INSERT INTO coding_refs(node,target) VALUES(?,?)",
        [node, target],
    )?;
    Ok(db.last_insert_rowid())
}

pub(super) struct Found {
    pub number: i64,
    pub node: String,
    pub listed: Listed,
    control: bool,
    tracking: Vec<SubmissionId>,
}

impl Found {
    fn view(&self) -> Result<Value> {
        let mut row = identify(json!(self.listed), &self.node, self.number, self.control)?;
        if !self.tracking.is_empty() {
            row["tracking"] = json!(self.tracking);
        }
        Ok(row)
    }
}

/// Live sessions, and why any may be missing.
pub(super) fn sessions(
    app: &Shared,
    node: Option<&str>,
    project: Option<&str>,
) -> Result<(Vec<Found>, Vec<Value>)> {
    let mut found = Vec::new();
    let mut errors = Vec::new();
    for node in nodes(app, node) {
        let live = match app.nodes.inventory(node) {
            Ok(live) => live,
            Err(e) => {
                errors.push(json!({"node":node,"error":e.to_string()}));
                continue;
            }
        };
        for other in &live.incompatible {
            errors.push(json!({"node":node,"error":other.to_string()}));
        }
        let control = app.nodes.can_control(node);
        app.db.transaction(|db, _| {
            let receipts = Receipt::all(db)?;
            for listed in &live.sessions {
                let target = &listed.session.target;
                let sent = receipts
                    .iter()
                    .filter(|r| r.node == node && r.target == *target);
                found.push(Found {
                    number: number_in(db, node, target)?,
                    node: node.into(),
                    listed: listed.clone(),
                    control,
                    tracking: sent.filter_map(|r| r.submission.clone()).collect(),
                });
            }
            Ok(())
        })?;
    }
    if let Some(project) = project {
        let names = found.iter().map(|f| f.listed.session.project.as_str());
        let names = matching(names, project)?;
        found.retain(|f| names.contains(&f.listed.session.project));
    }
    Ok((found, errors))
}

impl Filters {
    fn matches(&self, Listed { session, .. }: &Listed) -> bool {
        let state = session.state;
        let reason = session.reason;
        if matches!(self.sort, Some(Sort::Finished)) && session.last_finished_at_ms.is_none() {
            return false;
        }
        match self.status {
            None => true,
            Some(Status::Running) => state == PublicState::Busy,
            Some(Status::Idle) => state == PublicState::Idle,
            Some(Status::Completed) => {
                state == PublicState::Completed || reason == Some(PublicReason::TurnComplete)
            }
            Some(Status::Interrupted) => reason == Some(PublicReason::Interrupted),
            Some(Status::NeedsAttention) => state == PublicState::NeedsAttention,
            Some(Status::Waiting) => state == PublicState::Waiting,
        }
    }
}

/// The one project to launch. The confirmation shows this name, not the spoken one.
pub(super) fn launchable(names: &[String], project: &str) -> Result<String> {
    if names.iter().any(|name| name == project) {
        return Ok(project.to_owned());
    }
    let mut found = matching(names.iter().map(String::as_str), project)?;
    ensure!(
        found.len() <= 1,
        "Ambiguous project: {found:?}. Ask which one."
    );
    found
        .pop_first()
        .context("unknown project; list projects to compare names")
}

/// The names a spoken project means. Prefers literal names, then ignores word
/// separators.
fn matching<'a>(names: impl Iterator<Item = &'a str>, project: &str) -> Result<BTreeSet<String>> {
    let names: BTreeSet<_> = names.map(str::to_owned).collect();
    let pick = |test: &dyn Fn(&str) -> bool| -> BTreeSet<_> {
        names.iter().filter(|name| test(name)).cloned().collect()
    };
    let literal = pick(&|name| name.eq_ignore_ascii_case(project));
    if !literal.is_empty() {
        return Ok(literal);
    }
    let spoken = |s: &str| s.replace([' ', '-', '_', '.'], "").to_lowercase();
    let key = spoken(project);
    let relaxed = pick(&|name| !key.is_empty() && spoken(name) == key);
    ensure!(
        relaxed.len() <= 1,
        "Ambiguous project: {relaxed:?}. Ask which one."
    );
    Ok(relaxed)
}

fn list(app: &Shared, filters: Filters) -> Result<Value> {
    ensure!(filters.limit != Some(0), "limit must be positive");
    let (mut found, errors) = sessions(app, filters.node.as_deref(), filters.project.as_deref())?;
    found.retain(|f| filters.matches(&f.listed));
    found.sort_by_key(|f| {
        let time = match filters.sort {
            Some(Sort::Finished) => f.listed.session.last_finished_at_ms,
            _ => Some(f.listed.updated_at_ms),
        };
        (Reverse(time), f.number)
    });
    let limit = filters.limit.unwrap_or(found.len());
    let views: Vec<_> = found
        .iter()
        .take(limit)
        .map(Found::view)
        .collect::<Result<_>>()?;
    Ok(json!({"sessions":views, "total":found.len(), "errors":errors}))
}

#[test]
fn spoken_names_match_projects_but_never_guess_between_them() {
    let find = |names: &[&str], project: &str| matching(names.iter().copied(), project);
    let hyphen = BTreeSet::from(["remote-configs".to_owned()]);
    assert_eq!(
        find(&["remote-configs", "demo"], "Remote Configs").unwrap(),
        hyphen
    );
    let both = ["remote-configs", "remote_configs"];
    assert!(find(&both, "remote configs").is_err());
    assert_eq!(find(&both, "Remote-Configs").unwrap(), hyphen);

    let names = ["Demo", "demo", "harness-lab"].map(str::to_owned);
    assert_eq!(launchable(&names, "Harness Lab").unwrap(), "harness-lab");
    assert_eq!(launchable(&names, "demo").unwrap(), "demo");
    assert!(launchable(&names, "DEMO").is_err());
    assert!(launchable(&names, "harness").is_err());
}

#[test]
fn session_numbers_survive_restart_and_never_retarget() {
    let dir = tempfile::tempdir().unwrap();
    let app = crate::App::open(dir.path()).unwrap();
    let id = number(&app, "dev", "live").unwrap();
    assert_ne!(number(&app, "dev", "other").unwrap(), id);
    drop(app);
    let app = crate::App::open(dir.path()).unwrap();
    assert_ne!(number(&app, "second", "live").unwrap(), id);
    assert_ne!(number(&app, "dev", "replacement").unwrap(), id);
    assert_eq!(number(&app, "dev", "live").unwrap(), id);
    assert_eq!(resolve(&app, id).unwrap(), ("dev".into(), "live".into()));
}
