//! Keeps read-only calendars in step with their source, and imports
//! iCalendar files into local calendars.

mod caldav;
mod ics;

use super::calendars::{Account, Calendar, Source};
use super::entries::{Entry, Override};
use super::recurrence::Start;
use super::*;
use crate::Shared;
pub use caldav::discover;
use std::collections::{HashMap, HashSet};
use std::time::Duration;

/// How often remote calendars refresh.
const EVERY: Duration = Duration::from_secs(5 * 60);
/// A one-off event that ended longer ago than this is not kept.
const KEEP_PAST_MS: i64 = 365 * 86_400_000;

pub async fn start(app: Shared) {
    let mut timer = tokio::time::interval(EVERY);
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        timer.tick().await;
        let remote = app.db.transaction(|db, _| {
            Ok(calendars::list(db)?
                .into_iter()
                .filter(|c| !c.editable())
                .map(|c| c.id)
                .collect::<Vec<_>>())
        });
        for id in remote.unwrap_or_default() {
            if let Err(e) = refresh(&app, &id).await {
                eprintln!("calendar sync: {e}");
            }
        }
    }
}

/// The documents of a feed, unless its ETag is still `state`.
async fn feed(
    http: &reqwest::Client,
    url: &str,
    state: Option<&str>,
) -> Result<Option<(Option<String>, Vec<String>)>> {
    let mut req = http.get(url).timeout(Duration::from_secs(30));
    if let Some(tag) = state {
        req = req.header(reqwest::header::IF_NONE_MATCH, tag);
    }
    let res = req.send().await?;
    if res.status() == reqwest::StatusCode::NOT_MODIFIED {
        return Ok(None);
    }
    let res = res.error_for_status()?;
    let tag = res
        .headers()
        .get(reqwest::header::ETAG)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    Ok(Some((tag, vec![res.text().await?])))
}

/// Fetches a remote calendar and replaces its entries; a failure is kept on
/// the calendar for the app to show.
pub async fn refresh(app: &Shared, id: &str) -> Result<Calendar> {
    let (calendar, account) = app.db.transaction(|db, _| {
        let c = find::<Calendar>(db, id)?;
        let a = c
            .account_id
            .as_deref()
            .map(|a| find::<Account>(db, a))
            .transpose()?;
        Ok((c, a))
    })?;
    let url = calendar
        .url
        .as_deref()
        .context("a local calendar has nothing to sync")?;
    let state = calendar.sync_state.as_deref();
    let fetched = match (calendar.source, &account) {
        (Source::Caldav, Some(account)) => caldav::fetch(&app.http, account, url, state).await,
        (Source::Ics, _) => feed(&app.http, url, state).await,
        _ => Err(anyhow::anyhow!("a local calendar has nothing to sync")),
    };
    let parsed = fetched.and_then(|f| {
        f.map(|(tag, docs)| -> Result<_> {
            let mut events = vec![];
            for doc in &docs {
                events.extend(ics::parse(doc)?);
            }
            Ok((tag, events))
        })
        .transpose()
    });
    app.db.transaction(|db, events| {
        let mut c = find::<Calendar>(db, id)?;
        match parsed {
            Ok(Some((tag, list))) => {
                store(db, events, &c.id, list, true)?;
                c.sync_state = tag;
                c.sync_error = None;
            }
            Ok(None) => c.sync_error = None,
            Err(e) => c.sync_error = Some(format!("{e:#}")),
        }
        c.synced_at = Some(now());
        c.save(db)?;
        c.emit(events, "updated");
        Ok(c)
    })
}

/// Copies the events of an iCalendar file into a local calendar. Events
/// imported before (same UID) are updated rather than duplicated.
pub fn import(s: &Store, calendar: &str, text: &str) -> Result<V> {
    let list = ics::parse(text)?;
    s.transaction(|db, events| {
        let c = find::<Calendar>(db, calendar)?;
        ensure!(c.editable(), "import into a local calendar");
        let n = store(db, events, &c.id, list, false)?;
        Ok(json!({"imported":n}))
    })
}

fn kind(start: Start) -> (Option<String>, Option<i64>) {
    match start {
        Start::Day(d) => (Some(d.to_string()), None),
        Start::At(ms) => (None, Some(ms)),
    }
}

/// Writes events to a calendar as entries keyed by UID. A `mirror` of a remote
/// source skips one-off events that ended long ago and drops entries the
/// source no longer has. Returns how many were stored.
fn store(
    db: &Connection,
    events: &mut Vec<V>,
    calendar: &str,
    list: Vec<ics::Event>,
    mirror: bool,
) -> Result<usize> {
    let ms = now();
    let mut series: HashMap<String, (Option<ics::Event>, Vec<ics::Event>)> = HashMap::new();
    for e in list {
        let slot = series.entry(e.uid.clone()).or_default();
        if e.recurrence_id.is_some() {
            slot.1.push(e);
        } else {
            slot.0 = Some(e);
        }
    }
    // A changed occurrence without its series stands alone.
    let mut items = vec![];
    for (uid, (master, changes)) in series {
        match master {
            Some(m) => items.push((uid, m, changes)),
            None => {
                for c in changes {
                    let uid = format!("{uid}/{}", c.recurrence_id.clone().unwrap_or_default());
                    items.push((
                        uid,
                        ics::Event {
                            recurrence_id: None,
                            rrule: None,
                            ..c
                        },
                        vec![],
                    ));
                }
            }
        }
    }
    let mut kept = HashSet::new();
    for (uid, e, changes) in items {
        let end = match e.end {
            Start::Day(d) => Clock::default().midnight(d)?,
            Start::At(t) => t,
        };
        if mirror && e.rrule.is_none() && end < ms - KEEP_PAST_MS {
            continue;
        }
        let existing: Option<String> = db
            .query_row(
                "SELECT id FROM entries WHERE calendar_id=? AND uid=?",
                params![calendar, uid],
                |r| r.get(0),
            )
            .optional()?;
        let (id, created_at, tag_ids) = match &existing {
            Some(id) => {
                let old = find::<Entry>(db, id)?;
                (old.id, old.created_at, old.tag_ids)
            }
            None => (new_id(db, "entries", None)?, ms, vec![]),
        };
        let mut overrides: Vec<Override> = e
            .excluded
            .iter()
            .map(|rid| Override {
                recurrence_id: rid.clone(),
                cancelled: true,
                ..Default::default()
            })
            .collect();
        for c in changes {
            let (start_on, start_at) = kind(c.start);
            let (end_on, end_at) = kind(c.end);
            overrides.retain(|o| Some(&o.recurrence_id) != c.recurrence_id.as_ref());
            overrides.push(Override {
                recurrence_id: c.recurrence_id.unwrap_or_default(),
                cancelled: c.status == entries::Status::Cancelled,
                start_on,
                end_on,
                start_at,
                end_at,
                title: c.title,
                notes: c.notes,
                location: c.location,
            });
        }
        let (start_on, start_at) = kind(e.start);
        let (end_on, end_at) = kind(e.end);
        let entry = Entry {
            id,
            calendar_id: calendar.to_owned(),
            task_id: None,
            habit_id: None,
            project_id: None,
            title: Some(e.title.unwrap_or_else(|| "Untitled".into())),
            notes: e.notes,
            location: e.location,
            start_on,
            end_on,
            start_at,
            end_at,
            tz: e.tz,
            rrule: e.rrule,
            status: e.status,
            busy: e.busy,
            reminders: vec![],
            tag_ids,
            uid: Some(uid.clone()),
            overrides,
            created_at,
            updated_at: ms,
        };
        // An event this app cannot represent is left out, not the calendar.
        if let Err(err) = entry.save(db) {
            eprintln!("calendar sync: skipped {uid}: {err:#}");
            continue;
        }
        kept.insert(uid);
    }
    if mirror {
        let stale: Vec<String> = db
            .prepare("SELECT id,uid FROM entries WHERE calendar_id=?")?
            .query_map([calendar], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
            })?
            .filter_map(|r| r.ok())
            .filter(|(_, uid)| uid.as_ref().is_none_or(|u| !kept.contains(u)))
            .map(|(id, _)| id)
            .collect();
        for id in stale {
            entries::unlink_tasks(db, events, "id=?", &id)?;
            db.execute("DELETE FROM entries WHERE id=?", [&id])?;
        }
    }
    events.push(json!({"type":"entries"}));
    Ok(kept.len())
}
