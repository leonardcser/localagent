//! Planning records: tags, tasks, projects, notes, calendars with their
//! entries, habits and links, shared by the HTTP API and the agent's tools.

mod calendars;
mod entries;
mod evening;
mod favicons;
mod goals;
mod habits;
mod links;
mod notes;
mod projects;
mod rank;
mod recurrence;
mod reports;
mod routes;
mod sessions;
mod show;
mod sync;
mod tags;
mod tasks;
mod time;
mod tools;

/// The icons the app can draw, for habits and goals, matching
/// `web/src/lib/features/icons/icons.ts`.
pub(super) const ICONS: &[&str] = &[
    "target",
    "footprints",
    "activity",
    "bike",
    "dumbbell",
    "waves",
    "leaf",
    "droplet",
    "moon",
    "timer",
    "bed",
    "pill",
    "sunrise",
    "heart",
    "book",
    "journal",
    "brain",
    "languages",
    "study",
    "code",
    "plan",
    "sun",
    "apple",
    "coffee",
    "salad",
    "carrot",
    "cook",
    "utensils",
    "sprout",
    "clean",
    "shopping",
    "savings",
    "dog",
    "people",
    "call",
    "music",
    "phone",
    "laptop",
    "palette",
    "camera",
    "tv",
    "games",
    "shower",
    "skincare",
    "meditate",
    "piano",
    "idea",
    "work",
    "discipline",
    "toothbrush",
    "bath",
    "scissors",
    "handwash",
    "shirt",
    "laundry",
    "gratitude",
    "smoking",
    "wine",
    "beer",
    "candy",
    "pizza",
    "gambling",
    "snooze",
];

pub use evening::Evening;
pub use habits::opportunities;
pub use projects::context as active_projects;
pub use routes::routes;
pub use sync::start as sync;
pub use tasks::{Task, open_tasks};
pub use time::Clock;
pub use tools::tools;

/// Creates a task from the JSON the HTTP API takes.
#[cfg(test)]
pub fn create_task(s: &Store, patch: V) -> Result<Task> {
    save::<Task>(s, &Clock::default(), None, serde_json::from_value(patch)?)
}

/// Open tasks planned for `today` or before, or with a deadline coming up, as
/// the agent reads them.
pub fn due_today(db: &Connection, clock: &Clock, today: chrono::NaiveDate) -> Result<Vec<V>> {
    open_tasks(db)?
        .iter()
        .filter(|t| t.in_today(today, clock))
        .map(|t| tools::task_view(db, clock, t))
        .collect()
}

/// Reminder messages for open tasks and calendar entries that fall due in
/// `(after, until]`.
pub fn reminders(db: &Connection, clock: &Clock, after: i64, until: i64) -> Result<Vec<String>> {
    let mut out = vec![];
    for task in open_tasks(db)? {
        let fires = task
            .reminder_times(clock)
            .iter()
            .any(|&at| after < at && at <= until);
        let due = match (&task.due_on, task.due_at) {
            (Some(day), _) => day.clone(),
            (None, Some(at)) => clock.at(at)?.format("%Y-%m-%d %H:%M").to_string(),
            _ => continue,
        };
        if fires {
            out.push(format!("Reminder: {} (due {due})", task.title));
        }
    }
    for (o, _) in entries::reminders_due(db, after, until)? {
        let when = match &o.start_on {
            Some(day) => day.clone(),
            None => clock.at(o.start)?.format("%Y-%m-%d %H:%M").to_string(),
        };
        out.push(format!("Reminder: {} ({when})", o.title));
    }
    Ok(out)
}

use crate::store::Store;
use anyhow::{Context, Result, bail, ensure};
use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value as V, json};

/// A patch field: missing keeps the old value, explicit null clears it.
#[derive(Clone, Default, Debug)]
enum Field<T> {
    #[default]
    Keep,
    Set(T),
}
impl<'de, T: Deserialize<'de> + Default> Deserialize<'de> for Field<T> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Self::Set(Option::<T>::deserialize(d)?.unwrap_or_default()))
    }
}
impl<T> Field<T> {
    fn apply(self, target: &mut T) {
        if let Self::Set(v) = self {
            *target = v
        }
    }
    fn is_set(&self) -> bool {
        matches!(self, Self::Set(_))
    }
}
impl Field<Option<String>> {
    /// The id or text it sets, if any.
    fn chosen(&self) -> Option<String> {
        match self {
            Self::Set(v) => v.clone(),
            Self::Keep => None,
        }
    }
    /// Sets trimmed text; blank text clears it.
    fn text(self, target: &mut Option<String>) {
        if let Self::Set(v) = self {
            *target = v.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        }
    }
}

/// What a time block or work session is for.
#[derive(Clone, Copy)]
enum Owner {
    Task,
    Habit,
    Goal,
    Project,
}
impl Owner {
    const ALL: [Self; 4] = [Self::Task, Self::Habit, Self::Goal, Self::Project];
    fn column(self) -> &'static str {
        match self {
            Self::Task => "task_id",
            Self::Habit => "habit_id",
            Self::Goal => "goal_id",
            Self::Project => "project_id",
        }
    }
    fn table(self) -> &'static str {
        match self {
            Self::Task => "tasks",
            Self::Habit => "habits",
            Self::Goal => "goals",
            Self::Project => "projects",
        }
    }
}

fn now() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
fn json_list<T: DeserializeOwned>(row: &Row<'_>, col: &str) -> Result<T> {
    Ok(serde_json::from_str(row.get_ref(col)?.as_str()?)?)
}
fn is_false(b: &bool) -> bool {
    !*b
}

/// A client may choose the id of a new record, for optimistic updates.
fn new_id(db: &Connection, table: &str, id: Option<String>) -> Result<String> {
    let id = id.unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string()[..16].to_owned());
    ensure!(
        id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit()),
        "invalid id"
    );
    ensure!(
        !db.prepare(&format!("SELECT 1 FROM {table} WHERE id=?"))?
            .exists([&id])?,
        "duplicate id"
    );
    Ok(id)
}

/// A rank after every sibling matching `scope`.
fn last_rank(
    db: &Connection,
    table: &str,
    scope: &str,
    args: impl rusqlite::Params,
) -> Result<String> {
    let max: Option<String> = db.query_row(
        &format!("SELECT max(rank) FROM {table} WHERE {scope}"),
        args,
        |r| r.get(0),
    )?;
    rank::between(max.as_deref(), None)
}

/// A rank right after `anchor`, or right before it, among siblings matching `scope`.
fn rank_beside(
    db: &Connection,
    table: &str,
    scope: &str,
    args: &[&dyn rusqlite::ToSql],
    anchor: &str,
    after: bool,
) -> Result<String> {
    let (pick, cmp) = if after { ("min", ">") } else { ("max", "<") };
    let neighbor: Option<String> = db.query_row(
        &format!("SELECT {pick}(rank) FROM {table} WHERE ({scope}) AND rank{cmp}?"),
        rusqlite::params_from_iter(
            args.iter()
                .copied()
                .chain([&anchor as &dyn rusqlite::ToSql]),
        ),
        |r| r.get(0),
    )?;
    if after {
        rank::between(Some(anchor), neighbor.as_deref())
    } else {
        rank::between(neighbor.as_deref(), Some(anchor))
    }
}

/// Replaces the tags of a record in a `<owner>_tags` join table.
fn set_tags(db: &Connection, owner: &str, id: &str, tags: &[String]) -> Result<()> {
    db.execute(
        &format!("DELETE FROM {owner}_tags WHERE {owner}_id=?"),
        [id],
    )?;
    let mut add = db.prepare_cached(&format!("INSERT OR IGNORE INTO {owner}_tags VALUES(?,?)"))?;
    for tag in tags {
        ensure!(
            db.prepare_cached("SELECT 1 FROM tags WHERE id=?")?
                .exists([tag])?,
            "unknown tag {tag}"
        );
        add.execute([id, tag])?;
    }
    Ok(())
}
fn tags_of(db: &Connection, owner: &str, id: &str) -> Result<Vec<String>> {
    Ok(db
        .prepare_cached(&format!(
            "SELECT tag_id FROM {owner}_tags WHERE {owner}_id=? ORDER BY tag_id"
        ))?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?)
}

// Only compile-time table names and query fragments go into SQL. Bind all input.
trait Resource: Serialize + Sized {
    type Patch: DeserializeOwned;
    const TABLE: &'static str;
    const EVENT: &'static str;
    fn id(&self) -> &str;
    fn read(row: &Row<'_>) -> Result<Self>;
    /// Loads what lives in other tables.
    fn hydrate(&mut self, _db: &Connection) -> Result<()> {
        Ok(())
    }
    /// Validates and upserts the record with its related rows.
    fn save(&self, db: &Connection) -> Result<()>;
    /// The record after `patch`; `clock` is the zone of whoever is changing it.
    fn apply(
        db: &Connection,
        events: &mut Vec<V>,
        clock: &Clock,
        previous: Option<Self>,
        patch: Self::Patch,
    ) -> Result<Self>;
    fn deleting(&self, _db: &Connection, _events: &mut Vec<V>) -> Result<()> {
        Ok(())
    }
    fn emit(&self, events: &mut Vec<V>, action: &str) {
        events.push(json!({"type":Self::EVENT,"action":action,(Self::EVENT):self}))
    }
}
fn select<R: Resource>(
    db: &Connection,
    clause: &str,
    args: impl rusqlite::Params,
) -> Result<Vec<R>> {
    let mut stmt = db.prepare_cached(&format!("SELECT * FROM {} {clause}", R::TABLE))?;
    let mut rows = stmt.query(args)?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let mut item = R::read(row)?;
        item.hydrate(db)?;
        out.push(item)
    }
    Ok(out)
}
fn find<R: Resource>(db: &Connection, id: &str) -> Result<R> {
    select(db, "WHERE id=?", [id])?
        .pop()
        .with_context(|| format!("no {} {id}", R::EVENT))
}
/// Creates (no id) or updates a record in its own transaction.
fn save<R: Resource>(store: &Store, clock: &Clock, id: Option<&str>, p: R::Patch) -> Result<R> {
    store.transaction(|db, events| write::<R>(db, events, clock, id, p))
}
fn write<R: Resource>(
    db: &Connection,
    events: &mut Vec<V>,
    clock: &Clock,
    id: Option<&str>,
    p: R::Patch,
) -> Result<R> {
    let previous = id.map(|id| find(db, id)).transpose()?;
    let mut item = R::apply(db, events, clock, previous, p)?;
    item.save(db)?;
    item.hydrate(db)?;
    item.emit(events, if id.is_some() { "updated" } else { "created" });
    Ok(item)
}
fn delete<R: Resource>(store: &Store, id: &str) -> Result<R> {
    store.transaction(|db, events| remove::<R>(db, events, id))
}
fn remove<R: Resource>(db: &Connection, events: &mut Vec<V>, id: &str) -> Result<R> {
    let item = find::<R>(db, id)?;
    item.deleting(db, events)?;
    db.execute(&format!("DELETE FROM {} WHERE id=?", R::TABLE), [item.id()])?;
    item.emit(events, "deleted");
    Ok(item)
}

/// Schema upgrades in order: entry `i` takes a database from version `i + 1`
/// to `i + 2`. `schema.sql` is always the latest version.
const MIGRATIONS: &[&str] = &[
    include_str!("migrations/2.sql"),
    include_str!("migrations/3.sql"),
    include_str!("migrations/4.sql"),
    include_str!("migrations/5.sql"),
];

/// Creates the planning schema in a new database, or upgrades an existing one;
/// `user_version` holds the version. Foreign keys are off meanwhile, so a
/// migration can rebuild a table others refer to, and checked before commit.
pub fn initialize(db: &mut Connection) -> Result<()> {
    db.pragma_update(None, "foreign_keys", false)?;
    let result = migrate(db);
    db.pragma_update(None, "foreign_keys", true)?;
    result
}

fn migrate(db: &mut Connection) -> Result<()> {
    let tx = db.transaction()?;
    let version: u32 = tx.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    let latest = MIGRATIONS.len() as u32 + 1;
    ensure!(
        version <= latest,
        "database version {version} is newer than this build"
    );
    if version == 0 {
        tx.execute_batch(include_str!("schema.sql"))?;
        calendars::create_default(&tx)?;
    } else {
        for migration in &MIGRATIONS[version as usize - 1..] {
            tx.execute_batch(migration)?;
        }
    }
    ensure!(
        !tx.prepare("PRAGMA foreign_key_check")?.exists([])?,
        "the upgrade left broken references"
    );
    tx.pragma_update(None, "user_version", latest)?;
    tx.commit()?;
    Ok(())
}
