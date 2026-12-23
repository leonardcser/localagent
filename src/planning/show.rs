//! `show`: puts items on the user's screen. The tool only checks the request;
//! the app reads its arguments from the turn's activity and draws the rows
//! live from its own stores, so the reply and a call screen show the same.

use super::*;
use crate::Shared;
use schemars::JsonSchema;
use smelt_sdk::Tool;
use std::sync::Arc;

const SHOW: &str = "Display items on the user's screen as live rows, the way the app shows them. \
kind: tasks or goals with ids from list results, in display order; or habits with ids, or none for the day's routine. \
day (YYYY-MM-DD) is the habits' day, default today. title: a short heading such as Due today. \
Use it when the user asks to see items or the answer lists several, then summarize briefly in chat instead of repeating each item.";

#[derive(Deserialize, JsonSchema, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Kind {
    Tasks,
    Habits,
    Goals,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Show {
    kind: Kind,
    /// Ids from list results, in display order.
    #[serde(default)]
    ids: Vec<String>,
    /// The habits' day, YYYY-MM-DD. Defaults to today.
    day: Option<String>,
    /// A short heading.
    #[expect(dead_code, reason = "the app draws it")]
    title: Option<String>,
}

pub fn tool(app: &Shared) -> Result<Tool> {
    let app = Arc::downgrade(app);
    Ok(Tool::sync("show", SHOW, move |show: Show, _| {
        let app = app.upgrade().context("application closed")?;
        app.db.transaction(|db, _| show.check(db))
    })?)
}

impl Show {
    fn check(&self, db: &Connection) -> Result<String> {
        if let Some(day) = &self.day {
            time::day(day)?;
        }
        let (table, noun) = match self.kind {
            Kind::Tasks => ("tasks", "task"),
            Kind::Habits => ("habits", "habit"),
            Kind::Goals => ("goals", "goal"),
        };
        if self.ids.is_empty() {
            ensure!(
                matches!(self.kind, Kind::Habits),
                "ids required for {table}"
            );
            return Ok("Shown: the day's habits".into());
        }
        ensure!(self.ids.len() <= 50, "show at most 50 items");
        let mut exists = db.prepare(&format!("SELECT 1 FROM {table} WHERE id = ?1"))?;
        let mut missing = Vec::new();
        for id in &self.ids {
            if !exists.exists([id])? {
                missing.push(id.as_str());
            }
        }
        ensure!(
            missing.is_empty(),
            "unknown {noun} ids: {}",
            missing.join(", ")
        );
        let n = self.ids.len();
        Ok(format!(
            "Shown: {n} {noun}{}",
            if n == 1 { "" } else { "s" }
        ))
    }
}
