//! Work sessions: time actually spent, on a task, habit, goal or project, or
//! on something unplanned. Separate from completion: a session finishes nothing,
//! though closing a task stops its session. One runs at a time.

use super::entries::{self, Filter};
use super::*;

#[derive(Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Session {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub habit_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// The block it was planned in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entry_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub start_at: i64,
    /// None while it runs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct SessionPatch {
    pub id: Option<String>,
    pub task_id: Field<Option<String>>,
    pub habit_id: Field<Option<String>>,
    pub goal_id: Field<Option<String>>,
    pub project_id: Field<Option<String>>,
    pub entry_id: Field<Option<String>>,
    pub title: Field<Option<String>>,
    pub note: Field<Option<String>>,
    pub start_at: Field<i64>,
    pub end_at: Field<Option<i64>>,
}

impl Session {
    fn owner(&self, kind: Owner) -> &Option<String> {
        match kind {
            Owner::Task => &self.task_id,
            Owner::Habit => &self.habit_id,
            Owner::Goal => &self.goal_id,
            Owner::Project => &self.project_id,
        }
    }
    fn clear_owner(&mut self) {
        (self.task_id, self.habit_id, self.goal_id, self.project_id) = (None, None, None, None);
    }
}

impl Resource for Session {
    type Patch = SessionPatch;
    const TABLE: &'static str = "sessions";
    const EVENT: &'static str = "session";
    fn id(&self) -> &str {
        &self.id
    }
    fn read(r: &Row<'_>) -> Result<Self> {
        Ok(Self {
            id: r.get("id")?,
            task_id: r.get("task_id")?,
            habit_id: r.get("habit_id")?,
            goal_id: r.get("goal_id")?,
            project_id: r.get("project_id")?,
            entry_id: r.get("entry_id")?,
            title: r.get("title")?,
            note: r.get("note")?,
            start_at: r.get("start_at")?,
            end_at: r.get("end_at")?,
            created_at: r.get("created_at")?,
            updated_at: r.get("updated_at")?,
        })
    }
    fn save(&self, db: &Connection) -> Result<()> {
        ensure!(
            Owner::ALL
                .iter()
                .filter(|&&k| self.owner(k).is_some())
                .count()
                <= 1,
            "a session is for one task, habit, goal or project"
        );
        ensure!(
            self.start_at <= now(),
            "a session can't start in the future"
        );
        ensure!(
            self.end_at.is_none_or(|end| end > self.start_at),
            "a session ends after it starts"
        );
        db.execute(
            "INSERT INTO sessions(id,task_id,habit_id,goal_id,project_id,entry_id,title,note,start_at,
                end_at,created_at,updated_at)
             VALUES(?,?,?,?,?,?,?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET
                task_id=excluded.task_id, habit_id=excluded.habit_id, goal_id=excluded.goal_id,
                project_id=excluded.project_id, entry_id=excluded.entry_id, title=excluded.title, note=excluded.note,
                start_at=excluded.start_at, end_at=excluded.end_at, updated_at=excluded.updated_at",
            params![
                self.id,
                self.task_id,
                self.habit_id,
                self.goal_id,
                self.project_id,
                self.entry_id,
                self.title,
                self.note,
                self.start_at,
                self.end_at,
                self.created_at,
                self.updated_at,
            ],
        )
        .map_err(|e| tags::unique(e, "another session is running"))?;
        Ok(())
    }
    fn apply(
        db: &Connection,
        events: &mut Vec<V>,
        _: &Clock,
        prev: Option<Self>,
        p: SessionPatch,
    ) -> Result<Self> {
        let ms = now();
        let was_running = prev.as_ref().is_some_and(|s| s.end_at.is_none());
        let mut s = match prev {
            Some(s) => s,
            None => Self {
                id: new_id(db, "sessions", p.id)?,
                start_at: ms,
                created_at: ms,
                ..Default::default()
            },
        };
        // Naming what it was for (a title: something unplanned) replaces
        // what it was for before.
        if [&p.task_id, &p.habit_id, &p.goal_id, &p.project_id, &p.title]
            .iter()
            .any(|f| matches!(f, Field::Set(Some(_))))
        {
            s.clear_owner();
        }
        p.task_id.apply(&mut s.task_id);
        p.habit_id.apply(&mut s.habit_id);
        p.goal_id.apply(&mut s.goal_id);
        p.project_id.apply(&mut s.project_id);
        p.entry_id.apply(&mut s.entry_id);
        p.title.text(&mut s.title);
        p.note.text(&mut s.note);
        p.start_at.apply(&mut s.start_at);
        p.end_at.apply(&mut s.end_at);
        // Starting one stops whichever runs.
        if s.end_at.is_none() && !was_running {
            stop_running(db, events, ms)?;
        }
        s.updated_at = ms;
        Ok(s)
    }
}

/// Ends the running session at `at`; a moment too short becomes one second.
fn end(db: &Connection, events: &mut Vec<V>, mut s: Session, at: i64) -> Result<Session> {
    s.end_at = Some(at.max(s.start_at + 1000));
    s.updated_at = now();
    s.save(db)?;
    s.emit(events, "updated");
    Ok(s)
}

fn running(db: &Connection) -> Result<Option<Session>> {
    Ok(select::<Session>(db, "WHERE end_at IS NULL", [])?.pop())
}

fn stop_running(db: &Connection, events: &mut Vec<V>, at: i64) -> Result<Option<Session>> {
    running(db)?.map(|s| end(db, events, s, at)).transpose()
}

/// Stops the running session if it is for `id`.
pub(super) fn stop_for(
    db: &Connection,
    events: &mut Vec<V>,
    kind: Owner,
    id: &str,
    at: i64,
) -> Result<()> {
    if let Some(s) = running(db)?
        && s.owner(kind).as_deref() == Some(id)
    {
        end(db, events, s, at)?;
    }
    Ok(())
}

/// Unlinks the sessions of a record being deleted; their time stays.
pub(super) fn owner_deleted(
    db: &Connection,
    events: &mut Vec<V>,
    kind: Owner,
    id: &str,
) -> Result<()> {
    for mut s in select::<Session>(db, &format!("WHERE {}=?", kind.column()), [id])? {
        s.clear_owner();
        s.updated_at = now();
        s.save(db)?;
        s.emit(events, "updated");
    }
    Ok(())
}

/// Starts a session now, stopping the running one. A session for a task,
/// habit or project with a block running now is linked to that block.
pub(super) fn start(s: &Store, clock: &Clock, mut p: SessionPatch) -> Result<Session> {
    ensure!(!p.start_at.is_set(), "a session starts now");
    p.end_at = Field::Keep;
    s.transaction(|db, events| {
        if !p.entry_id.is_set() {
            let ms = now();
            let filter = Filter {
                start: Some(ms),
                end: Some(ms + 1),
                task_id: p.task_id.chosen(),
                habit_id: p.habit_id.chosen(),
                project_id: p.project_id.chosen(),
                ..Default::default()
            };
            if filter.owned() {
                let (_, occurrences) = entries::range(db, &filter)?;
                if let Some(o) = occurrences.iter().find(|o| o.start_on.is_none()) {
                    p.entry_id = Field::Set(Some(o.entry_id.clone()));
                }
            }
        }
        write::<Session>(db, events, clock, None, p)
    })
}

/// Stops the running session, if any.
pub(super) fn stop(s: &Store) -> Result<Option<Session>> {
    s.transaction(|db, events| stop_running(db, events, now()))
}

/// Time in finished sessions, in milliseconds: on each task, on each project
/// directly or through its tasks, and toward each goal within its period. A
/// running session is left out; it shows its own timer.
pub fn totals(db: &Connection, clock: &Clock) -> Result<V> {
    let projects: serde_json::Map<String, V> = db
        .prepare(&format!(
            "SELECT coalesce(s.project_id,{}),sum(s.end_at-s.start_at) FROM sessions s
             LEFT JOIN tasks t ON t.id=s.task_id WHERE s.end_at IS NOT NULL GROUP BY 1",
            super::projects::TASK_PROJECT
        ))?
        .query_map([], |r| {
            Ok((r.get::<_, Option<String>>(0)?, json!(r.get::<_, i64>(1)?)))
        })?
        .filter_map(|row| row.map(|(id, ms)| id.map(|id| (id, ms))).transpose())
        .collect::<rusqlite::Result<_>>()?;
    let tasks: serde_json::Map<String, V> = db
        .prepare(
            "SELECT task_id,sum(end_at-start_at) FROM sessions
             WHERE task_id IS NOT NULL AND end_at IS NOT NULL GROUP BY task_id",
        )?
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, json!(r.get::<_, i64>(1)?)))
        })?
        .collect::<rusqlite::Result<_>>()?;
    let mut goals = serde_json::Map::new();
    for g in super::goals::list(db)? {
        let (from, to) = (time::day(&g.start_on)?, time::day(&g.end_on)?);
        let ms = super::goals::spent(db, &g.id, clock.midnight(from)?, clock.midnight(to)?, false)?;
        if ms > 0 {
            goals.insert(g.id, json!(ms));
        }
    }
    Ok(json!({"tasks":tasks,"goals":goals,"projects":projects}))
}

/// Sessions overlapping `[from, to)`, and the running one, by start.
pub fn list(db: &Connection, from: i64, to: i64) -> Result<Vec<Session>> {
    select(
        db,
        "WHERE (start_at<?2 AND coalesce(end_at,?3)>?1) OR end_at IS NULL ORDER BY start_at",
        params![from, to, now()],
    )
}
