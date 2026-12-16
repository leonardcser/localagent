use crate::planning::Clock;
use crate::{Shared, store, text};
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Local, NaiveDate, NaiveDateTime, TimeZone, Timelike};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value as V, json};
use std::time::Duration;

pub fn date(s: &str) -> Result<DateTime<Local>> {
    if let Ok(t) = DateTime::parse_from_rfc3339(s) {
        return Ok(t.with_timezone(&Local));
    }
    let naive = if s.len() == 10 {
        s.parse::<NaiveDate>()?.and_hms_opt(6, 0, 0).unwrap()
    } else {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").or_else(|_| s.parse())?
    };
    Local
        .from_local_datetime(&naive)
        .earliest()
        .context("invalid local time")
}
fn next(expr: &str) -> Result<i64> {
    let cron = expr.parse::<croner::Cron>()?;
    Ok(cron
        .find_next_occurrence(&Local::now(), false)?
        .timestamp_millis())
}
#[derive(Deserialize, JsonSchema)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
pub enum Cron {
    List,
    Delete {
        id: String,
    },
    Create {
        message: String,
        at: Option<String>,
        expression: Option<String>,
    },
}

pub fn cron(app: &Shared, request: Cron) -> Result<V> {
    match request {
        Cron::List => Ok(json!(app.db.list("cron")?)),
        Cron::Delete { id } => app.db.transaction(|db, _| {
            store::get(db, "cron", &id)?.context("unknown job")?;
            store::remove(db, "cron", &id)?;
            Ok(json!("deleted"))
        }),
        Cron::Create {
            message,
            at,
            expression,
        } => {
            let expr = expression.unwrap_or_default();
            ensure!(!message.trim().is_empty(), "message required");
            let due = if expr.is_empty() {
                date(&at.context("at or expression required")?)?.timestamp_millis()
            } else {
                next(&expr)?
            };
            ensure!(
                due > Local::now().timestamp_millis(),
                "schedule must be in the future"
            );
            let id = uuid::Uuid::new_v4().to_string();
            let job = json!({"id":id,"message":message,"expression":expr,"due":due});
            app.db.put("cron", &id, &job)?;
            Ok(job)
        }
    }
}

fn reminders(app: &Shared, now: i64) -> Result<()> {
    let notices = app.db.transaction(|db, events| {
        let last = store::get(db, "settings", "checkpoint")?
            .and_then(|v| v.as_i64())
            .unwrap_or(now - 60000)
            .max(now - 86400000);
        let notices = crate::planning::reminders(db, &Clock::default(), last, now)?;
        for msg in &notices {
            store::Store::insert_message(db, events, "reminder", msg, json!([]), json!([]))?;
        }
        store::put(db, "settings", "checkpoint", &json!(now))?;
        Ok(notices)
    })?;
    for msg in notices {
        app.push.notify(app, &msg, "/agent");
    }
    Ok(())
}
/// Sends each evening nudge once a day, from its time until two hours later
/// (a server down at the time skips a stale one).
fn evening(app: &Shared, now: DateTime<Local>) -> Result<()> {
    let sent = app.db.transaction(|db, events| {
        let today = Clock::load(db, None)?.counted_day(now.timestamp_millis())?;
        let mut last = store::get(db, "settings", "eveningSent")?.unwrap_or(json!({}));
        let mut sent = vec![];
        for (nudge, at) in crate::planning::Evening::load(db)?.nudges() {
            let late = now.time() - at;
            if late < chrono::Duration::zero()
                || late > chrono::Duration::hours(2)
                || last[nudge.key()] == today.to_string()
            {
                continue;
            }
            last[nudge.key()] = json!(today.to_string());
            if let Some(msg) = nudge.message(db, today)? {
                store::Store::insert_message(db, events, "reminder", &msg, json!([]), json!([]))?;
                sent.push((msg, nudge.url()));
            }
        }
        store::put(db, "settings", "eveningSent", &last)?;
        Ok(sent)
    })?;
    for (msg, url) in sent {
        app.push.notify(app, &msg, url);
    }
    Ok(())
}
/// One pass of the delivery loops. Evening nudges are left out: they follow
/// the wall clock and have their own tests.
#[cfg(test)]
pub(crate) async fn tick(app: &Shared) -> Result<()> {
    let now = Local::now();
    let ms = now.timestamp_millis();
    reminders(app, ms)?;
    events_due(app, ms).await?;
    checkin_due(app, now).await
}
async fn events_due(app: &Shared, ms: i64) -> Result<()> {
    let _lock = app.turns.events.lock().await;
    for job in app.db.list("cron")? {
        if job["due"].as_i64().context("missing due time")? > ms {
            continue;
        }
        let id = text(&job, "id");
        let original = text(&job, "message");
        let (reply, history) = match crate::agent::event(app, original).await {
            Ok((msg, h)) => (msg, Some(h)),
            Err(e) => {
                eprintln!("event relay: {e}");
                (original.to_owned(), None)
            }
        };
        // A cancelled/rescheduled job may have changed while the model was responding.
        let sent = app.db.transaction(|db, events| {
            if store::get(db, "cron", id)?.as_ref() != Some(&job) {
                return Ok(false);
            }
            store::Store::insert_message(db, events, "cron", &reply, json!([]), json!([]))?;
            if let Some(h) = history {
                store::put(db, "sessions", "events", &h)?;
            }
            let expr = text(&job, "expression");
            if expr.is_empty() {
                store::remove(db, "cron", id)?;
            } else {
                let mut upcoming = job.clone();
                upcoming["due"] = json!(next(expr)?);
                store::put(db, "cron", id, &upcoming)?;
            }
            Ok(true)
        })?;
        if sent {
            app.push.notify(app, &reply, "/agent");
        }
    }
    Ok(())
}
async fn checkin_due(app: &Shared, now: DateTime<Local>) -> Result<()> {
    let ms = now.timestamp_millis();
    let [start, end] = app.cfg.active_hours;
    let hour = now.hour();
    let active = if start < end {
        (start..end).contains(&hour)
    } else {
        hour >= start || hour < end
    };
    let interval = app.cfg.checkin_minutes as i64 * 60000;
    if interval > 0
        && active
        && app
            .db
            .get("settings", "checkin")?
            .and_then(|v| v.as_i64())
            .unwrap_or_default()
            + interval
            <= ms
    {
        app.db.put("settings", "checkin", &json!(ms))?;
        crate::checkin::run(app).await?;
    }
    Ok(())
}
pub async fn start(app: Shared) {
    // A slow model or news service must never delay a task reminder.
    tokio::join!(
        periodic(|| async { reminders(&app, Local::now().timestamp_millis()) }),
        periodic(|| async { evening(&app, Local::now()) }),
        periodic(|| events_due(&app, Local::now().timestamp_millis())),
        periodic(|| checkin_due(&app, Local::now()))
    );
}
async fn periodic<F: Future<Output = Result<()>>>(work: impl Fn() -> F) {
    let mut timer = tokio::time::interval(Duration::from_secs(15));
    timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        timer.tick().await;
        if let Err(e) = work().await {
            eprintln!("scheduler: {e}")
        }
    }
}
