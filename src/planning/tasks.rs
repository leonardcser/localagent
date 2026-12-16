//! Tasks: work to complete. `due` is when the user plans to do it; a
//! deadline is when it must be done, possibly the start of an event.

use super::recurrence::{self, Start};
use super::*;
use chrono::{Days, NaiveDate};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Todo,
    Doing,
    Done,
    Cancelled,
}
impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Self::Todo => "todo",
            Self::Doing => "doing",
            Self::Done => "done",
            Self::Cancelled => "cancelled",
        }
    }
    pub fn closed(self) -> bool {
        matches!(self, Self::Done | Self::Cancelled)
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Priority {
    #[default]
    None,
    Low,
    Medium,
    High,
}
impl Priority {
    const ALL: [Self; 4] = [Self::None, Self::Low, Self::Medium, Self::High];
}

/// What a repeating task's next date counts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RepeatFrom {
    Due,
    Done,
}

/// The event a deadline points at, as the task shows it.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeadlineEvent {
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_at: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub rank: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub status: Status,
    pub priority: Priority,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub due_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadline_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deadline_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub event: Option<DeadlineEvent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimate_minutes: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rrule: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repeat_from: Option<RepeatFrom>,
    /// Minutes before the planned moment.
    pub reminders: Vec<u32>,
    pub tag_ids: Vec<String>,
    /// Days it was planned for and pushed back from, oldest first.
    pub postponed: Vec<String>,
    /// The goal it works toward; a subtask without one works toward its parent's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal_id: Option<String>,
    /// The project it belongs to; a subtask without one belongs to its parent's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// Days it is one of the day's few focus tasks, oldest first.
    pub focus: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<i64>,
}

#[derive(Default, Clone, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct TaskPatch {
    pub id: Option<String>,
    pub parent_id: Field<Option<String>>,
    pub rank: Field<String>,
    pub title: Field<String>,
    pub notes: Field<Option<String>>,
    pub url: Field<Option<String>>,
    pub status: Field<Status>,
    pub priority: Field<Priority>,
    pub progress: Field<Option<u8>>,
    pub due_on: Field<Option<String>>,
    pub due_at: Field<Option<i64>>,
    pub deadline_on: Field<Option<String>>,
    pub deadline_at: Field<Option<i64>>,
    pub event_id: Field<Option<String>>,
    pub estimate_minutes: Field<Option<u32>>,
    pub rrule: Field<Option<String>>,
    pub repeat_from: Field<Option<RepeatFrom>>,
    pub reminders: Field<Vec<u32>>,
    pub tag_ids: Field<Vec<String>>,
    pub goal_id: Field<Option<String>>,
    pub project_id: Field<Option<String>>,
    pub focus: Field<Vec<String>>,
}
impl TaskPatch {
    pub fn status(status: Status) -> Self {
        Self {
            status: Field::Set(status),
            ..Default::default()
        }
    }
}

/// Focus tasks a day can have: few enough that each one matters.
pub const MAX_FOCUS: i64 = 3;

/// Days ahead a deadline joins today's tasks, as in the web Today view.
const DEADLINE_SOON: u64 = 2;

impl Task {
    /// The day it is planned for.
    pub fn planned(&self, clock: &Clock) -> Option<NaiveDate> {
        match (&self.due_on, self.due_at) {
            (Some(d), _) => d.parse().ok(),
            (None, Some(ms)) => clock.day_of(ms).ok(),
            _ => None,
        }
    }
    /// The day it must be done by.
    pub fn deadline(&self, clock: &Clock) -> Option<NaiveDate> {
        let event = self.event.as_ref();
        match (&self.deadline_on, self.deadline_at) {
            (Some(d), _) => d.parse().ok(),
            (None, Some(ms)) => clock.day_of(ms).ok(),
            _ => match event.and_then(|e| e.start_on.as_ref()) {
                Some(d) => d.parse().ok(),
                None => event.and_then(|e| clock.day_of(e.start_at?).ok()),
            },
        }
    }
    /// Today's business: planned for `today` or before, or a deadline coming up.
    pub fn in_today(&self, today: NaiveDate, clock: &Clock) -> bool {
        self.planned(clock).is_some_and(|d| d <= today)
            || self
                .deadline(clock)
                .is_some_and(|d| d <= today + Days::new(DEADLINE_SOON))
    }
    /// When each reminder fires. A day-only task counts from 06:00 that day
    /// and ignores reminders shorter than a day.
    pub fn reminder_times(&self, clock: &Clock) -> Vec<i64> {
        let due = match (&self.due_on, self.due_at) {
            (Some(d), _) => match d.parse::<NaiveDate>() {
                Ok(d) => d.and_hms_opt(6, 0, 0).and_then(|t| clock.local(t).ok()),
                Err(_) => None,
            },
            (None, at) => at,
        };
        let Some(due) = due else { return vec![] };
        self.reminders
            .iter()
            .filter(|&&m| self.due_at.is_some() || m == 0 || m >= 1440)
            .map(|&m| due - i64::from(m) * 60_000)
            .collect()
    }
    fn start(&self) -> Result<Start> {
        Ok(match (&self.due_on, self.due_at) {
            (Some(d), _) => Start::Day(time::day(d)?),
            (None, Some(ms)) => Start::At(ms),
            _ => bail!("a repeating task needs a due date"),
        })
    }
    /// The open copy that follows this one in its series, if any.
    fn successor(&self, db: &Connection, clock: &Clock, closed_at: i64) -> Result<Option<Self>> {
        let Some(rule) = &self.rrule else {
            return Ok(None);
        };
        let start = self.start()?;
        let from = match (self.repeat_from, start) {
            (Some(RepeatFrom::Done), Start::Day(_)) => Start::Day(clock.counted_day(closed_at)?),
            (Some(RepeatFrom::Done), Start::At(ms)) => {
                let wall = clock.at(ms)?.time();
                Start::At(clock.local(clock.counted_day(closed_at)?.and_time(wall))?)
            }
            _ => start,
        };
        let Some(next) = recurrence::next(rule, from, clock)? else {
            return Ok(None);
        };
        // The deadline keeps its distance to the planned date.
        let (due_on, due_at, shift) = match (start, next) {
            (Start::Day(a), Start::Day(b)) => {
                (Some(b.to_string()), None, (b - a).num_days() * 86_400_000)
            }
            (Start::At(a), Start::At(b)) => (None, Some(b), b - a),
            _ => bail!("mixed recurrence"),
        };
        let shift_day = |d: &String| -> Result<String> {
            Ok((time::day(d)? + chrono::Duration::days(shift / 86_400_000)).to_string())
        };
        let ms = now();
        let after: Option<String> = db.query_row(
            "SELECT min(rank) FROM tasks WHERE parent_id IS ? AND rank>?",
            params![self.parent_id, self.rank],
            |r| r.get(0),
        )?;
        Ok(Some(Self {
            id: new_id(db, "tasks", None)?,
            rank: rank::between(Some(&self.rank), after.as_deref())?,
            status: Status::Todo,
            progress: None,
            due_on,
            due_at,
            deadline_on: self.deadline_on.as_ref().map(shift_day).transpose()?,
            deadline_at: self.deadline_at.map(|d| d + shift),
            event_id: None,
            event: None,
            postponed: vec![],
            focus: vec![],
            created_at: ms,
            updated_at: ms,
            closed_at: None,
            ..self.clone()
        }))
    }
}

impl Resource for Task {
    type Patch = TaskPatch;
    const TABLE: &'static str = "tasks";
    const EVENT: &'static str = "task";
    fn id(&self) -> &str {
        &self.id
    }
    fn read(row: &Row<'_>) -> Result<Self> {
        Ok(Self {
            id: row.get("id")?,
            parent_id: row.get("parent_id")?,
            rank: row.get("rank")?,
            title: row.get("title")?,
            notes: row.get("notes")?,
            url: row.get("url")?,
            status: serde_json::from_value(V::String(row.get("status")?))?,
            priority: *Priority::ALL
                .get(row.get::<_, i64>("priority")? as usize)
                .context("invalid priority")?,
            progress: row.get("progress")?,
            due_on: row.get("due_on")?,
            due_at: row.get("due_at")?,
            deadline_on: row.get("deadline_on")?,
            deadline_at: row.get("deadline_at")?,
            event_id: row.get("event_id")?,
            event: None,
            estimate_minutes: row.get("estimate_minutes")?,
            rrule: row.get("rrule")?,
            repeat_from: row
                .get::<_, Option<String>>("repeat_from")?
                .map(|s| serde_json::from_value(V::String(s)))
                .transpose()?,
            reminders: json_list(row, "reminders")?,
            tag_ids: vec![],
            postponed: vec![],
            goal_id: row.get("goal_id")?,
            project_id: row.get("project_id")?,
            focus: vec![],
            created_at: row.get("created_at")?,
            updated_at: row.get("updated_at")?,
            closed_at: row.get("closed_at")?,
        })
    }
    fn hydrate(&mut self, db: &Connection) -> Result<()> {
        self.tag_ids = tags_of(db, "task", &self.id)?;
        self.postponed = db
            .prepare_cached("SELECT day FROM task_postponements WHERE task_id=? ORDER BY day")?
            .query_map([&self.id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        self.focus = db
            .prepare_cached("SELECT day FROM task_focus WHERE task_id=? ORDER BY day")?
            .query_map([&self.id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        self.event = match &self.event_id {
            Some(id) => Some(db.query_row(
                "SELECT coalesce(title,(SELECT title FROM tasks WHERE id=e.task_id),
                                 (SELECT title FROM habits WHERE id=e.habit_id),
                                 (SELECT title FROM projects WHERE id=e.project_id)),start_on,start_at
                 FROM entries e WHERE id=?",
                [id],
                |r| {
                    Ok(DeadlineEvent {
                        title: r.get(0)?,
                        start_on: r.get(1)?,
                        start_at: r.get(2)?,
                    })
                },
            )?),
            None => None,
        };
        Ok(())
    }
    fn save(&self, db: &Connection) -> Result<()> {
        ensure!(!self.title.trim().is_empty(), "title required");
        rank::validate(&self.rank)?;
        for day in [&self.due_on, &self.deadline_on].into_iter().flatten() {
            time::day(day)?;
        }
        ensure!(
            self.due_on.is_none() || self.due_at.is_none(),
            "a task is due on a day or at a time, not both"
        );
        ensure!(
            [
                self.deadline_on.is_some(),
                self.deadline_at.is_some(),
                self.event_id.is_some()
            ]
            .iter()
            .filter(|x| **x)
            .count()
                <= 1,
            "a deadline is a day, a time or an event"
        );
        if let Some(url) = &self.url {
            ensure!(
                matches!(reqwest::Url::parse(url)?.scheme(), "http" | "https"),
                "invalid URL"
            );
        }
        ensure!(
            self.reminders.iter().all(|m| *m <= 40_320),
            "reminders are at most four weeks ahead"
        );
        ensure!(self.progress.is_none_or(|n| n <= 100), "invalid progress");
        let mut reminders = self.reminders.clone();
        reminders.sort_unstable();
        reminders.dedup();
        db.execute(
            "INSERT INTO tasks(id,parent_id,rank,title,notes,url,status,priority,progress,due_on,
                due_at,deadline_on,deadline_at,event_id,estimate_minutes,rrule,repeat_from,reminders,
                created_at,updated_at,closed_at,goal_id,project_id)
             VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)
             ON CONFLICT(id) DO UPDATE SET
                parent_id=excluded.parent_id, rank=excluded.rank, title=excluded.title,
                notes=excluded.notes, url=excluded.url, status=excluded.status,
                priority=excluded.priority, progress=excluded.progress, due_on=excluded.due_on,
                due_at=excluded.due_at, deadline_on=excluded.deadline_on,
                deadline_at=excluded.deadline_at, event_id=excluded.event_id,
                estimate_minutes=excluded.estimate_minutes, rrule=excluded.rrule,
                repeat_from=excluded.repeat_from, reminders=excluded.reminders,
                updated_at=excluded.updated_at, closed_at=excluded.closed_at,
                goal_id=excluded.goal_id, project_id=excluded.project_id",
            params![
                self.id,
                self.parent_id,
                self.rank,
                self.title.trim(),
                self.notes,
                self.url,
                self.status.as_str(),
                self.priority as u8,
                self.progress,
                self.due_on,
                self.due_at,
                self.deadline_on,
                self.deadline_at,
                self.event_id,
                self.estimate_minutes,
                self.rrule,
                self.repeat_from.map(|r| match r {
                    RepeatFrom::Due => "due",
                    RepeatFrom::Done => "done",
                }),
                serde_json::to_string(&reminders)?,
                self.created_at,
                self.updated_at,
                self.closed_at,
                self.goal_id,
                self.project_id,
            ],
        )
        .map_err(|e| tags::unique(e, "another task already has this rank"))?;
        set_tags(db, "task", &self.id, &self.tag_ids)?;
        let mut add = db.prepare_cached("INSERT OR IGNORE INTO task_postponements VALUES(?,?)")?;
        for day in &self.postponed {
            add.execute([&self.id, day])?;
        }
        db.execute("DELETE FROM task_focus WHERE task_id=?", [&self.id])?;
        let mut add = db.prepare_cached("INSERT OR IGNORE INTO task_focus VALUES(?,?)")?;
        for day in &self.focus {
            time::day(day)?;
            add.execute([&self.id, day])?;
            let count: i64 = db.query_row(
                "SELECT count(*) FROM task_focus f JOIN tasks t ON t.id=f.task_id
                 WHERE f.day=? AND t.status<>'cancelled'",
                [day],
                |r| r.get(0),
            )?;
            ensure!(
                count <= MAX_FOCUS,
                "{day} already has {MAX_FOCUS} focus tasks"
            );
        }
        Ok(())
    }
    fn apply(
        db: &Connection,
        events: &mut Vec<V>,
        clock: &Clock,
        prev: Option<Self>,
        p: TaskPatch,
    ) -> Result<Self> {
        let ms = now();
        let created = prev.is_none();
        let mut t = match prev {
            Some(t) => t,
            None => Self {
                id: new_id(db, "tasks", p.id)?,
                created_at: ms,
                ..Default::default()
            },
        };
        let planned = t.planned(clock);
        let moved = p.parent_id.is_set();
        let progress_set = matches!(p.progress, Field::Set(Some(_)));
        p.parent_id.apply(&mut t.parent_id);
        p.title.apply(&mut t.title);
        p.notes.text(&mut t.notes);
        p.url.text(&mut t.url);
        p.priority.apply(&mut t.priority);
        p.progress.apply(&mut t.progress);
        // Setting one form of a date clears the other.
        if matches!(p.due_on, Field::Set(Some(_))) {
            t.due_at = None;
        }
        if matches!(p.due_at, Field::Set(Some(_))) {
            t.due_on = None;
        }
        p.due_on.apply(&mut t.due_on);
        p.due_at.apply(&mut t.due_at);
        if matches!(p.deadline_on, Field::Set(Some(_))) {
            (t.deadline_at, t.event_id) = (None, None);
        }
        if matches!(p.deadline_at, Field::Set(Some(_))) {
            (t.deadline_on, t.event_id) = (None, None);
        }
        if matches!(p.event_id, Field::Set(Some(_))) {
            (t.deadline_on, t.deadline_at) = (None, None);
        }
        p.deadline_on.apply(&mut t.deadline_on);
        p.deadline_at.apply(&mut t.deadline_at);
        p.event_id.apply(&mut t.event_id);
        p.estimate_minutes.apply(&mut t.estimate_minutes);
        p.rrule.text(&mut t.rrule);
        p.repeat_from.apply(&mut t.repeat_from);
        t.repeat_from = t
            .rrule
            .as_ref()
            .map(|_| t.repeat_from.unwrap_or(RepeatFrom::Due));
        p.reminders.apply(&mut t.reminders);
        p.tag_ids.apply(&mut t.tag_ids);
        p.goal_id.apply(&mut t.goal_id);
        p.project_id.apply(&mut t.project_id);
        if let Field::Set(mut days) = p.focus {
            days.sort();
            days.dedup();
            t.focus = days;
        }
        if let Some(id) = &t.event_id {
            ensure!(
                db.prepare("SELECT 1 FROM entries WHERE id=?")?
                    .exists([id])?,
                "no event {id}"
            );
        }
        if progress_set && !p.status.is_set() {
            t.status = Status::Doing;
        }
        let was = t.status;
        p.status.apply(&mut t.status);
        ensure!(
            !progress_set || t.status == Status::Doing,
            "progress requires doing status"
        );
        if t.status != Status::Doing {
            t.progress = None;
        }
        if let Some(parent) = &t.parent_id {
            let cycle: bool = db.query_row(
                "WITH RECURSIVE up(id) AS (SELECT ? UNION SELECT parent_id FROM tasks JOIN up ON tasks.id=up.id)
                 SELECT EXISTS(SELECT 1 FROM up WHERE id=?)",
                params![parent, t.id],
                |r| r.get(0),
            )?;
            ensure!(!cycle, "circular task hierarchy");
            ensure!(
                db.prepare("SELECT 1 FROM tasks WHERE id=?")?
                    .exists([parent])?,
                "invalid parent"
            );
        }
        match p.rank {
            Field::Set(r) => t.rank = r,
            Field::Keep if created || moved => {
                t.rank = last_rank(db, "tasks", "parent_id IS ?", [&t.parent_id])?
            }
            Field::Keep => {}
        }
        // Pushing back a day that has come is a postpone; replanning ahead is not.
        if let Some(day) = planned
            && !t.status.closed()
            && day <= clock.today()?
            && t.planned(clock).is_none_or(|d| d > day)
        {
            t.postponed.push(day.to_string());
        }
        if let Some(rule) = &t.rrule {
            recurrence::validate(rule, t.start()?, clock)?;
        }
        t.updated_at = ms;
        if !t.status.closed() {
            t.closed_at = None;
        } else if !was.closed() || t.closed_at.is_none() {
            t.closed_at = Some(ms);
            sessions::stop_for(db, events, Owner::Task, &t.id, ms)?;
            if let Some(mut next) = t.successor(db, clock, ms)? {
                next.save(db)?;
                next.hydrate(db)?;
                next.emit(events, "created");
            }
        }
        Ok(t)
    }
    fn deleting(&self, db: &Connection, events: &mut Vec<V>) -> Result<()> {
        sessions::owner_deleted(db, events, Owner::Task, &self.id)?;
        entries::owner_deleted(db, events, Owner::Task, &self.id)?;
        // Subtasks outlive their parent at the top level, after the others.
        for mut child in select::<Self>(db, "WHERE parent_id=? ORDER BY rank", [&self.id])? {
            child.parent_id = None;
            child.rank = last_rank(db, "tasks", "parent_id IS NULL", params![])?;
            child.updated_at = now();
            child.save(db)?;
            child.emit(events, "updated");
        }
        Ok(())
    }
}

pub fn list(db: &Connection) -> Result<Vec<Task>> {
    select(db, "ORDER BY parent_id IS NOT NULL,rank", [])
}

/// Tasks not done or cancelled yet.
pub fn open_tasks(db: &Connection) -> Result<Vec<Task>> {
    select(
        db,
        "WHERE closed_at IS NULL ORDER BY parent_id IS NOT NULL,rank",
        [],
    )
}

/// How many of a day's focus tasks win it, with fewer set all of them.
pub fn focus_target(db: &Connection) -> Result<u8> {
    Ok(crate::store::get(db, "settings", "focusTarget")?
        .and_then(|v| v.as_u64())
        .map_or(2, |n| n as u8))
}

pub(super) fn set_focus_target(s: &Store, target: u8) -> Result<V> {
    ensure!(
        (1..=MAX_FOCUS as u8).contains(&target),
        "the focus target is 1 to {MAX_FOCUS}"
    );
    s.transaction(|db, events| {
        crate::store::put(db, "settings", "focusTarget", &json!(target))?;
        events.push(json!({"type":"focusTarget","focusTarget":target}));
        Ok(json!({"focusTarget":target}))
    })
}
