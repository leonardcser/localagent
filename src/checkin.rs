use crate::{Shared, agent, store::Store, tools};
use anyhow::{Result, ensure};
use chrono::{Local, Timelike};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value as V, json};
use smelt_sdk::{Budget, Tool};
use std::time::Duration;

#[derive(Deserialize, JsonSchema)]
#[serde(tag = "action", rename_all = "lowercase", deny_unknown_fields)]
enum Decision {
    Skip {
        reason: String,
    },
    Send {
        message: String,
        reason: String,
        #[serde(default)]
        stories: Vec<String>,
    },
}
impl Decision {
    fn validate(self, urls: &[String]) -> Result<Option<String>> {
        let (message, reason) = match self {
            Decision::Skip { reason } => (None, reason),
            Decision::Send {
                message,
                reason,
                stories,
            } => {
                let mut visible = message.clone();
                for url in stories {
                    ensure!(urls.contains(&url), "unknown story URL");
                    let target = format!("]({url})");
                    ensure!(message.contains(&target), "include every story link");
                    visible = visible.replace(&target, "]");
                }
                ensure!(!visible.contains("]("), "list each story URL in stories");
                ensure!(
                    !message.trim().is_empty() && visible.chars().count() <= 280,
                    "message must be 1 to 280 characters"
                );
                (Some(message), reason)
            }
        };
        ensure!(!reason.trim().is_empty(), "reason required");
        Ok(message)
    }
}
fn midnight() -> i64 {
    let t = Local::now();
    t.date_naive()
        .and_hms_opt(0, 0, 0)
        .unwrap()
        .and_local_timezone(Local)
        .earliest()
        .map(|t| t.timestamp_millis())
        .unwrap_or(t.timestamp_millis() - i64::from(t.num_seconds_from_midnight()) * 1000)
}
fn allowed(db: &rusqlite::Connection, max: usize) -> Result<bool> {
    let n: i64 = db.query_row(
        "SELECT count(*) FROM messages WHERE ts>=? AND json_extract(data,'$.source')='heartbeat'",
        [midnight()],
        |r| r.get(0),
    )?;
    Ok((n as usize) < max)
}
pub async fn run(app: &Shared) -> Result<()> {
    let _guard = app.turns.checkin.lock().await;
    if !app
        .db
        .transaction(|db, _| allowed(db, app.cfg.max_daily_messages))?
    {
        return Ok(());
    }
    let (news, papers, location) = tokio::join!(
        tools::stories(app, "tech_news"),
        tools::stories(app, "ai_papers"),
        tools::location(app)
    );
    let (tasks, sent, suggestions) = app.db.transaction(|db, _| {
        let clock = crate::planning::Clock::load(db, None)?;
        let today = clock.today()?;
        let suggestions = if Local::now().hour() >= 17 && allowed(db, 1)? {
            crate::planning::opportunities(db, today)?
        } else {
            Vec::new()
        };
        let tasks = crate::planning::due_today(db, &clock, today)?;
        let mut stmt = db.prepare(
            "SELECT json_extract(data,'$.content') FROM messages
             WHERE ts>=? AND json_extract(data,'$.source')='heartbeat' ORDER BY id",
        )?;
        let since = (Local::now() - chrono::Duration::hours(48)).timestamp_millis();
        let sent = stmt
            .query_map([since], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok((tasks, sent, suggestions))
    })?;
    let payload = json!({
        "due":tasks, "news":news.ok(), "papers":papers.ok(),
        "location":location.ok(), "already_sent":sent, "optional_habit_suggestions":suggestions
    });
    decide(app, payload).await?;
    Ok(())
}
pub(crate) async fn decide(app: &Shared, payload: V) -> Result<String> {
    let mut urls = Vec::new();
    for feed in ["news", "papers"] {
        for story in payload[feed].as_array().into_iter().flatten() {
            if let Some(url) = story["url"].as_str() {
                urls.push(url.into());
            }
        }
    }
    let checkin = Tool::sync(
        "checkin",
        "Call alone to record exactly one decision. Only send an important message.",
        move |decision: Decision, _| decision.validate(&urls),
    )?
    .terminal();
    let outcome = app
        .client
        .agent(&app.model)
        .system_prompt(format!(
            "{}\n{}\n{}",
            agent::prompt(app),
            agent::local_time(app),
            include_str!("../prompts/checkin-system.txt")
        ))
        .tools(checkin)
        .require_terminal_tool()
        .budget(
            Budget::new()
                .max_rounds(app.cfg.max_iterations)
                .timeout(Duration::from_secs(90)),
        )
        .turn(payload.to_string())
        .session_id("checkin")
        .run()
        .await;
    let Some(message) = outcome.tool_result::<Option<String>>()? else {
        return Ok(String::new());
    };
    let delivered = app.db.transaction(|db, e| {
        if !allowed(db, app.cfg.max_daily_messages)? {
            return Ok(false);
        }
        Store::insert_message(db, e, "heartbeat", &message, json!([]), json!([]))?;
        Ok(true)
    })?;
    if !delivered {
        return Ok(String::new());
    }
    app.push.notify(app, &message, "/agent");
    Ok(message)
}
