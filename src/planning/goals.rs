//! Goals: what the user works toward over a period, and why. Tasks and habits
//! link to one goal each, a subtask through its parent; sessions record the
//! time spent on it.

use super::*;
use chrono::{Datelike, Days, Months, NaiveDate};
use std::collections::BTreeMap;

/// How long a goal runs: only for grouping, its dates are the period.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Horizon {
    #[default]
    Week,
    Month,
    Quarter,
    Year,
    Custom,
}
impl Horizon {
    fn as_str(self) -> &'static str {
        match self {
            Self::Week => "week",
            Self::Month => "month",
            Self::Quarter => "quarter",
            Self::Year => "year",
            Self::Custom => "custom",
        }
    }
    /// The period of this horizon that holds `day`, its end exclusive; none
    /// for a custom one.
    pub fn period(self, day: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
        let month = |m: u32| NaiveDate::from_ymd_opt(day.year(), m, 1);
        let start = match self {
            Self::Week => day - Days::new(u64::from(day.weekday().num_days_from_monday())),
            Self::Month => month(day.month())?,
            Self::Quarter => month((day.month() - 1) / 3 * 3 + 1)?,
            Self::Year => month(1)?,
            Self::Custom => return None,
        };
        let end = match self {
            Self::Week => start + Days::new(7),
            Self::Month => start + Months::new(1),
            Self::Quarter => start + Months::new(3),
            _ => start + Months::new(12),
        };
        Some((start, end))
    }
}

/// How progress toward a goal is measured.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Measure {
    /// Done or not, like a milestone.
    #[default]
    Done,
    /// A number toward `target`, logged by day.
    Number,
    /// Linked tasks done out of all of them.
    Tasks,
}
impl Measure {
    fn as_str(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Number => "number",
            Self::Tasks => "tasks",
        }
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Active,
    Achieved,
    Dropped,
}
impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Achieved => "achieved",
            Self::Dropped => "dropped",
        }
    }
}
fn parse<T: DeserializeOwned>(text: String) -> Result<T> {
    Ok(serde_json::from_value(V::String(text))?)
}

#[derive(Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub id: String,
    /// The bigger goal this one supports.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub title: String,
    pub icon: String,
    /// Its color; without one it takes its icon's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hue: Option<u16>,
    pub horizon: Horizon,
    pub start_on: String,
    /// The day after the last.
    pub end_on: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub done_when: Option<String>,
    pub measure: Measure,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// Ambitious on purpose: 70% of it is a win.
    pub stretch: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub obstacle: Option<String>,
    /// What the user will do when the obstacle comes up.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plan: Option<String>,
    /// The area it belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag_id: Option<String>,
    pub status: Status,
    pub rank: String,
    /// Progress logged toward a number goal, by day.
    pub days: BTreeMap<String, f64>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct GoalPatch {
    pub id: Option<String>,
    pub parent_id: Field<Option<String>>,
    pub title: Field<String>,
    pub icon: Field<String>,
    pub hue: Field<Option<u16>>,
    pub horizon: Field<Horizon>,
    /// For a goal of a set horizon, any day in its period.
    pub start_on: Field<String>,
    /// Only for a custom goal.
    pub end_on: Field<String>,
    pub why: Field<Option<String>>,
    pub done_when: Field<Option<String>>,
    pub measure: Field<Measure>,
    pub target: Field<Option<f64>>,
    pub unit: Field<Option<String>>,
    pub stretch: Field<bool>,
    pub obstacle: Field<Option<String>>,
    pub plan: Field<Option<String>>,
    pub tag_id: Field<Option<String>>,
    pub status: Field<Status>,
    pub rank: Field<String>,
}

impl Resource for Goal {
    type Patch = GoalPatch;
    const TABLE: &'static str = "goals";
    const EVENT: &'static str = "goal";
    fn id(&self) -> &str {
        &self.id
    }
    fn read(r: &Row<'_>) -> Result<Self> {
        Ok(Self {
            id: r.get("id")?,
            parent_id: r.get("parent_id")?,
            title: r.get("title")?,
            icon: r.get("icon")?,
            hue: r.get("hue")?,
            horizon: parse(r.get("horizon")?)?,
            start_on: r.get("start_on")?,
            end_on: r.get("end_on")?,
            why: r.get("why")?,
            done_when: r.get("done_when")?,
            measure: parse(r.get("measure")?)?,
            target: r.get("target")?,
            unit: r.get("unit")?,
            stretch: r.get("stretch")?,
            obstacle: r.get("obstacle")?,
            plan: r.get("plan")?,
            tag_id: r.get("tag_id")?,
            status: parse(r.get("status")?)?,
            rank: r.get("rank")?,
            days: BTreeMap::new(),
            created_at: r.get("created_at")?,
            updated_at: r.get("updated_at")?,
            closed_at: r.get("closed_at")?,
        })
    }
    fn hydrate(&mut self, db: &Connection) -> Result<()> {
        self.days = db
            .prepare_cached("SELECT day,amount FROM goal_days WHERE goal_id=? ORDER BY day")?
            .query_map([&self.id], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?;
        Ok(())
    }
    fn save(&self, db: &Connection) -> Result<()> {
        ensure!(!self.title.trim().is_empty(), "title required");
        ensure!(
            super::ICONS.contains(&self.icon.as_str()),
            "unknown icon {}",
            self.icon
        );
        ensure!(self.hue.is_none_or(|h| h < 360), "invalid hue");
        ensure!(!self.end_on.is_empty(), "a custom goal needs an end day");
        let (start, end) = (time::day(&self.start_on)?, time::day(&self.end_on)?);
        ensure!(start < end, "a goal ends after it starts");
        if let Some((a, b)) = self.horizon.period(start) {
            ensure!(
                (a, b) == (start, end),
                "the dates must be one {}",
                self.horizon.as_str()
            );
        }
        ensure!(
            (self.measure == Measure::Number) == self.target.is_some(),
            "a number goal has a target, and only it"
        );
        ensure!(
            self.target.is_none_or(|t| t > 0.0 && t.is_finite()),
            "the target must be above 0"
        );
        rank::validate(&self.rank)?;
        if let Some(parent) = &self.parent_id {
            let cycle: bool = db.query_row(
                "WITH RECURSIVE up(id) AS (SELECT ? UNION SELECT parent_id FROM goals JOIN up ON goals.id=up.id)
                 SELECT EXISTS(SELECT 1 FROM up WHERE id=?)",
                params![parent, self.id],
                |r| r.get(0),
            )?;
            ensure!(!cycle, "a goal can't support itself");
        }
        db.execute(
            "INSERT INTO goals(id,parent_id,title,icon,hue,horizon,start_on,end_on,why,done_when,measure,
                target,unit,stretch,obstacle,plan,tag_id,status,rank,created_at,updated_at,closed_at)
             VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET
                parent_id=excluded.parent_id, title=excluded.title, icon=excluded.icon,
                hue=excluded.hue, horizon=excluded.horizon,
                start_on=excluded.start_on, end_on=excluded.end_on, why=excluded.why,
                done_when=excluded.done_when, measure=excluded.measure, target=excluded.target,
                unit=excluded.unit, stretch=excluded.stretch, obstacle=excluded.obstacle,
                plan=excluded.plan, tag_id=excluded.tag_id, status=excluded.status,
                rank=excluded.rank, updated_at=excluded.updated_at, closed_at=excluded.closed_at",
            params![
                self.id,
                self.parent_id,
                self.title.trim(),
                self.icon,
                self.hue,
                self.horizon.as_str(),
                self.start_on,
                self.end_on,
                self.why,
                self.done_when,
                self.measure.as_str(),
                self.target,
                self.unit,
                self.stretch,
                self.obstacle,
                self.plan,
                self.tag_id,
                self.status.as_str(),
                self.rank,
                self.created_at,
                self.updated_at,
                self.closed_at,
            ],
        )
        .map_err(|e| tags::unique(e, "another goal already has this rank"))?;
        Ok(())
    }
    fn apply(
        db: &Connection,
        _: &mut Vec<V>,
        clock: &Clock,
        prev: Option<Self>,
        p: GoalPatch,
    ) -> Result<Self> {
        let ms = now();
        let created = prev.is_none();
        let mut g = match prev {
            Some(g) => g,
            None => Self {
                id: new_id(db, "goals", p.id)?,
                icon: "target".into(),
                start_on: clock.today()?.to_string(),
                created_at: ms,
                ..Default::default()
            },
        };
        p.parent_id.apply(&mut g.parent_id);
        p.title.apply(&mut g.title);
        p.icon.apply(&mut g.icon);
        p.hue.apply(&mut g.hue);
        p.horizon.apply(&mut g.horizon);
        p.start_on.apply(&mut g.start_on);
        p.end_on.apply(&mut g.end_on);
        // A set horizon snaps to the period around the start.
        if let Some((start, end)) = g.horizon.period(time::day(&g.start_on)?) {
            g.start_on = start.to_string();
            g.end_on = end.to_string();
        }
        p.why.text(&mut g.why);
        p.done_when.text(&mut g.done_when);
        p.measure.apply(&mut g.measure);
        p.target.apply(&mut g.target);
        if g.measure != Measure::Number {
            g.target = None;
        }
        p.unit.text(&mut g.unit);
        p.stretch.apply(&mut g.stretch);
        p.obstacle.text(&mut g.obstacle);
        p.plan.text(&mut g.plan);
        p.tag_id.apply(&mut g.tag_id);
        let was = g.status;
        p.status.apply(&mut g.status);
        if g.status == Status::Active {
            g.closed_at = None;
        } else if was != g.status || g.closed_at.is_none() {
            g.closed_at = Some(ms);
        }
        match p.rank {
            Field::Set(r) => g.rank = r,
            Field::Keep if created => g.rank = last_rank(db, "goals", "1", [])?,
            Field::Keep => {}
        }
        g.updated_at = ms;
        Ok(g)
    }
    /// What linked to it is unlinked, and its sub-goals stand on their own.
    fn deleting(&self, db: &Connection, events: &mut Vec<V>) -> Result<()> {
        for mut t in select::<Task>(db, "WHERE goal_id=?", [&self.id])? {
            t.goal_id = None;
            t.updated_at = now();
            t.save(db)?;
            t.emit(events, "updated");
        }
        for mut g in select::<Self>(db, "WHERE parent_id=?", [&self.id])? {
            g.parent_id = None;
            g.updated_at = now();
            g.save(db)?;
            g.emit(events, "updated");
        }
        if db
            .prepare("SELECT 1 FROM habits WHERE goal_id=?")?
            .exists([&self.id])?
        {
            db.execute("UPDATE habits SET goal_id=NULL WHERE goal_id=?", [&self.id])?;
            events.push(json!({"type":"habits"}));
        }
        sessions::owner_deleted(db, events, Owner::Goal, &self.id)
    }
}

/// Goals in order.
pub fn list(db: &Connection) -> Result<Vec<Goal>> {
    select(db, "ORDER BY rank", [])
}

/// Sets the progress logged for `day` toward a number goal.
pub(super) fn log(s: &Store, id: &str, day: &str, amount: f64) -> Result<Goal> {
    time::day(day)?;
    ensure!(amount.is_finite() && amount >= 0.0, "invalid amount");
    s.transaction(|db, events| {
        let goal = find::<Goal>(db, id)?;
        ensure!(goal.measure == Measure::Number, "only a number goal logs progress");
        if amount == 0.0 {
            db.execute(
                "DELETE FROM goal_days WHERE goal_id=? AND day=?",
                params![id, day],
            )?;
        } else {
            db.execute(
                "INSERT INTO goal_days VALUES(?,?,?) ON CONFLICT DO UPDATE SET amount=excluded.amount",
                params![id, day, amount],
            )?;
        }
        db.execute(
            "UPDATE goals SET updated_at=? WHERE id=?",
            params![now(), id],
        )?;
        let goal = find::<Goal>(db, id)?;
        goal.emit(events, "updated");
        Ok(goal)
    })
}

/// Moves a goal on to the next period of its horizon, or the current one
/// when that is already over, progress kept.
pub(super) fn next_period(s: &Store, clock: &Clock, id: &str) -> Result<Goal> {
    s.transaction(|db, events| {
        let goal = find::<Goal>(db, id)?;
        ensure!(
            goal.horizon != Horizon::Custom,
            "a custom goal moves by its dates"
        );
        // The period after it, or the current one when that is already over.
        let today = clock.today()?.to_string();
        let patch = GoalPatch {
            start_on: Field::Set(goal.end_on.max(today)),
            status: Field::Set(Status::Active),
            ..Default::default()
        };
        write::<Goal>(db, events, clock, Some(id), patch)
    })
}

/// Where a goal stands: how much is done out of how much.
pub struct Progress {
    pub done: f64,
    pub total: f64,
}
impl Progress {
    pub fn share(&self) -> f64 {
        if self.total > 0.0 {
            (self.done / self.total).min(1.0)
        } else {
            0.0
        }
    }
}
pub fn progress(db: &Connection, g: &Goal) -> Result<Progress> {
    Ok(match g.measure {
        Measure::Done => Progress {
            done: f64::from(u8::from(g.status == Status::Achieved)),
            total: 1.0,
        },
        Measure::Number => Progress {
            done: g.days.values().sum(),
            total: g.target.unwrap_or(1.0),
        },
        Measure::Tasks => {
            let (done, total): (i64, i64) = db.query_row(
                "SELECT count(*) FILTER (WHERE t.status='done'), count(*) FROM tasks t
                 LEFT JOIN tasks p ON p.id=t.parent_id
                 WHERE coalesce(t.goal_id,p.goal_id)=? AND t.status<>'cancelled'",
                [&g.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            Progress {
                done: done as f64,
                total: total as f64,
            }
        }
    })
}

/// Milliseconds of sessions spent on a goal, directly or on its tasks and
/// habits, in `[from, to)`. A running session counts until now when
/// `running`, else not at all.
pub fn spent(db: &Connection, id: &str, from: i64, to: i64, running: bool) -> Result<i64> {
    let ms: Option<i64> = db.query_row(
        "SELECT sum(min(coalesce(s.end_at,?3),?3)-max(s.start_at,?2)) FROM sessions s
         LEFT JOIN tasks t ON t.id=s.task_id LEFT JOIN tasks p ON p.id=t.parent_id
         LEFT JOIN habits h ON h.id=s.habit_id
         WHERE coalesce(s.goal_id,t.goal_id,p.goal_id,h.goal_id)=?1
           AND s.start_at<?3 AND coalesce(s.end_at,?3)>?2 AND (?4 OR s.end_at IS NOT NULL)",
        params![id, from, to.min(now()), running],
        |r| r.get(0),
    )?;
    Ok(ms.unwrap_or(0).max(0))
}
