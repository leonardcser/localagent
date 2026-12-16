//! The two evening nudges: what is still at stake tonight, and a short day
//! review. Both are plain summaries of habits and tasks, sent at most once a
//! day at times the user picks.

use super::habits::Tracker;
use super::*;
use chrono::{Duration, NaiveDate, NaiveTime};

/// Local "HH:MM" times of the nudges; empty turns one off.
#[derive(Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Evening {
    pub at_stake: String,
    pub review: String,
}
impl Default for Evening {
    fn default() -> Self {
        Self {
            at_stake: "20:00".into(),
            review: "21:30".into(),
        }
    }
}
impl Evening {
    pub fn load(db: &Connection) -> Result<Self> {
        Ok(crate::store::get(db, "settings", "evening")?
            .map(serde_json::from_value)
            .transpose()?
            .unwrap_or_default())
    }
    /// The nudges with a time set, each with its time and page.
    pub fn nudges(&self) -> impl Iterator<Item = (Nudge, NaiveTime)> {
        [
            (Nudge::AtStake, &self.at_stake),
            (Nudge::Review, &self.review),
        ]
        .into_iter()
        .filter_map(|(n, at)| Some((n, NaiveTime::parse_from_str(at, "%H:%M").ok()?)))
    }
}

pub(super) fn set_evening(s: &Store, e: Evening) -> Result<V> {
    for at in [&e.at_stake, &e.review] {
        ensure!(
            at.is_empty() || NaiveTime::parse_from_str(at, "%H:%M").is_ok(),
            "times must be HH:MM"
        );
    }
    s.transaction(|db, events| {
        crate::store::put(db, "settings", "evening", &json!(e))?;
        events.push(json!({"type":"habits"}));
        Ok(json!(e))
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Nudge {
    AtStake,
    Review,
}
impl Nudge {
    pub fn key(self) -> &'static str {
        match self {
            Self::AtStake => "atStake",
            Self::Review => "review",
        }
    }
    /// The page the notification opens: Today, with habits and focus.
    pub fn url(self) -> &'static str {
        "/"
    }
    /// The message for `today`, or None when there is nothing to say.
    pub fn message(self, db: &Connection, today: NaiveDate) -> Result<Option<String>> {
        match self {
            Self::AtStake => at_stake(db, today),
            Self::Review => review(db, today),
        }
    }
}

/// "A, B and 2 more" from at most three names.
fn names(list: &[String]) -> String {
    let shown = &list[..list.len().min(3)];
    let rest = list.len() - shown.len();
    match (shown, rest) {
        ([only], 0) => only.clone(),
        (_, 0) => format!(
            "{} and {}",
            shown[..shown.len() - 1].join(", "),
            shown[shown.len() - 1]
        ),
        _ => format!("{} and {rest} more", shown.join(", ")),
    }
}

fn open_today(db: &Connection, today: NaiveDate) -> Result<Vec<Task>> {
    let clock = Clock::default();
    let mut list = open_tasks(db)?;
    list.retain(|t| t.in_today(today, &clock));
    list.sort_by_key(|t| std::cmp::Reverse(t.priority));
    Ok(list)
}

fn at_stake(db: &Connection, today: NaiveDate) -> Result<Option<String>> {
    let tr = Tracker::load(db)?;
    let mut streaks = vec![];
    for h in tr
        .habits
        .iter()
        .filter(|h| h.weekly_goal == 0 && !h.negative)
    {
        if !tr.open(h, today) {
            continue;
        }
        let (count, _) = tr.streak(h, today)?;
        if count > 0 {
            streaks.push((count, h.title.clone()));
        }
    }
    streaks.sort_by_key(|s| std::cmp::Reverse(s.0));
    // The day's focus tasks are what matter tonight; without any, all of today's.
    let open = open_today(db, today)?;
    let day = today.to_string();
    let focus: Vec<_> = open
        .iter()
        .filter(|t| t.focus.contains(&day))
        .map(|t| t.title.clone())
        .collect();
    let (label, tasks) = if focus.is_empty() {
        ("Still to do", open.into_iter().map(|t| t.title).collect())
    } else {
        ("Focus still open", focus)
    };
    let mut parts = vec![];
    if let Some((longest, _)) = streaks.first() {
        let list: Vec<_> = streaks.iter().map(|(_, t)| t.clone()).collect();
        parts.push(format!(
            "{} still open, {longest} days on the line.",
            names(&list)
        ));
    }
    if !tasks.is_empty() {
        parts.push(format!("{label}: {}.", names(&tasks)));
    }
    Ok((!parts.is_empty()).then(|| parts.join(" ")))
}

fn review(db: &Connection, today: NaiveDate) -> Result<Option<String>> {
    let tr = Tracker::load(db)?;
    let unrated: Vec<_> = tr
        .habits
        .iter()
        .filter(|h| h.rating && tr.open(h, today))
        .filter(|h| h.amount_on(&today.to_string()) == 0)
        .map(|h| h.title.clone())
        .collect();
    let tomorrow = (today + Duration::days(1)).to_string();
    let focus = open_tasks(db)?
        .iter()
        .filter(|t| t.focus.contains(&tomorrow))
        .count();
    let mut steps = vec![];
    if !unrated.is_empty() {
        steps.push(format!("rate {}", names(&unrated)));
    }
    if focus == 0 {
        steps.push("pick tomorrow's focus".to_owned());
    }
    if steps.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!("Day review: {}.", steps.join(" and "))))
}
