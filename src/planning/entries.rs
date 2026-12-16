//! Calendar entries: events with their own title, and time blocks reserved
//! for a task, habit or project. An entry is all-day (days) or timed (moments) and may
//! repeat; single occurrences can be moved, changed or cancelled.

use super::calendars::Calendar;
use super::recurrence::{self, Start};
use super::*;
use std::collections::HashMap;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Confirmed,
    Tentative,
    Cancelled,
}
impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Confirmed => "confirmed",
            Self::Tentative => "tentative",
            Self::Cancelled => "cancelled",
        }
    }
}

/// One occurrence of a series moved, changed or cancelled.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Override {
    pub recurrence_id: String,
    #[serde(skip_serializing_if = "is_false")]
    pub cancelled: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}
impl Override {
    fn moved(&self) -> bool {
        self.start_on.is_some() || self.start_at.is_some()
    }
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub calendar_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub task_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub habit_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tz: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rrule: Option<String>,
    pub status: Status,
    pub busy: bool,
    /// Minutes before each occurrence starts.
    pub reminders: Vec<u32>,
    pub tag_ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uid: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub overrides: Vec<Override>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct EntryPatch {
    pub id: Option<String>,
    pub calendar_id: Field<Option<String>>,
    pub task_id: Field<Option<String>>,
    pub habit_id: Field<Option<String>>,
    pub project_id: Field<Option<String>>,
    pub title: Field<Option<String>>,
    pub notes: Field<Option<String>>,
    pub location: Field<Option<String>>,
    pub start_on: Field<Option<String>>,
    pub end_on: Field<Option<String>>,
    pub start_at: Field<Option<i64>>,
    pub end_at: Field<Option<i64>>,
    pub tz: Field<Option<String>>,
    pub rrule: Field<Option<String>>,
    pub status: Field<Status>,
    pub busy: Field<Option<bool>>,
    pub reminders: Field<Vec<u32>>,
    pub tag_ids: Field<Vec<String>>,
}

/// An occurrence as the calendar draws it: start and end in ms (local
/// midnights for all-day ones), with the fields an override may change.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Occurrence {
    pub entry_id: String,
    /// Set for occurrences of a series; names the occurrence to override.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recurrence_id: Option<String>,
    pub start: i64,
    pub end: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_on: Option<String>,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub location: Option<String>,
}

impl Entry {
    pub fn clock(&self) -> Result<Clock> {
        Clock::new(self.tz.as_deref())
    }
    fn start(&self) -> Result<Start> {
        Ok(match (&self.start_on, self.start_at) {
            (Some(d), _) => Start::Day(time::day(d)?),
            (None, Some(ms)) => Start::At(ms),
            _ => bail!("an entry needs a start"),
        })
    }
    /// Length in days (all-day) or ms (timed).
    fn length(&self) -> Result<i64> {
        Ok(
            match (&self.start_on, &self.end_on, self.start_at, self.end_at) {
                (Some(a), Some(b), _, _) => (time::day(b)? - time::day(a)?).num_days(),
                (_, _, Some(a), Some(b)) => b - a,
                _ => bail!("an entry needs a start and an end"),
            },
        )
    }
    /// Start and end in ms of an occurrence starting at `s`.
    fn span(&self, s: Start, length: i64) -> Result<(i64, i64)> {
        let local = Clock::default();
        Ok(match s {
            Start::Day(d) => (
                local.midnight(d)?,
                local.midnight(d + chrono::Duration::days(length))?,
            ),
            Start::At(ms) => (ms, ms + length),
        })
    }
    /// The first start and last end over all occurrences (None: forever).
    fn bounds(&self) -> Result<(i64, Option<i64>)> {
        let start = self.start()?;
        let length = self.length()?;
        let (first, end) = self.span(start, length)?;
        let mut last = match &self.rrule {
            None => Some(end),
            Some(rule) => recurrence::last(rule, start, &self.clock()?)?
                .map(|s| self.span(s, length).map(|(_, e)| e))
                .transpose()?,
        };
        let mut first = first;
        for o in self.overrides.iter().filter(|o| o.moved()) {
            let (a, b) = override_span(o)?;
            first = first.min(a);
            last = last.map(|l| l.max(b));
        }
        Ok((first, last))
    }
    /// The occurrences overlapping `[from, to)`, in order.
    pub fn occurrences(&self, title: &str, from: i64, to: i64) -> Result<Vec<Occurrence>> {
        let length = self.length()?;
        let base = |start: i64, end: i64, s: Option<Start>| -> Result<Occurrence> {
            let (start_on, end_on) = match s {
                Some(Start::Day(d)) => (
                    Some(d.to_string()),
                    Some((d + chrono::Duration::days(length)).to_string()),
                ),
                _ => (None, None),
            };
            Ok(Occurrence {
                entry_id: self.id.clone(),
                recurrence_id: None,
                start,
                end,
                start_on,
                end_on,
                title: title.to_owned(),
                notes: self.notes.clone(),
                location: self.location.clone(),
            })
        };
        let start = self.start()?;
        let Some(rule) = &self.rrule else {
            let (a, b) = self.span(start, length)?;
            return Ok(if a < to && b > from {
                vec![base(a, b, Some(start))?]
            } else {
                vec![]
            });
        };
        let overrides: HashMap<&str, &Override> = self
            .overrides
            .iter()
            .map(|o| (o.recurrence_id.as_str(), o))
            .collect();
        let local = Clock::default();
        let mut out = vec![];
        for s in recurrence::starts(rule, start, &self.clock()?, |s| match s {
            Start::Day(d) => local.midnight(d).is_ok_and(|ms| ms < to),
            Start::At(ms) => ms < to,
        })? {
            let (a, b) = self.span(s, length)?;
            let id = recurrence::id(s)?;
            let change = overrides.get(id.as_str());
            if b <= from || change.is_some_and(|o| o.cancelled || o.moved()) {
                continue;
            }
            let mut o = base(a, b, Some(s))?;
            o.recurrence_id = Some(id);
            if let Some(change) = change {
                apply_override(&mut o, change);
            }
            out.push(o);
        }
        // Moved occurrences show where they were moved to.
        for change in self.overrides.iter().filter(|o| o.moved() && !o.cancelled) {
            let (a, b) = override_span(change)?;
            if a < to && b > from {
                let mut o = base(a, b, None)?;
                (o.start_on, o.end_on) = (change.start_on.clone(), change.end_on.clone());
                o.recurrence_id = Some(change.recurrence_id.clone());
                apply_override(&mut o, change);
                out.push(o);
            }
        }
        out.sort_by_key(|o| o.start);
        Ok(out)
    }
}

fn apply_override(o: &mut Occurrence, change: &Override) {
    if let Some(t) = &change.title {
        o.title = t.clone();
    }
    if change.notes.is_some() {
        o.notes = change.notes.clone();
    }
    if change.location.is_some() {
        o.location = change.location.clone();
    }
}

fn override_span(o: &Override) -> Result<(i64, i64)> {
    let local = Clock::default();
    Ok(match (&o.start_on, &o.end_on, o.start_at, o.end_at) {
        (Some(a), Some(b), _, _) => (
            local.midnight(time::day(a)?)?,
            local.midnight(time::day(b)?)?,
        ),
        (_, _, Some(a), Some(b)) => (a, b),
        _ => bail!("an override moves to a start and an end"),
    })
}

impl Resource for Entry {
    type Patch = EntryPatch;
    const TABLE: &'static str = "entries";
    const EVENT: &'static str = "entry";
    fn id(&self) -> &str {
        &self.id
    }
    fn read(r: &Row<'_>) -> Result<Self> {
        Ok(Self {
            id: r.get("id")?,
            calendar_id: r.get("calendar_id")?,
            task_id: r.get("task_id")?,
            habit_id: r.get("habit_id")?,
            project_id: r.get("project_id")?,
            title: r.get("title")?,
            notes: r.get("notes")?,
            location: r.get("location")?,
            start_on: r.get("start_on")?,
            end_on: r.get("end_on")?,
            start_at: r.get("start_at")?,
            end_at: r.get("end_at")?,
            tz: r.get("tz")?,
            rrule: r.get("rrule")?,
            status: serde_json::from_value(V::String(r.get("status")?))?,
            busy: r.get("busy")?,
            reminders: json_list(r, "reminders")?,
            tag_ids: vec![],
            uid: r.get("uid")?,
            overrides: vec![],
            created_at: r.get("created_at")?,
            updated_at: r.get("updated_at")?,
        })
    }
    fn hydrate(&mut self, db: &Connection) -> Result<()> {
        self.tag_ids = tags_of(db, "entry", &self.id)?;
        self.overrides = db
            .prepare_cached(
                "SELECT recurrence_id,cancelled,start_on,end_on,start_at,end_at,title,notes,location
                 FROM entry_overrides WHERE entry_id=? ORDER BY recurrence_id",
            )?
            .query_map([&self.id], |r| {
                Ok(Override {
                    recurrence_id: r.get(0)?,
                    cancelled: r.get(1)?,
                    start_on: r.get(2)?,
                    end_on: r.get(3)?,
                    start_at: r.get(4)?,
                    end_at: r.get(5)?,
                    title: r.get(6)?,
                    notes: r.get(7)?,
                    location: r.get(8)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(())
    }
    fn save(&self, db: &Connection) -> Result<()> {
        ensure!(
            [
                self.task_id.is_some(),
                self.habit_id.is_some(),
                self.project_id.is_some(),
                self.title.is_some()
            ]
            .iter()
            .filter(|x| **x)
            .count()
                == 1,
            "an entry has a title, or belongs to one task, habit or project"
        );
        for day in [&self.start_on, &self.end_on].into_iter().flatten() {
            time::day(day)?;
        }
        let all_day = self.start_on.is_some() && self.end_on.is_some();
        let timed = self.start_at.is_some() && self.end_at.is_some();
        ensure!(all_day != timed, "an entry spans days or times");
        ensure!(self.length()? > 0, "an entry ends after it starts");
        ensure!(
            timed || self.title.is_some(),
            "time blocks have a start and end time"
        );
        self.clock()?;
        if let Some(rule) = &self.rrule {
            recurrence::validate(rule, self.start()?, &self.clock()?)?;
        }
        ensure!(
            self.reminders.iter().all(|m| *m <= 40_320),
            "reminders are at most four weeks ahead"
        );
        let (first, last) = self.bounds()?;
        db.execute(
            "INSERT INTO entries(id,calendar_id,task_id,habit_id,project_id,title,notes,location,
                start_on,end_on,start_at,end_at,tz,rrule,status,busy,reminders,uid,first_at,last_at,
                created_at,updated_at)
             VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)
             ON CONFLICT(id) DO UPDATE SET
                calendar_id=excluded.calendar_id, task_id=excluded.task_id,
                habit_id=excluded.habit_id, project_id=excluded.project_id, title=excluded.title, notes=excluded.notes,
                location=excluded.location, start_on=excluded.start_on, end_on=excluded.end_on,
                start_at=excluded.start_at, end_at=excluded.end_at, tz=excluded.tz,
                rrule=excluded.rrule, status=excluded.status, busy=excluded.busy,
                reminders=excluded.reminders, uid=excluded.uid, first_at=excluded.first_at,
                last_at=excluded.last_at, updated_at=excluded.updated_at",
            params![
                self.id,
                self.calendar_id,
                self.task_id,
                self.habit_id,
                self.project_id,
                self.title,
                self.notes,
                self.location,
                self.start_on,
                self.end_on,
                self.start_at,
                self.end_at,
                self.tz,
                self.rrule,
                self.status.as_str(),
                self.busy,
                serde_json::to_string(&self.reminders)?,
                self.uid,
                first,
                last,
                self.created_at,
                self.updated_at,
            ],
        )?;
        set_tags(db, "entry", &self.id, &self.tag_ids)?;
        db.execute("DELETE FROM entry_overrides WHERE entry_id=?", [&self.id])?;
        let mut add =
            db.prepare_cached("INSERT INTO entry_overrides VALUES(?,?,?,?,?,?,?,?,?,?)")?;
        for o in &self.overrides {
            if o.moved() {
                override_span(o)?;
            }
            add.execute(params![
                self.id,
                o.recurrence_id,
                o.cancelled,
                o.start_on,
                o.end_on,
                o.start_at,
                o.end_at,
                o.title,
                o.notes,
                o.location
            ])?;
        }
        Ok(())
    }
    fn apply(
        db: &Connection,
        _: &mut Vec<V>,
        clock: &Clock,
        prev: Option<Self>,
        p: EntryPatch,
    ) -> Result<Self> {
        let ms = now();
        let mut e = match prev {
            Some(e) => e,
            None => Self {
                id: new_id(db, "entries", p.id)?,
                calendar_id: calendars::default_id(db)?,
                busy: true,
                created_at: ms,
                ..Default::default()
            },
        };
        editable(db, &e.calendar_id)?;
        let series = |e: &Self| (e.start().ok(), e.rrule.clone(), e.length().ok());
        let before = series(&e);
        if let Field::Set(c) = p.calendar_id {
            e.calendar_id = match c {
                Some(c) => c,
                None => calendars::default_id(db)?,
            };
            editable(db, &e.calendar_id)?;
        }
        // Setting one form of the times clears the other.
        if matches!(p.start_on, Field::Set(Some(_))) || matches!(p.end_on, Field::Set(Some(_))) {
            (e.start_at, e.end_at) = (None, None);
        }
        if matches!(p.start_at, Field::Set(Some(_))) || matches!(p.end_at, Field::Set(Some(_))) {
            (e.start_on, e.end_on) = (None, None);
        }
        // So does choosing an owner or a title.
        if [&p.task_id, &p.habit_id, &p.project_id, &p.title]
            .iter()
            .any(|f| matches!(f, Field::Set(Some(_))))
        {
            (e.task_id, e.habit_id, e.project_id, e.title) = (None, None, None, None);
        }
        p.task_id.apply(&mut e.task_id);
        p.habit_id.apply(&mut e.habit_id);
        p.project_id.apply(&mut e.project_id);
        p.title.text(&mut e.title);
        p.notes.text(&mut e.notes);
        p.location.text(&mut e.location);
        p.start_on.apply(&mut e.start_on);
        p.end_on.apply(&mut e.end_on);
        p.start_at.apply(&mut e.start_at);
        p.end_at.apply(&mut e.end_at);
        p.tz.text(&mut e.tz);
        // A timed entry keeps the wall time of whoever placed it.
        if e.start_at.is_some() && e.tz.is_none() {
            e.tz = clock.zone().map(|z| z.name().to_owned());
        }
        p.rrule.text(&mut e.rrule);
        p.status.apply(&mut e.status);
        if let Field::Set(busy) = p.busy {
            e.busy = busy.unwrap_or(true);
        }
        p.reminders.apply(&mut e.reminders);
        p.tag_ids.apply(&mut e.tag_ids);
        // Changing the series renumbers its occurrences: their changes go.
        if before != series(&e) {
            e.overrides.clear();
        }
        e.updated_at = ms;
        Ok(e)
    }
    fn deleting(&self, db: &Connection, events: &mut Vec<V>) -> Result<()> {
        editable(db, &self.calendar_id)?;
        unlink_tasks(db, events, "event_id=?", &self.id)
    }
}

/// Fails for entries of a read-only calendar.
fn editable(db: &Connection, calendar: &str) -> Result<()> {
    let c = find::<Calendar>(db, calendar)?;
    ensure!(
        c.editable(),
        "{} is read-only: it is a copy of a remote calendar",
        c.name
    );
    Ok(())
}

/// Tasks whose deadline was one of the entries matched by `clause` lose it.
pub(super) fn unlink_tasks(
    db: &Connection,
    events: &mut Vec<V>,
    clause: &str,
    id: &str,
) -> Result<()> {
    for mut t in select::<Task>(
        db,
        &format!("WHERE event_id IN (SELECT id FROM entries WHERE {clause})"),
        [id],
    )? {
        t.event_id = None;
        t.event = None;
        t.updated_at = now();
        t.save(db)?;
        t.emit(events, "updated");
    }
    Ok(())
}

/// Announces the time blocks a deleted task, habit or project takes with it.
pub(super) fn owner_deleted(
    db: &Connection,
    events: &mut Vec<V>,
    kind: Owner,
    id: &str,
) -> Result<()> {
    let column = kind.column();
    unlink_tasks(db, events, &format!("{column}=?"), id)?;
    for e in select::<Entry>(db, &format!("WHERE {column}=?"), [id])? {
        e.emit(events, "deleted");
    }
    Ok(())
}

/// Sets or clears (None) the change to one occurrence of a series.
pub fn set_override(
    db: &Connection,
    events: &mut Vec<V>,
    id: &str,
    change: Option<Override>,
    recurrence_id: &str,
) -> Result<Entry> {
    let mut e = find::<Entry>(db, id)?;
    editable(db, &e.calendar_id)?;
    ensure!(e.rrule.is_some(), "only a repeating entry has occurrences");
    e.overrides.retain(|o| o.recurrence_id != recurrence_id);
    if let Some(mut change) = change {
        change.recurrence_id = recurrence_id.to_owned();
        for field in [&mut change.title, &mut change.notes, &mut change.location] {
            *field = field
                .take()
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty());
        }
        e.overrides.push(change);
    }
    e.updated_at = now();
    e.save(db)?;
    e.hydrate(db)?;
    e.emit(events, "updated");
    Ok(e)
}

#[derive(Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Filter {
    pub start: Option<i64>,
    pub end: Option<i64>,
    pub task_id: Option<String>,
    pub habit_id: Option<String>,
    pub project_id: Option<String>,
    pub calendar_id: Option<String>,
}
impl Filter {
    /// Whether it asks for the blocks of one task, habit or project.
    pub fn owned(&self) -> bool {
        self.task_id.is_some() || self.habit_id.is_some() || self.project_id.is_some()
    }
}

/// Entries with occurrences in `[start, end)` and those occurrences. A task,
/// habit or project filter covers hidden calendars too.
pub fn range(db: &Connection, f: &Filter) -> Result<(Vec<Entry>, Vec<Occurrence>)> {
    let (from, to) = (f.start.unwrap_or(i64::MIN), f.end.unwrap_or(i64::MAX));
    let list = select::<Entry>(
        db,
        "WHERE first_at<?1 AND (last_at IS NULL OR last_at>?2)
           AND (?3 IS NULL OR task_id=?3) AND (?4 IS NULL OR habit_id=?4)
           AND (?5 IS NULL OR project_id=?5) AND (?6 IS NULL OR calendar_id=?6)
           AND (?7 OR calendar_id IN (SELECT id FROM calendars WHERE visible))
         ORDER BY first_at",
        params![
            to,
            from,
            f.task_id,
            f.habit_id,
            f.project_id,
            f.calendar_id,
            f.owned()
        ],
    )?;
    let mut entries = vec![];
    let mut occurrences = vec![];
    for e in list {
        let found = e.occurrences(&title(db, &e)?, from, to)?;
        if !found.is_empty() {
            occurrences.extend(found);
            entries.push(e);
        }
    }
    occurrences.sort_by_key(|o| o.start);
    Ok((entries, occurrences))
}

/// An event's title, or a time block's owner's.
pub fn title(db: &Connection, e: &Entry) -> Result<String> {
    if let Some(t) = &e.title {
        return Ok(t.clone());
    }
    let (kind, id) = match (&e.task_id, &e.habit_id, &e.project_id) {
        (Some(id), _, _) => (Owner::Task, id),
        (_, Some(id), _) => (Owner::Habit, id),
        (_, _, Some(id)) => (Owner::Project, id),
        _ => return Ok(String::new()),
    };
    Ok(db.query_row(
        &format!("SELECT title FROM {} WHERE id=?", kind.table()),
        [id],
        |r| r.get(0),
    )?)
}

/// Entries with reminders, as (occurrence, minutes before) firing in `(after, until]`.
pub fn reminders_due(db: &Connection, after: i64, until: i64) -> Result<Vec<(Occurrence, u32)>> {
    let ahead = 40_320 * 60_000;
    let mut out = vec![];
    for e in select::<Entry>(
        db,
        "WHERE reminders<>'[]' AND status<>'cancelled' AND first_at<? AND (last_at IS NULL OR last_at>?)
           AND calendar_id IN (SELECT id FROM calendars WHERE visible)",
        params![until + ahead, after],
    )? {
        for o in e.occurrences(&title(db, &e)?, after, until + ahead)? {
            for m in &e.reminders {
                let at = o.start - i64::from(*m) * 60_000;
                if after < at && at <= until {
                    out.push((o.clone(), *m));
                }
            }
        }
    }
    Ok(out)
}
