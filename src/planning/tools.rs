//! The agent's planning tools. Each takes a batch of items that run in order
//! and fail on their own, so a retry repeats only the failed indices. Dates
//! and times are local to the batch's time zone; tags are named by path.

use super::calendars::{Account, Calendar, CalendarPatch, Source};
use super::entries::{Entry, EntryPatch, Filter, Override};
use super::evening::{self, Evening};
use super::goals::{self, Goal, GoalPatch, Horizon, Measure};
use super::habits::{self, Check, DayOff, DayOffPatch, Habit, HabitPatch};
use super::links::{Link, LinkPatch};
use super::notes::{self, Note, NotePatch};
use super::projects::{self, Project, ProjectPatch};
use super::sessions::{self, Session, SessionPatch};
use super::tags::{Tag, TagPatch};
use super::tasks::{Priority, RepeatFrom, Status, TaskPatch};
use super::*;
use crate::Shared;
use chrono::{Duration, NaiveDate};
use schemars::JsonSchema;
use serde_json::Map;
use smelt_sdk::{CombinedTools, Tool};
use std::sync::Arc;

#[cfg(test)]
#[path = "tools_tests.rs"]
mod tests;

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Batch {
    /// Ordered operations. Retry only failed indices.
    #[schemars(length(min = 1, max = 100), with = "Vec<serde_json::Map<String,V>>")]
    items: Vec<V>,
    /// IANA timezone for local dates and times. Defaults to server local time.
    timezone: Option<String>,
}

const TASKS: &str = "action: list, create, update, complete, cancel, reopen, focus, unfocus, focusTarget, move, delete. Use id except on create and list. \
list filters: id, status (todo/doing/done/cancelled), priority (minimum), tag, parentId (none for top level), goalId, projectId, focus (a day: that day's focus tasks), search, dueAfter, dueBefore (inclusive planned days), deadlineBefore (inclusive), limit; it returns open and closed tasks, postponed lists the days a task was pushed back from, focus the days it was a focus task, minutes the time spent in sessions on it. \
Fields: title, notes (may mention items, see the notes tool), url, priority (none, low, medium, high), progress (0-100, sets doing), status, \
due (when the user plans to do it: YYYY-MM-DD or a local time), deadline (when it must be done: a day or time, only for real deadlines like a submission or exam), eventId (the deadline is the start of this calendar event, e.g. an exam), \
estimateMinutes, goalId (the goal it works toward; a subtask without one works toward its parent's), projectId (the project it belongs to; a subtask without one belongs to its parent's), recurrence (RRULE such as FREQ=WEEKLY;BYDAY=MO, needs due), repeatFrom (due: the next date follows the schedule; done: it counts from completion), reminders (minutes before due), tags (paths), parentId. null clears a field. \
complete and cancel close a task; a repeating one then gets its next copy. move takes before or after (a sibling's id) or parentId (null for top level). Moving due later once its day has come counts as a postpone. \
focus (id, day: default today) makes a task one of the day's focus tasks, at most 3 a day: the few that matter most, which win the day along with the habit target; unfocus takes it out. focusTarget (target 1-3) sets how many of them win the day. Priority stays separate: how important a task is in general.";

const CALENDAR: &str = "action: list (start, end, taskId, habitId, projectId, calendarId), create, update, delete, occurrence, restore, calendars, addCalendar, updateCalendar, deleteCalendar, remote, sync, import, disconnect. \
An entry is an event (title) or a time block reserved for a task, habit or project (taskId, habitId or projectId). \
start and end: a local YYYY-MM-DDTHH:MM or RFC 3339 for timed entries, or YYYY-MM-DD for all-day ones, where end is the day after the last (default start + 1 day). Time blocks are timed. \
Fields: notes, location, recurrence (RRULE), status (confirmed, tentative, cancelled), busy (false: does not block time), reminders (minutes before), tags (paths), calendarId (default: the first local calendar). \
list returns occurrences with their recurrenceId, free gaps between busy times, overlaps, and tasks planned or due in the range; it defaults to today. With taskId, habitId, projectId or calendarId and no start or end it returns all matching entries instead. \
occurrence changes one occurrence of a repeating entry: id, recurrenceId, and cancel:true or any of start, end, title, notes, location (null clears), keeping its earlier changes; restore undoes them. \
calendars lists calendars and accounts. Remote calendars (iCloud, .ics feeds) are read-only copies. addCalendar: name and hue for a local calendar, url for an .ics feed, or accountId and url (from remote, which lists an account's calendars) for CalDAV. updateCalendar: id, name, hue, visible. sync refreshes a remote calendar (id). import copies iCalendar text (ics) into a local calendar (calendarId). disconnect (accountId) removes a CalDAV account and its calendars; accounts are connected in the app.";

const TAGS: &str = "Hierarchical tags shared by tasks, entries and links, named by path (Work::Design). action: list, create (name, hue), rename (name, to: a new path, which may move it), color (name, hue 0-359 or null), move (name, before or after: a sibling's path), delete (name: removes it and its children everywhere). A top-level tag is an area; its hue colors what it tags.";

const LINKS: &str = "Bookmarks: action list (optional tag; projectId: a project's links, none: those without one), create, update or delete. Use id for changes. Fields: url, title, notes, tags (paths), projectId (the project it is for, such as its repository or website).";

const STATISTICS: &str = "Compare periods to preceding periods. days (1-366, default 7), end (inclusive YYYY-MM-DD), daily and hours booleans. Scheduled minutes count timed calendar time, not actual time worked (see sessions). Tasks kept were done by their planned day; broken were postponed, done late or left open. A day is won when there is something to win, the habit target is reached and at least focusTarget of the day's focus tasks (all of them when fewer) were done by that day; postponing other tasks doesn't lose it.";

const GOALS: &str = "Goals say why: what the user works toward over a period. action: list (status: active by default, achieved, dropped or all; horizon; id), create, update, log, achieve, drop, reopen, next, delete. \
Fields: title, horizon (week, month, quarter, year or custom), start (any day in the period, default today; for custom the first day), end (custom only: the last day, inclusive), why (what it is for), doneWhen (what done looks like), measure (done: a milestone; number: toward target with unit, logged by day; tasks: linked tasks done), target, unit, stretch (true: ambitious on purpose, 70% is a win), obstacle (what could get in the way) and plan (if it happens, what the user will do), parentId (the bigger goal it supports), area (a top-level tag path), icon and hue (as for habits; a sub-goal usually shares its parent's). null clears a field. \
Tasks and habits link with their goalId. log adds progress to a number goal: id, amount (sets the day's total) or delta, day (default today). next moves a week, month, quarter or year goal to the next period (the current one if that is already over), progress kept. \
list returns progress (done, total, percent), pace (where an even pace would be by today, as a percent), daysLeft, minutes spent (sessions on it and its tasks and habits) and linked tasks and habits. A good goal is specific (doneWhen), measurable, achievable (check the pace), relevant (why, parent) and time-bound; suggest supporting habits or tasks for it and help phrase it as something to do rather than to stop.";

const SESSIONS: &str = "Work sessions record time actually spent, apart from completion, and compare with planned time blocks. action: list (start, end: default today), start, stop, log, update, delete. \
start begins a session now for one taskId, habitId, goalId or projectId, or a title for something unplanned, with an optional note; it stops the running one and links a block running now. stop ends the running session. log records a past one: start and end (local times) plus what it was for. update changes id's start, end (null: running again), note or what it was for (a title makes it unplanned). Only one session runs at a time.";

const PROJECTS: &str = "Projects are ongoing work without a deadline, such as an app, a garden or a trip; goals are outcomes over a period. action: list (status: active by default, paused, done or all; id), create, update, delete. \
Fields: title, description (Markdown: what it is, why, how it works; may mention items, see the notes tool), status (active; paused: on hold; done), area (a tag path), icon and hue (as for habits). null clears a field. \
picture (id, url) shows the icon of the site at url (a GitHub link: its owner's avatar) instead of the project's icon; url null removes it. \
Tasks, links, time blocks and sessions join a project with projectId; a subtask belongs to its parent's project. Notes hold the user's thoughts on it. delete keeps its tasks, notes and links without a project. \
list returns openTasks, doneTasks, notes, minutes spent (sessions on it and its tasks), its links and whether it has a picture.";

const NOTES: &str = "Notes hold the user's thoughts and ideas, in a project or on their own, until they become a task or are deleted. action: list (projectId: a project's notes, none: those without one; search), create (text, projectId), update (id, text, projectId), delete (id), task (id: turns the note into a task in its project, first line as title and the rest as its notes (all of it when the first line has mentions), and deletes the note; mentions of it then point to the task). \
Note text, task notes and project descriptions can mention a task, note or project as a Markdown link [title](task:id), [title](note:id) or [title](project:id), without making it a subtask or moving it. A tasks or notes list search for task:id, note:id or project:id finds what mentions that item. \
File an idea or thought about a project as a note there and a random one without a project. Make a task only when the user wants to act on it.";

fn habits_help() -> String {
    format!(
        "action: list (optional id, days, archived), create, update, check, dayOff, updateDayOff, deleteDayOff, resume, archive, restore, target, evening, move, stack, unstack, delete. day defaults to today. \
Settings: title, negative (true: a habit to avoid), quit, start (the first day it counts, today or earlier; default day on create), a schedule, goalId (the goal it supports), amountGoal, amountStep, unit, icon, hue, rating, segmented, slots. \
rating: true rates a habit 1-5 each day (check with amount; amountGoal is the good-day bar). segmented: true shows a count goal as a segmented ring. For avoid habits done:false records a slip. quit: true (the default for a new avoid habit, like smoking) means any slip ends the streak; false (cutting back, like procrastination) forgives one like any habit. \
check takes id and exactly one of done, amount, delta or miss. miss:true lets a habit go for the day (Skip in the app): it counts as missed, settles the day and stops reminders; miss:false takes it back. \
slots are the habit's places in the daily routine, [{{label}}]: one for most habits; a daily check-off habit done at several times of day (skincare morning and evening) has one per time, and the day is met when all are checked. With several, check takes slot (index; default all). \
Schedule: weekdays (Mon-Sun) it is due; or weeklyGoal, days a week on any days, with weekdays as the planned days it shows in the daily list (missing a planned day is no miss, only the week counts); or every (2-365) days after it was last done, due until done. \
move places a time of day in the routine: id and slot (default 0), then before or after another habit's id with otherSlot (default 0). \
stack puts a time of day (id, slot) in a stack with another (onto, otherSlot), shown together as one card in the routine, like shower, skincare and brushing teeth; unstack takes it out. \
dayOff excuses days so nothing counts and no streak breaks: day (first day), resumeDay (the day habits resume; omit to stay off until resume), note, and id for one habit (omit for all). resume ends days off on day. updateDayOff changes a day off (id, start, resumeDay where null stays off until resume, note); deleteDayOff removes it as if it never was. \
evening sets when the evening nudges come: atStake (what is still at stake today) and review (the day's review), as HH:MM or empty for none. \
list returns habits in routine order with streak (missing one period is forgiven, two in a row end it, any slip ends a quit habit; missedLast means one more miss ends it), per-time slotRates, and days whose checked and missed bits are per slot, plus the daily target, focusTarget and evening times. \
icon: {}. hue: 0-359 or -1 for automatic; palette red 24, orange 55, amber 80, yellow 105, lime 125, green 145, mint 170, teal 195, blue 225, indigo 258, violet 280, purple 300, magenta 325, pink 345.",
        ICONS.join(", ")
    )
}

pub fn tools(app: &Shared) -> Result<CombinedTools> {
    let habits = habits_help();
    let mut tools = CombinedTools::new();
    for (name, description) in [
        ("tasks", TASKS),
        ("calendar", CALENDAR),
        ("habits", habits.as_str()),
        ("tags", TAGS),
        ("links", LINKS),
        ("goals", GOALS),
        ("projects", PROJECTS),
        ("notes", NOTES),
        ("sessions", SESSIONS),
        ("statistics", STATISTICS),
    ] {
        let app = Arc::downgrade(app);
        tools = tools.with(Tool::new(name, description, move |batch: Batch, ctx| {
            let app = app.upgrade();
            async move {
                batch
                    .run(&app.context("application closed")?, name, &ctx.cancel)
                    .await
            }
        })?);
    }
    Ok(tools.with(super::show::tool(app)?))
}

impl Batch {
    async fn run(
        self,
        app: &Shared,
        name: &str,
        cancel: &smelt_sdk::CancellationToken,
    ) -> Result<V> {
        ensure!((1..=100).contains(&self.items.len()), "provide 1-100 items");
        let clock = app
            .db
            .transaction(|db, _| Clock::load(db, self.timezone.as_deref()))?;
        let mut results = Vec::new();
        let mut failed = 0;
        for (index, item) in self.items.into_iter().enumerate() {
            let mut row = json!({"index":index});
            if let Some(id) = item["id"].as_str() {
                row["id"] = json!(id);
            }
            let result = if cancel.is_cancelled() {
                Err(anyhow::anyhow!("cancelled"))
            } else {
                execute(app, name, item, &clock).await
            };
            match result {
                Ok(v) => row["result"] = v,
                Err(e) => {
                    row["error"] = json!(format!("{e:#}"));
                    failed += 1;
                }
            }
            results.push(row);
        }
        let output = json!({"now":clock.now()?.to_rfc3339(),"failed":failed,"succeeded":results.len()-failed,"results":results});
        ensure!(failed < results.len(), "{output}");
        Ok(output)
    }
}

/// An item's fields, taken one by one; whatever is left is a mistake.
struct Args(Map<String, V>);
impl Args {
    fn take(&mut self, key: &str) -> Option<V> {
        self.0.remove(key)
    }
    /// Absent keeps, null clears, a value sets.
    fn field<T: DeserializeOwned>(&mut self, key: &str) -> Result<Field<Option<T>>> {
        Ok(match self.take(key) {
            None => Field::Keep,
            Some(V::Null) => Field::Set(None),
            Some(v) => Field::Set(Some(
                serde_json::from_value(v).with_context(|| format!("invalid {key}"))?,
            )),
        })
    }
    fn value<T: DeserializeOwned>(&mut self, key: &str) -> Result<Option<T>> {
        self.take(key)
            .filter(|v| !v.is_null())
            .map(|v| serde_json::from_value(v).with_context(|| format!("invalid {key}")))
            .transpose()
    }
    fn set<T: DeserializeOwned + Default>(&mut self, key: &str) -> Result<Field<T>> {
        Ok(match self.field::<T>(key)? {
            Field::Keep => Field::Keep,
            Field::Set(v) => Field::Set(v.unwrap_or_default()),
        })
    }
    /// An id that null, "none" or "" clears.
    fn ref_id(&mut self, key: &str) -> Result<Field<Option<String>>> {
        Ok(match self.field::<String>(key)? {
            Field::Set(Some(id)) if id.is_empty() || id == "none" => Field::Set(None),
            other => other,
        })
    }
    fn text(&mut self, key: &str) -> Result<Option<String>> {
        self.value(key)
    }
    fn id(&mut self) -> Result<String> {
        self.text("id")?
            .filter(|s| !s.is_empty())
            .context("id required")
    }
    fn done(self, action: &str) -> Result<()> {
        match self.0.keys().next() {
            Some(key) => bail!("unexpected {key} for {action}"),
            None => Ok(()),
        }
    }
}

async fn execute(app: &Shared, name: &str, item: V, clock: &Clock) -> Result<V> {
    let V::Object(map) = item else {
        bail!("expected an object")
    };
    let mut args = Args(map);
    if name == "statistics" {
        return reports::statistics(
            &app.db,
            clock,
            clock.today()?,
            serde_json::from_value(V::Object(args.0))?,
        );
    }
    let action = args.text("action")?.context("missing action")?;
    match name {
        "tasks" => tasks_tool(&app.db, clock, &action, args),
        "calendar" => calendar_tool(app, clock, &action, args).await,
        "habits" => habits_tool(&app.db, clock, &action, args),
        "goals" => goals_tool(&app.db, clock, &action, args),
        "projects" => projects_tool(app, clock, &action, args).await,
        "notes" => notes_tool(&app.db, clock, &action, args),
        "sessions" => sessions_tool(&app.db, clock, &action, args),
        "tags" => tags_tool(&app.db, clock, &action, args),
        "links" => links_tool(&app.db, clock, &action, args),
        _ => bail!("unknown tool"),
    }
}

/// A day or a moment, from `YYYY-MM-DD` or a time.
enum When {
    Day(NaiveDate),
    At(i64),
}
fn when(clock: &Clock, value: &str) -> Result<When> {
    if value.len() == 10 {
        return Ok(When::Day(time::day(value)?));
    }
    Ok(When::At(clock.moment(value)?))
}
/// The `*_on` and `*_at` fields of a date that is a day or a moment.
type DayOrMoment = (Field<Option<String>>, Field<Option<i64>>);
/// Sets a day-or-moment pair from an agent value; null clears both.
fn dates(clock: &Clock, value: Field<Option<String>>) -> Result<DayOrMoment> {
    Ok(match value {
        Field::Keep => (Field::Keep, Field::Keep),
        Field::Set(None) => (Field::Set(None), Field::Set(None)),
        Field::Set(Some(v)) => match when(clock, &v)? {
            When::Day(d) => (Field::Set(Some(d.to_string())), Field::Set(None)),
            When::At(ms) => (Field::Set(None), Field::Set(Some(ms))),
        },
    })
}
fn tag_ids(
    db: &Connection,
    events: &mut Vec<V>,
    clock: &Clock,
    paths: Field<Option<Vec<String>>>,
) -> Result<Field<Vec<String>>> {
    Ok(match paths {
        Field::Keep => Field::Keep,
        Field::Set(paths) => Field::Set(
            paths
                .unwrap_or_default()
                .iter()
                .map(|p| tags::resolve(db, events, clock, p))
                .collect::<Result<_>>()?,
        ),
    })
}
/// A local day or time for the agent to read.
fn local(clock: &Clock, day: &Option<String>, at: Option<i64>) -> Result<V> {
    Ok(match (day, at) {
        (Some(d), _) => json!(d),
        (None, Some(ms)) => json!(clock.stamp(ms)?),
        _ => V::Null,
    })
}
/// Moves the dates of a record into local form, and tag ids into paths.
fn readable(db: &Connection, clock: &Clock, mut v: V, pairs: &[(&str, &str, &str)]) -> Result<V> {
    for (name, on, at) in pairs {
        let value = local(clock, &v[*on].as_str().map(str::to_owned), v[*at].as_i64())?;
        let o = v.as_object_mut().context("expected a record")?;
        o.remove(*on);
        o.remove(*at);
        if !value.is_null() {
            o.insert((*name).into(), value);
        }
    }
    if let Some(ids) = v.get("tagIds").and_then(V::as_array) {
        let ids: Vec<String> = ids
            .iter()
            .filter_map(|i| i.as_str().map(str::to_owned))
            .collect();
        let o = v.as_object_mut().context("expected a record")?;
        o.remove("tagIds");
        if !ids.is_empty() {
            o.insert("tags".into(), json!(tags::paths(db, &ids)?));
        }
    }
    Ok(v)
}
pub(super) fn task_view(db: &Connection, clock: &Clock, t: &Task) -> Result<V> {
    let mut v = readable(
        db,
        clock,
        json!(t),
        &[
            ("due", "dueOn", "dueAt"),
            ("deadline", "deadlineOn", "deadlineAt"),
        ],
    )?;
    for key in ["rank", "createdAt", "updatedAt"] {
        v.as_object_mut().context("expected a task")?.remove(key);
    }
    if let Some(ms) = t.closed_at {
        v["closedAt"] = json!(clock.stamp(ms)?);
    }
    // A deadline tied to an event is that event's start.
    if let Some(e) = &t.event {
        v["deadline"] = local(clock, &e.start_on, e.start_at)?;
        v["event"] = json!(e.title);
    }
    let spent: Option<i64> = db.query_row(
        "SELECT sum(coalesce(end_at,?2)-start_at) FROM sessions WHERE task_id=?1",
        params![t.id, now()],
        |r| r.get(0),
    )?;
    if let Some(ms) = spent.filter(|ms| *ms >= 60_000) {
        v["minutes"] = json!((ms as f64 / 60_000.0).round());
    }
    Ok(v)
}

fn task_patch(
    db: &Connection,
    events: &mut Vec<V>,
    clock: &Clock,
    args: &mut Args,
) -> Result<TaskPatch> {
    let (due_on, due_at) = dates(clock, args.field("due")?)?;
    let (deadline_on, deadline_at) = dates(clock, args.field("deadline")?)?;
    let parent_id = args.ref_id("parentId")?;
    Ok(TaskPatch {
        parent_id,
        title: args.set("title")?,
        notes: args.field("notes")?,
        url: args.field("url")?,
        status: args.set("status")?,
        priority: args.set("priority")?,
        progress: args.field("progress")?,
        due_on,
        due_at,
        deadline_on,
        deadline_at,
        event_id: args.field("eventId")?,
        estimate_minutes: args.field("estimateMinutes")?,
        rrule: args.field("recurrence")?,
        repeat_from: args.field::<RepeatFrom>("repeatFrom")?,
        reminders: args.set("reminders")?,
        tag_ids: tag_ids(db, events, clock, args.field("tags")?)?,
        goal_id: args.field("goalId")?,
        project_id: args.ref_id("projectId")?,
        ..Default::default()
    })
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct Query {
    id: String,
    status: Option<Status>,
    priority: Option<Priority>,
    tag: String,
    parent_id: String,
    goal_id: String,
    project_id: String,
    focus: Option<String>,
    search: String,
    due_before: Option<String>,
    due_after: Option<String>,
    deadline_before: Option<String>,
    limit: Option<usize>,
}
fn find_tasks(db: &Connection, clock: &Clock, q: Query) -> Result<V> {
    let day = |d: &Option<String>| d.as_deref().map(time::day).transpose();
    let (before, after, deadline) = (
        day(&q.due_before)?,
        day(&q.due_after)?,
        day(&q.deadline_before)?,
    );
    let tag = (!q.tag.is_empty())
        .then(|| tags::lookup(db, &q.tag))
        .transpose()?;
    let under: Vec<String> = match &tag {
        Some(id) => db
            .prepare("WITH RECURSIVE sub(id) AS (SELECT ? UNION SELECT tags.id FROM tags JOIN sub ON tags.parent_id=sub.id) SELECT id FROM sub")?
            .query_map([id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?,
        None => vec![],
    };
    let in_project: Vec<String> = if q.project_id.is_empty() {
        vec![]
    } else {
        db.prepare(&format!(
            "SELECT id FROM tasks t WHERE {}=?",
            projects::TASK_PROJECT
        ))?
        .query_map([&q.project_id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?
    };
    let search = q.search.to_lowercase();
    let mut out = vec![];
    for t in &tasks::list(db)? {
        let planned = t.planned(clock);
        let keep = if !q.id.is_empty() {
            t.id == q.id
        } else {
            q.status.is_none_or(|s| s == t.status)
                && q.priority.is_none_or(|p| t.priority >= p)
                && (tag.is_none() || t.tag_ids.iter().any(|id| under.contains(id)))
                && (q.parent_id.is_empty()
                    || t.parent_id.as_deref().unwrap_or("none") == q.parent_id)
                && (q.goal_id.is_empty() || t.goal_id.as_deref() == Some(&q.goal_id))
                && (q.project_id.is_empty() || in_project.contains(&t.id))
                && q.focus.as_ref().is_none_or(|d| t.focus.contains(d))
                && (search.is_empty()
                    || t.title.to_lowercase().contains(&search)
                    || t.notes
                        .as_deref()
                        .is_some_and(|n| n.to_lowercase().contains(&search)))
                && before.is_none_or(|b| planned.is_some_and(|p| p <= b))
                && after.is_none_or(|a| planned.is_some_and(|p| p >= a))
                && deadline.is_none_or(|b| t.deadline(clock).is_some_and(|d| d <= b))
        };
        if keep {
            out.push(task_view(db, clock, t)?);
        }
        if q.limit.is_some_and(|n| out.len() >= n) {
            break;
        }
    }
    Ok(json!(out))
}

fn tasks_tool(s: &Store, clock: &Clock, action: &str, mut args: Args) -> Result<V> {
    if action == "list" {
        return s.transaction(|db, _| {
            find_tasks(db, clock, serde_json::from_value(V::Object(args.0))?)
        });
    }
    if action == "focusTarget" {
        let target = args.value("target")?.context("target required")?;
        args.done(action)?;
        return tasks::set_focus_target(s, target);
    }
    s.transaction(|db, events| {
        let task = match action {
            "create" => {
                let patch = task_patch(db, events, clock, &mut args)?;
                args.done(action)?;
                write::<Task>(db, events, clock, None, patch)?
            }
            "update" => {
                let id = args.id()?;
                let patch = task_patch(db, events, clock, &mut args)?;
                args.done(action)?;
                write::<Task>(db, events, clock, Some(&id), patch)?
            }
            "focus" | "unfocus" => {
                let id = args.id()?;
                let day = match args.text("day")? {
                    Some(d) => time::day(&d)?.to_string(),
                    None => clock.today()?.to_string(),
                };
                args.done(action)?;
                let mut focus = find::<Task>(db, &id)?.focus;
                focus.retain(|d| *d != day);
                if action == "focus" {
                    focus.push(day);
                }
                let patch = TaskPatch {
                    focus: Field::Set(focus),
                    ..Default::default()
                };
                write::<Task>(db, events, clock, Some(&id), patch)?
            }
            "complete" | "cancel" | "reopen" => {
                let id = args.id()?;
                args.done(action)?;
                let status = match action {
                    "complete" => Status::Done,
                    "cancel" => Status::Cancelled,
                    _ => Status::Todo,
                };
                write::<Task>(db, events, clock, Some(&id), TaskPatch::status(status))?
            }
            "move" => {
                let id = args.id()?;
                let (before, after) = (args.text("before")?, args.text("after")?);
                let parent = args.field::<String>("parentId")?;
                args.done(action)?;
                let mut patch = TaskPatch::default();
                if let Some(anchor) = after.as_ref().or(before.as_ref()) {
                    let a = find::<Task>(db, anchor)?;
                    ensure!(a.id != id, "move a task beside another one");
                    patch.rank = Field::Set(rank_beside(
                        db,
                        "tasks",
                        "parent_id IS ?",
                        &[&a.parent_id],
                        &a.rank,
                        after.is_some(),
                    )?);
                    patch.parent_id = Field::Set(a.parent_id);
                } else if let Field::Set(p) = parent {
                    patch.parent_id = Field::Set(p.filter(|p| !p.is_empty() && p != "none"));
                } else {
                    bail!("move needs before, after or parentId");
                }
                write::<Task>(db, events, clock, Some(&id), patch)?
            }
            "delete" => {
                let id = args.id()?;
                args.done(action)?;
                remove::<Task>(db, events, &id)?
            }
            _ => bail!("unknown action {action}"),
        };
        task_view(db, clock, &task)
    })
}

fn habits_tool(s: &Store, clock: &Clock, action: &str, mut args: Args) -> Result<V> {
    let today = clock.today()?;
    let day = match args.text("day")? {
        Some(d) => time::day(&d)?,
        None => today,
    };
    ensure!(
        day <= today || matches!(action, "dayOff" | "resume"),
        "a future day only takes days off"
    );
    Ok(match action {
        "list" => {
            let id = args.text("id")?;
            let days = args.value("days")?.unwrap_or(7);
            let archived = args.value("archived")?.unwrap_or(false);
            args.done(action)?;
            let mut out = habits::report(s, id.as_deref(), day, days, archived)?;
            s.transaction(|db, _| {
                out["focusTarget"] = json!(tasks::focus_target(db)?);
                out["evening"] = json!(Evening::load(db)?);
                Ok(())
            })?;
            out
        }
        "check" => {
            let id = args.id()?;
            let check = Check {
                done: args.value("done")?,
                amount: args.value("amount")?,
                delta: args.value("delta")?,
                miss: args.value("miss")?,
                slot: args.value("slot")?,
            };
            args.done(action)?;
            habits::check(s, &id, day, check)?
        }
        "dayOff" => {
            let habit = args.text("id")?;
            let end = args.text("resumeDay")?.map(|d| time::day(&d)).transpose()?;
            let note = args.text("note")?;
            args.done(action)?;
            let off: DayOff = s.transaction(|db, e| {
                habits::take_day_off(db, e, clock, habit.as_deref(), day, end, note)
            })?;
            json!(off)
        }
        "updateDayOff" => {
            let id = args.id()?;
            let patch = DayOffPatch {
                start_on: match args.text("start")? {
                    Some(d) => Field::Set(time::day(&d)?.to_string()),
                    None => Field::Keep,
                },
                end_on: match args.field::<String>("resumeDay")? {
                    Field::Set(Some(d)) => Field::Set(Some(time::day(&d)?.to_string())),
                    Field::Set(None) => Field::Set(None),
                    Field::Keep => Field::Keep,
                },
                note: args.field("note")?,
                ..Default::default()
            };
            args.done(action)?;
            json!(save::<DayOff>(s, clock, Some(&id), patch)?)
        }
        "deleteDayOff" => {
            let id = args.id()?;
            args.done(action)?;
            json!(delete::<DayOff>(s, &id)?)
        }
        "evening" => {
            let mut times = s.transaction(|db, _| Evening::load(db))?;
            if let Some(at) = args.text("atStake")? {
                times.at_stake = at;
            }
            if let Some(at) = args.text("review")? {
                times.review = at;
            }
            args.done(action)?;
            evening::set_evening(s, times)?
        }
        "resume" => {
            let habit = args.text("id")?;
            args.done(action)?;
            s.transaction(|db, e| habits::resume(db, e, habit.as_deref(), day))?;
            json!({})
        }
        "target" => {
            let target = args.value("target")?.context("target required")?;
            args.done(action)?;
            habits::set_target(s, target)?
        }
        "archive" | "restore" => {
            let id = args.id()?;
            args.done(action)?;
            let restore = action == "restore";
            let patch = HabitPatch {
                end_on: Field::Set((!restore).then(|| day.to_string())),
                restore_on: restore.then(|| day.to_string()),
                ..Default::default()
            };
            json!(save::<Habit>(s, clock, Some(&id), patch)?)
        }
        "move" => {
            let id = args.id()?;
            let slot = args.value("slot")?.unwrap_or(0);
            let other_slot = args.value("otherSlot")?.unwrap_or(0);
            let (anchor, after) = match (args.text("before")?, args.text("after")?) {
                (Some(a), None) => (a, false),
                (None, Some(a)) => (a, true),
                _ => bail!("move needs before or after"),
            };
            args.done(action)?;
            json!(habits::place(
                s, clock, &id, slot, &anchor, other_slot, after
            )?)
        }
        "stack" | "unstack" => {
            let id = args.id()?;
            let slot = args.value("slot")?.unwrap_or(0);
            let onto = match action {
                "stack" => Some((
                    args.text("onto")?.context("onto required")?,
                    args.value("otherSlot")?.unwrap_or(0),
                )),
                _ => None,
            };
            args.done(action)?;
            let onto = onto.as_ref().map(|(o, s)| (o.as_str(), *s));
            json!(habits::stack(s, clock, &id, slot, onto)?)
        }
        "create" | "update" => {
            let id = match action {
                "update" => Some(args.id()?),
                _ => None,
            };
            let mut patch = habit_patch(&mut args)?;
            let start = args.text("start")?.map(|d| time::day(&d)).transpose()?;
            args.done(action)?;
            if let Some(start) = start {
                ensure!(start <= today, "a habit starts today or earlier");
                patch.start_on = Field::Set(start.to_string());
            } else if id.is_none() {
                patch.start_on = Field::Set(day.to_string());
            }
            json!(save::<Habit>(s, clock, id.as_deref(), patch)?)
        }
        "delete" => {
            let id = args.id()?;
            args.done(action)?;
            delete::<Habit>(s, &id)?;
            json!({"deleted":id})
        }
        _ => bail!("unknown action {action}"),
    })
}
/// A habit's or goal's color; -1 picks one automatically.
fn hue(args: &mut Args) -> Result<Field<Option<u16>>> {
    Ok(match args.field::<i32>("hue")? {
        Field::Set(Some(-1)) | Field::Set(None) => Field::Set(None),
        Field::Set(Some(h)) => Field::Set(Some(u16::try_from(h).context("invalid hue")?)),
        Field::Keep => Field::Keep,
    })
}

/// Habit settings; weekdays are names, and hue -1 picks one automatically.
/// A schedule is weekdays, a weeklyGoal with optional planned weekdays, or
/// every few days.
fn habit_patch(args: &mut Args) -> Result<HabitPatch> {
    let names = args.value::<Vec<String>>("weekdays")?;
    let mask = |names: &[String]| match names {
        [] => Ok(0),
        names => habits::weekday_mask(names),
    };
    let (weekdays, weekly_goal, every) = match (
        names,
        args.value::<u8>("weeklyGoal")?,
        args.value::<u16>("every")?,
    ) {
        (_, Some(_), Some(_)) | (Some(_), None, Some(_)) => {
            bail!("choose weekdays, weeklyGoal or every")
        }
        (names, Some(goal), None) => {
            ensure!(goal > 0, "invalid weeklyGoal");
            let planned = mask(names.as_deref().unwrap_or_default())?;
            (Field::Set(planned), Field::Set(goal), Field::Set(0))
        }
        (None, None, Some(days)) => (Field::Set(127), Field::Set(0), Field::Set(days)),
        (Some(names), None, None) => (
            Field::Set(habits::weekday_mask(&names)?),
            Field::Set(0),
            Field::Set(0),
        ),
        (None, None, None) => (Field::Keep, Field::Keep, Field::Keep),
    };
    let hue = hue(args)?;
    Ok(HabitPatch {
        title: args.set("title")?,
        negative: args.set("negative")?,
        quit: args.set("quit")?,
        weekly_goal,
        weekdays,
        every,
        icon: args.set("icon")?,
        hue,
        amount_goal: args.set("amountGoal")?,
        amount_step: args.set("amountStep")?,
        unit: args.field("unit")?,
        slots: args.set("slots")?,
        rating: args.set("rating")?,
        segmented: args.set("segmented")?,
        goal_id: args.field("goalId")?,
        ..Default::default()
    })
}

fn entry_view(db: &Connection, clock: &Clock, e: &Entry) -> Result<V> {
    let mut v = readable(db, clock, json!(e), &[])?;
    let o = v.as_object_mut().context("expected an entry")?;
    for key in [
        "startOn",
        "endOn",
        "startAt",
        "endAt",
        "createdAt",
        "updatedAt",
    ] {
        o.remove(key);
    }
    match (&e.start_on, &e.end_on, e.start_at, e.end_at) {
        (Some(a), Some(b), _, _) => {
            v["start"] = json!(a);
            v["end"] = json!(b);
        }
        (_, _, Some(a), Some(b)) => {
            v["start"] = json!(clock.stamp(a)?);
            v["end"] = json!(clock.stamp(b)?);
        }
        _ => {}
    }
    v["title"] = json!(entries::title(db, e)?);
    Ok(v)
}
/// Start and end of an entry from agent values; an all-day end defaults to the next day.
fn span(
    clock: &Clock,
    start: Option<String>,
    end: Option<String>,
    patch: &mut EntryPatch,
) -> Result<()> {
    let Some(start) = start else {
        ensure!(end.is_none(), "give start with end");
        return Ok(());
    };
    match when(clock, &start)? {
        When::Day(d) => {
            let end = match end.as_deref().map(|e| when(clock, e)).transpose()? {
                Some(When::Day(e)) => e,
                Some(When::At(_)) => bail!("an all-day entry ends on a day"),
                None => d + Duration::days(1),
            };
            patch.start_on = Field::Set(Some(d.to_string()));
            patch.end_on = Field::Set(Some(end.to_string()));
        }
        When::At(ms) => {
            let end = match end.as_deref().map(|e| when(clock, e)).transpose()? {
                Some(When::At(e)) => e,
                _ => bail!("a timed entry needs an end time"),
            };
            patch.start_at = Field::Set(Some(ms));
            patch.end_at = Field::Set(Some(end));
        }
    }
    Ok(())
}
fn entry_patch(
    db: &Connection,
    events: &mut Vec<V>,
    clock: &Clock,
    args: &mut Args,
) -> Result<EntryPatch> {
    let mut patch = EntryPatch {
        calendar_id: args.field("calendarId")?,
        task_id: args.field("taskId")?,
        habit_id: args.field("habitId")?,
        project_id: args.ref_id("projectId")?,
        title: args.field("title")?,
        notes: args.field("notes")?,
        location: args.field("location")?,
        rrule: args.field("recurrence")?,
        status: args.set("status")?,
        busy: args.field("busy")?,
        reminders: args.set("reminders")?,
        tag_ids: tag_ids(db, events, clock, args.field("tags")?)?,
        ..Default::default()
    };
    span(clock, args.text("start")?, args.text("end")?, &mut patch)?;
    Ok(patch)
}
fn calendar_view(clock: &Clock, c: &Calendar) -> Result<V> {
    let mut v = json!(c);
    let o = v.as_object_mut().context("expected a calendar")?;
    for key in ["rank", "createdAt", "updatedAt"] {
        o.remove(key);
    }
    if let Some(ms) = c.synced_at {
        v["syncedAt"] = json!(clock.stamp(ms)?);
    }
    Ok(v)
}

async fn calendar_tool(app: &Shared, clock: &Clock, action: &str, mut args: Args) -> Result<V> {
    let s = &app.db;
    match action {
        "list" => {
            let (start, end) = (args.text("start")?, args.text("end")?);
            let filter = Filter {
                task_id: args.text("taskId")?,
                habit_id: args.text("habitId")?,
                project_id: args.text("projectId")?,
                calendar_id: args.text("calendarId")?,
                ..Default::default()
            };
            args.done(action)?;
            // All of one owner's or calendar's entries, as the app lists them.
            if start.is_none() && end.is_none() && (filter.owned() || filter.calendar_id.is_some())
            {
                return s.transaction(|db, _| {
                    let (list, _) = entries::range(db, &filter)?;
                    let list = list.iter().map(|e| entry_view(db, clock, e));
                    Ok(json!({"entries":list.collect::<Result<Vec<_>>>()?}))
                });
            }
            let today = clock.midnight(clock.date()?)?;
            let from = start.map(|v| match when(clock, &v)? {
                When::Day(d) => clock.midnight(d),
                When::At(ms) => Ok(ms),
            });
            let from = from.transpose()?.unwrap_or(today);
            let to = match end.map(|v| when(clock, &v)).transpose()? {
                Some(When::Day(d)) => clock.midnight(d)?,
                Some(When::At(ms)) => ms,
                None => clock.midnight(clock.day_of(from)? + Duration::days(1))?,
            };
            s.transaction(|db, _| reports::agenda(db, clock, from, to, filter))
        }
        "create" | "update" => s.transaction(|db, events| {
            let id = if action == "update" {
                Some(args.id()?)
            } else {
                None
            };
            let patch = entry_patch(db, events, clock, &mut args)?;
            args.done(action)?;
            let e = write::<Entry>(db, events, clock, id.as_deref(), patch)?;
            entry_view(db, clock, &e)
        }),
        "delete" => {
            let id = args.id()?;
            args.done(action)?;
            s.transaction(|db, events| {
                let e = remove::<Entry>(db, events, &id)?;
                entry_view(db, clock, &e)
            })
        }
        "occurrence" | "restore" => {
            let id = args.id()?;
            let rid = args
                .text("recurrenceId")?
                .context("recurrenceId required")?;
            // What is given changes; the occurrence keeps its other changes.
            let mut given = (Field::Keep, Field::Keep, Field::Keep, None);
            let mut moved = EntryPatch::default();
            if action == "occurrence" {
                given = (
                    args.field::<String>("title")?,
                    args.field::<String>("notes")?,
                    args.field::<String>("location")?,
                    args.value::<bool>("cancel")?,
                );
                span(clock, args.text("start")?, args.text("end")?, &mut moved)?;
            }
            args.done(action)?;
            s.transaction(|db, events| {
                let change = (action == "occurrence").then(|| -> Result<Override> {
                    let mut change = find::<Entry>(db, &id)?
                        .overrides
                        .into_iter()
                        .find(|o| o.recurrence_id == rid)
                        .unwrap_or_default();
                    let (title, notes, location, cancel) = given.clone();
                    title.apply(&mut change.title);
                    notes.apply(&mut change.notes);
                    location.apply(&mut change.location);
                    if let Some(cancel) = cancel {
                        change.cancelled = cancel;
                    }
                    if let (Field::Set(a), Field::Set(b)) = (&moved.start_on, &moved.end_on) {
                        (change.start_on, change.end_on) = (a.clone(), b.clone());
                    }
                    if let (Field::Set(a), Field::Set(b)) = (moved.start_at, moved.end_at) {
                        (change.start_at, change.end_at) = (a, b);
                    }
                    Ok(change)
                });
                let e = entries::set_override(db, events, &id, change.transpose()?, &rid)?;
                entry_view(db, clock, &e)
            })
        }
        "calendars" => {
            args.done(action)?;
            s.transaction(|db, _| {
                Ok(json!({
                    "calendars": calendars::list(db)?.iter().map(|c| calendar_view(clock, c)).collect::<Result<Vec<_>>>()?,
                    "accounts": calendars::accounts(db)?,
                }))
            })
        }
        "addCalendar" | "updateCalendar" => {
            let id = if action == "updateCalendar" {
                Some(args.id()?)
            } else {
                None
            };
            let url = args.text("url")?;
            let account_id = args.text("accountId")?;
            let patch = CalendarPatch {
                name: args.set("name")?,
                hue: args.field("hue")?,
                visible: args.set("visible")?,
                source: id.is_none().then_some(match (&account_id, &url) {
                    (Some(_), _) => Source::Caldav,
                    (None, Some(_)) => Source::Ics,
                    _ => Source::Local,
                }),
                account_id,
                url,
                ..Default::default()
            };
            args.done(action)?;
            let c = save::<Calendar>(s, clock, id.as_deref(), patch)?;
            let c = if c.editable() || id.is_some() {
                c
            } else {
                sync::refresh(app, &c.id).await?
            };
            calendar_view(clock, &c)
        }
        "deleteCalendar" => {
            let id = args.id()?;
            args.done(action)?;
            calendar_view(clock, &delete::<Calendar>(s, &id)?)
        }
        "disconnect" => {
            let id = args.text("accountId")?.context("accountId required")?;
            args.done(action)?;
            delete::<Account>(s, &id)?;
            Ok(json!({"disconnected":id}))
        }
        "remote" => {
            let id = args.text("accountId")?.context("accountId required")?;
            args.done(action)?;
            let account = s.transaction(|db, _| find::<Account>(db, &id))?;
            Ok(json!(sync::discover(&app.http, &account).await?))
        }
        "sync" => {
            let id = args.id()?;
            args.done(action)?;
            calendar_view(clock, &sync::refresh(app, &id).await?)
        }
        "import" => {
            let ics = args.text("ics")?.context("ics required")?;
            let calendar = args.text("calendarId")?;
            args.done(action)?;
            let calendar = match calendar {
                Some(c) => c,
                None => s.transaction(|db, _| calendars::default_id(db))?,
            };
            sync::import(s, &calendar, &ics)
        }
        _ => bail!("unknown action {action}"),
    }
}

fn tags_tool(s: &Store, clock: &Clock, action: &str, mut args: Args) -> Result<V> {
    let name = args.text("name")?;
    s.transaction(|db, events| {
        if action == "list" {
            args.done(action)?;
            let mut out = vec![];
            for t in tags::list(db)? {
                let count = |owner: &str| -> Result<i64> {
                    Ok(db.query_row(&format!("SELECT count(*) FROM {owner}_tags WHERE tag_id=?"), [&t.id], |r| r.get(0))?)
                };
                let mut row = json!({"tag":t.path,"tasks":count("task")?,"entries":count("entry")?,"links":count("link")?});
                if let Some(h) = t.hue {
                    row["hue"] = json!(h);
                }
                out.push(row);
            }
            out.sort_by(|a, b| a["tag"].as_str().cmp(&b["tag"].as_str()));
            return Ok(json!(out));
        }
        let name = name.context("name required")?;
        let tag = if action == "create" {
            let hue = args.field("hue")?;
            args.done(action)?;
            let id = tags::resolve(db, events, clock, &name)?;
            write::<Tag>(db, events, clock, Some(&id), TagPatch { hue, ..Default::default() })?
        } else {
            let id = tags::lookup(db, &name)?;
            match action {
                "rename" => {
                    let to = args.text("to")?.context("to required")?;
                    args.done(action)?;
                    let (parent, leaf) = match to.rsplit_once("::") {
                        Some((parent, leaf)) => (Some(tags::resolve(db, events, clock, parent)?), leaf.trim()),
                        None => (None, to.trim()),
                    };
                    let current = find::<Tag>(db, &id)?;
                    let patch = TagPatch {
                        name: Field::Set(leaf.to_owned()),
                        parent_id: if parent != current.parent_id { Field::Set(parent) } else { Field::Keep },
                        ..Default::default()
                    };
                    write::<Tag>(db, events, clock, Some(&id), patch)?
                }
                "color" => {
                    let hue = args.field("hue")?;
                    args.done(action)?;
                    write::<Tag>(db, events, clock, Some(&id), TagPatch { hue, ..Default::default() })?
                }
                "move" => {
                    let (before, after) = (args.text("before")?, args.text("after")?);
                    args.done(action)?;
                    let anchor = find::<Tag>(db, &tags::lookup(db, after.as_ref().or(before.as_ref()).context("move needs before or after")?)?)?;
                    let rank = rank_beside(db, "tags", "parent_id IS ?", &[&anchor.parent_id], &anchor.rank, after.is_some())?;
                    let patch = TagPatch {
                        parent_id: Field::Set(anchor.parent_id),
                        rank: Field::Set(rank),
                        ..Default::default()
                    };
                    write::<Tag>(db, events, clock, Some(&id), patch)?
                }
                "delete" => {
                    args.done(action)?;
                    remove::<Tag>(db, events, &id)?
                }
                _ => bail!("unknown action {action}"),
            }
        };
        let mut v = json!({"tag":find::<Tag>(db, &tag.id).map(|t| t.path).unwrap_or(tag.path)});
        if let Some(h) = tag.hue {
            v["hue"] = json!(h);
        }
        Ok(v)
    })
}

fn links_tool(s: &Store, clock: &Clock, action: &str, mut args: Args) -> Result<V> {
    s.transaction(|db, events| {
        let view = |l: &Link| readable(db, clock, json!(l), &[]);
        match action {
            "list" => {
                let tag = args
                    .text("tag")?
                    .map(|t| tags::lookup(db, &t))
                    .transpose()?;
                let project = args.text("projectId")?;
                args.done(action)?;
                Ok(json!(
                    links::list(db, tag.as_deref(), project.as_deref())?
                        .iter()
                        .map(view)
                        .collect::<Result<Vec<_>>>()?
                ))
            }
            "create" | "update" => {
                let id = if action == "update" {
                    Some(args.id()?)
                } else {
                    None
                };
                let patch = LinkPatch {
                    url: args.set("url")?,
                    title: args.field("title")?,
                    notes: args.field("notes")?,
                    project_id: args.ref_id("projectId")?,
                    tag_ids: tag_ids(db, events, clock, args.field("tags")?)?,
                    ..Default::default()
                };
                args.done(action)?;
                view(&write::<Link>(db, events, clock, id.as_deref(), patch)?)
            }
            "delete" => {
                let id = args.id()?;
                args.done(action)?;
                view(&remove::<Link>(db, events, &id)?)
            }
            _ => bail!("unknown action {action}"),
        }
    })
}

/// An area from a tag path, created when new; null clears it.
fn area(
    db: &Connection,
    events: &mut Vec<V>,
    clock: &Clock,
    args: &mut Args,
) -> Result<Field<Option<String>>> {
    Ok(match args.field::<String>("area")? {
        Field::Set(Some(path)) => Field::Set(Some(tags::resolve(db, events, clock, &path)?)),
        Field::Set(None) => Field::Set(None),
        Field::Keep => Field::Keep,
    })
}

/// A project as the agent reads it: its area and how far it has come.
fn project_view(db: &Connection, clock: &Clock, p: &Project) -> Result<V> {
    let mut v = json!(p);
    let o = v.as_object_mut().context("expected a project")?;
    for key in ["createdAt", "updatedAt", "closedAt", "tagId"] {
        o.remove(key);
    }
    if let Some(tag) = &p.tag_id {
        o.insert(
            "area".into(),
            json!(tags::paths(db, std::slice::from_ref(tag))?.pop()),
        );
    }
    if let Some(ms) = p.closed_at {
        o.insert("closedAt".into(), json!(clock.stamp(ms)?));
    }
    let s = projects::summary(db, &p.id)?;
    o.insert("openTasks".into(), json!(s.open));
    o.insert("doneTasks".into(), json!(s.done));
    o.insert("notes".into(), json!(s.notes));
    o.insert("minutes".into(), json!((s.spent as f64 / 60_000.0).round()));
    o.remove("image");
    o.insert("picture".into(), json!(p.image.is_some()));
    let links: Vec<V> = links::list(db, None, Some(&p.id))?
        .iter()
        .map(|l| json!({"id":l.id,"url":l.url,"title":l.title}))
        .collect();
    o.insert("links".into(), json!(links));
    Ok(v)
}

async fn projects_tool(app: &Shared, clock: &Clock, action: &str, mut args: Args) -> Result<V> {
    if action == "picture" {
        let id = args.id()?;
        let url = match args.field::<String>("url")? {
            Field::Keep => bail!("url required; null removes the picture"),
            Field::Set(url) => url,
        };
        args.done(action)?;
        let image = match url {
            Some(url) => Some(
                favicons::icon(&app.db, &app.http, &url)
                    .await?
                    .context("that site has no icon")?,
            ),
            None => None,
        };
        let p = projects::set_image(&app.db, &id, image)?;
        return app.db.transaction(|db, _| project_view(db, clock, &p));
    }
    app.db.transaction(|db, events| {
        let project = match action {
            "list" => {
                let id = args.text("id")?;
                let status = args.text("status")?.unwrap_or_else(|| "active".into());
                args.done(action)?;
                let mut out = vec![];
                for p in projects::list(db)? {
                    let keep = match &id {
                        Some(id) => p.id == *id,
                        None => status == "all" || json!(p.status) == json!(status),
                    };
                    if keep {
                        out.push(project_view(db, clock, &p)?);
                    }
                }
                return Ok(json!(out));
            }
            "create" | "update" => {
                let id = (action == "update").then(|| args.id()).transpose()?;
                let patch = ProjectPatch {
                    title: args.set("title")?,
                    description: args.field("description")?,
                    status: args.set("status")?,
                    tag_id: area(db, events, clock, &mut args)?,
                    icon: args.set("icon")?,
                    hue: hue(&mut args)?,
                    ..Default::default()
                };
                args.done(action)?;
                write::<Project>(db, events, clock, id.as_deref(), patch)?
            }
            "delete" => {
                let id = args.id()?;
                args.done(action)?;
                remove::<Project>(db, events, &id)?
            }
            _ => bail!("unknown action {action}"),
        };
        project_view(db, clock, &project)
    })
}

/// A note as the agent reads it: local creation time and its project's title.
fn note_view(db: &Connection, clock: &Clock, n: &Note) -> Result<V> {
    let mut v = json!({"id":n.id,"text":n.text,"created":clock.stamp(n.created_at)?});
    if let Some(id) = &n.project_id {
        v["projectId"] = json!(id);
        v["project"] = json!(
            db.query_row("SELECT title FROM projects WHERE id=?", [id], |r| r
                .get::<_, String>(0))?
        );
    }
    Ok(v)
}

fn notes_tool(s: &Store, clock: &Clock, action: &str, mut args: Args) -> Result<V> {
    s.transaction(|db, events| match action {
        "list" => {
            let project = args.text("projectId")?;
            let search = args.text("search")?.unwrap_or_default().to_lowercase();
            args.done(action)?;
            let rows = notes::list(db)?
                .iter()
                .filter(|n| match project.as_deref() {
                    None => true,
                    Some("none") => n.project_id.is_none(),
                    Some(p) => n.project_id.as_deref() == Some(p),
                })
                .filter(|n| n.text.to_lowercase().contains(&search))
                .map(|n| note_view(db, clock, n))
                .collect::<Result<Vec<_>>>()?;
            Ok(json!(rows))
        }
        "create" | "update" => {
            let id = (action == "update").then(|| args.id()).transpose()?;
            let patch = NotePatch {
                text: args.set("text")?,
                project_id: args.ref_id("projectId")?,
                ..Default::default()
            };
            args.done(action)?;
            note_view(
                db,
                clock,
                &write::<Note>(db, events, clock, id.as_deref(), patch)?,
            )
        }
        "delete" => {
            let id = args.id()?;
            args.done(action)?;
            note_view(db, clock, &remove::<Note>(db, events, &id)?)
        }
        "task" => {
            let id = args.id()?;
            args.done(action)?;
            task_view(db, clock, &notes::to_task(db, events, clock, &id)?)
        }
        _ => bail!("unknown action {action}"),
    })
}

fn goal_patch(
    db: &Connection,
    events: &mut Vec<V>,
    clock: &Clock,
    args: &mut Args,
) -> Result<GoalPatch> {
    let end_on = match args.text("end")? {
        Some(last) => Field::Set((time::day(&last)? + Duration::days(1)).to_string()),
        None => Field::Keep,
    };
    let tag_id = area(db, events, clock, args)?;
    let start_on = match args.text("start")? {
        Some(d) => Field::Set(time::day(&d)?.to_string()),
        None => Field::Keep,
    };
    Ok(GoalPatch {
        parent_id: args.field("parentId")?,
        title: args.set("title")?,
        icon: args.set("icon")?,
        hue: hue(args)?,
        horizon: args.set("horizon")?,
        start_on,
        end_on,
        why: args.field("why")?,
        done_when: args.field("doneWhen")?,
        measure: args.set("measure")?,
        target: args.field("target")?,
        unit: args.field("unit")?,
        stretch: args.set("stretch")?,
        obstacle: args.field("obstacle")?,
        plan: args.field("plan")?,
        tag_id,
        ..Default::default()
    })
}

/// A goal as the agent reads it: its last day, progress, pace and what
/// supports it.
fn goal_view(db: &Connection, clock: &Clock, g: &Goal) -> Result<V> {
    let today = clock.today()?;
    let (start, end) = (time::day(&g.start_on)?, time::day(&g.end_on)?);
    let mut v = json!(g);
    let o = v.as_object_mut().context("expected a goal")?;
    for key in [
        "rank",
        "createdAt",
        "updatedAt",
        "closedAt",
        "endOn",
        "startOn",
        "tagId",
    ] {
        o.remove(key);
    }
    o.insert("start".into(), json!(g.start_on));
    o.insert("end".into(), json!((end - Duration::days(1)).to_string()));
    if let Some(tag) = &g.tag_id {
        o.insert(
            "area".into(),
            json!(tags::paths(db, std::slice::from_ref(tag))?.pop()),
        );
    }
    let p = goals::progress(db, g)?;
    o.insert(
        "progress".into(),
        json!({"done":p.done,"total":p.total,"percent":(p.share()*100.0).round()}),
    );
    let span = (end - start).num_days() as f64;
    let elapsed = ((today - start).num_days() + 1).clamp(0, span as i64) as f64;
    o.insert("pace".into(), json!((100.0 * elapsed / span).round()));
    o.insert("daysLeft".into(), json!((end - today).num_days().max(0)));
    o.insert(
        "minutes".into(),
        json!(
            (goals::spent(
                db,
                &g.id,
                clock.midnight(start)?,
                clock.midnight(end)?,
                true
            )? as f64
                / 60_000.0)
                .round()
        ),
    );
    let titles = |sql: &str| -> Result<Vec<String>> {
        Ok(db
            .prepare(sql)?
            .query_map([&g.id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    };
    let tasks = titles(
        "SELECT title||' ('||status||')' FROM tasks WHERE goal_id=? AND status<>'cancelled' ORDER BY rank",
    )?;
    let habits = titles("SELECT title FROM habits WHERE goal_id=? AND end_on IS NULL")?;
    if !tasks.is_empty() {
        o.insert("tasks".into(), json!(tasks));
    }
    if !habits.is_empty() {
        o.insert("habits".into(), json!(habits));
    }
    Ok(v)
}

fn goals_tool(s: &Store, clock: &Clock, action: &str, mut args: Args) -> Result<V> {
    match action {
        "log" => {
            let id = args.id()?;
            let day = match args.text("day")? {
                Some(d) => time::day(&d)?.to_string(),
                None => clock.today()?.to_string(),
            };
            let (amount, delta) = (args.value::<f64>("amount")?, args.value::<f64>("delta")?);
            args.done(action)?;
            let current = s.transaction(|db, _| {
                Ok(find::<Goal>(db, &id)?
                    .days
                    .get(&day)
                    .copied()
                    .unwrap_or(0.0))
            })?;
            let total = match (amount, delta) {
                (Some(a), None) => a,
                (None, Some(d)) => current + d,
                _ => bail!("log takes amount or delta"),
            };
            let goal = goals::log(s, &id, &day, total)?;
            return s.transaction(|db, _| goal_view(db, clock, &goal));
        }
        "next" => {
            let id = args.id()?;
            args.done(action)?;
            let goal = goals::next_period(s, clock, &id)?;
            return s.transaction(|db, _| goal_view(db, clock, &goal));
        }
        _ => {}
    }
    s.transaction(|db, events| {
        let goal = match action {
            "list" => {
                let id = args.text("id")?;
                let status = args.text("status")?.unwrap_or_else(|| "active".into());
                let horizon = args.value::<Horizon>("horizon")?;
                args.done(action)?;
                let mut out = vec![];
                for g in goals::list(db)? {
                    let keep = match &id {
                        Some(id) => g.id == *id,
                        None => {
                            (status == "all" || json!(g.status) == json!(status))
                                && horizon.is_none_or(|h| g.horizon == h)
                        }
                    };
                    if keep {
                        out.push(goal_view(db, clock, &g)?);
                    }
                }
                return Ok(json!(out));
            }
            "create" => {
                let mut patch = goal_patch(db, events, clock, &mut args)?;
                args.done(action)?;
                if !patch.measure.is_set() && matches!(patch.target, Field::Set(Some(_))) {
                    patch.measure = Field::Set(Measure::Number);
                }
                write::<Goal>(db, events, clock, None, patch)?
            }
            "update" => {
                let id = args.id()?;
                let patch = goal_patch(db, events, clock, &mut args)?;
                args.done(action)?;
                write::<Goal>(db, events, clock, Some(&id), patch)?
            }
            "achieve" | "drop" | "reopen" => {
                let id = args.id()?;
                args.done(action)?;
                let status = match action {
                    "achieve" => goals::Status::Achieved,
                    "drop" => goals::Status::Dropped,
                    _ => goals::Status::Active,
                };
                let patch = GoalPatch {
                    status: Field::Set(status),
                    ..Default::default()
                };
                write::<Goal>(db, events, clock, Some(&id), patch)?
            }
            "delete" => {
                let id = args.id()?;
                args.done(action)?;
                remove::<Goal>(db, events, &id)?
            }
            _ => bail!("unknown action {action}"),
        };
        goal_view(db, clock, &goal)
    })
}

/// A session as the agent reads it: local times, minutes and what it was for.
fn session_view(db: &Connection, clock: &Clock, s: &Session) -> Result<V> {
    let title = |table: &str, id: &Option<String>| -> Result<Option<String>> {
        id.as_ref()
            .map(|id| {
                db.query_row(
                    &format!("SELECT title FROM {table} WHERE id=?"),
                    [id],
                    |r| r.get(0),
                )
            })
            .transpose()
            .map_err(Into::into)
    };
    let mut v = json!({"id":s.id,"start":clock.stamp(s.start_at)?});
    match s.end_at {
        Some(end) => {
            v["end"] = json!(clock.stamp(end)?);
            v["minutes"] = json!(((end - s.start_at) as f64 / 60_000.0).round());
        }
        None => v["running"] = json!(true),
    }
    for (key, value) in [
        ("task", title("tasks", &s.task_id)?),
        ("habit", title("habits", &s.habit_id)?),
        ("goal", title("goals", &s.goal_id)?),
        ("project", title("projects", &s.project_id)?),
        ("title", s.title.clone()),
        ("note", s.note.clone()),
    ] {
        if let Some(value) = value {
            v[key] = json!(value);
        }
    }
    for (key, value) in [
        ("taskId", &s.task_id),
        ("habitId", &s.habit_id),
        ("goalId", &s.goal_id),
        ("projectId", &s.project_id),
        ("entryId", &s.entry_id),
    ] {
        if let Some(value) = value {
            v[key] = json!(value);
        }
    }
    Ok(v)
}

fn session_patch(clock: &Clock, args: &mut Args) -> Result<SessionPatch> {
    let moment = |v: Option<String>| v.map(|v| clock.moment(&v)).transpose();
    Ok(SessionPatch {
        task_id: args.field("taskId")?,
        habit_id: args.field("habitId")?,
        goal_id: args.field("goalId")?,
        project_id: args.ref_id("projectId")?,
        title: args.field("title")?,
        note: args.field("note")?,
        start_at: moment(args.text("start")?)?.map_or(Field::Keep, Field::Set),
        end_at: match args.field::<String>("end")? {
            Field::Set(end) => Field::Set(moment(end)?),
            Field::Keep => Field::Keep,
        },
        ..Default::default()
    })
}

fn sessions_tool(s: &Store, clock: &Clock, action: &str, mut args: Args) -> Result<V> {
    let session = match action {
        "list" => {
            let today = clock.date()?;
            let from = match args.text("start")? {
                Some(v) => clock
                    .moment(&v)
                    .or_else(|_| clock.midnight(time::day(&v)?))?,
                None => clock.midnight(today)?,
            };
            let to = match args.text("end")? {
                Some(v) => clock
                    .moment(&v)
                    .or_else(|_| clock.midnight(time::day(&v)? + Duration::days(1)))?,
                None => clock.midnight(today + Duration::days(1))?,
            };
            args.done(action)?;
            return s.transaction(|db, _| {
                let list = sessions::list(db, from, to)?;
                let minutes: i64 = list
                    .iter()
                    .map(|s| s.end_at.unwrap_or_else(now).min(to) - s.start_at.max(from))
                    .sum::<i64>()
                    / 60_000;
                let rows = list
                    .iter()
                    .map(|x| session_view(db, clock, x))
                    .collect::<Result<Vec<_>>>()?;
                Ok(json!({"minutes":minutes,"sessions":rows}))
            });
        }
        "start" => {
            let patch = session_patch(clock, &mut args)?;
            args.done(action)?;
            sessions::start(s, clock, patch)?
        }
        "stop" => {
            args.done(action)?;
            match sessions::stop(s)? {
                Some(session) => session,
                None => return Ok(json!({"running":false})),
            }
        }
        "log" => {
            let patch = session_patch(clock, &mut args)?;
            args.done(action)?;
            ensure!(
                patch.start_at.is_set() && matches!(patch.end_at, Field::Set(Some(_))),
                "log needs start and end"
            );
            save::<Session>(s, clock, None, patch)?
        }
        "update" => {
            let id = args.id()?;
            let patch = session_patch(clock, &mut args)?;
            args.done(action)?;
            save::<Session>(s, clock, Some(&id), patch)?
        }
        "delete" => {
            let id = args.id()?;
            args.done(action)?;
            delete::<Session>(s, &id)?
        }
        _ => bail!("unknown action {action}"),
    };
    s.transaction(|db, _| session_view(db, clock, &session))
}
