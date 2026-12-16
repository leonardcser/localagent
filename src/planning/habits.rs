//! Habits: routines with a daily or weekly goal, done at one or more times of
//! day. Days off excuse days for one habit or all of them.

use super::*;
use chrono::NaiveDate;
use std::collections::BTreeMap;

mod progress;
pub use progress::opportunities;
pub(super) use progress::{Check, Tracker, check, report, weekday_mask};

/// A rated habit scores each day from 1 to this.
pub(super) const RATING_SCALE: u32 = 5;
/// The most times a day a habit can be done at set points of the routine.
const MAX_SLOTS: usize = 6;

/// A day's record. A habit done at several times of day sets one `checked`
/// bit per time done and counts them in `amount`. A `missed` bit marks a time
/// let go for the day: a miss decided early, no longer open.
#[derive(Clone, Default, Debug, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Day {
    pub amount: u32,
    pub goal: u32,
    #[serde(skip_serializing_if = "is_zero")]
    pub checked: u8,
    #[serde(skip_serializing_if = "is_zero")]
    pub missed: u8,
}
fn is_zero(n: &u8) -> bool {
    *n == 0
}
impl Day {
    pub fn met(&self) -> bool {
        self.amount >= self.goal
    }
}

/// A place in the daily routine. A habit done several times a day has one per
/// time; `rank` orders all habits' slots in one routine.
#[derive(Clone, Debug, Serialize)]
pub(super) struct Slot {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub rank: String,
    /// Done together with the other slots of this stack, one after the other.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stack: Option<String>,
}
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct SlotPatch {
    pub label: Option<String>,
    pub rank: Option<String>,
    /// Kept when absent, like the rank.
    pub stack: Field<Option<String>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Habit {
    pub id: String,
    pub title: String,
    pub negative: bool,
    /// A habit to quit: any slip ends the streak.
    pub quit: bool,
    pub start_on: String,
    /// Archived from this day on.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_on: Option<String>,
    /// Days a week it is done, any days; `weekdays` are then the planned ones.
    pub weekly_goal: u8,
    pub weekdays: u8,
    /// Due this many days after it was last done, and until it is done again.
    pub every: u16,
    pub icon: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hue: Option<u16>,
    pub amount_goal: u32,
    pub amount_step: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    pub slots: Vec<Slot>,
    /// Rated 1 to `RATING_SCALE` each day; `amount_goal` is the bar for a good day.
    pub rating: bool,
    /// A count goal is shown as a ring of segments rather than a counter.
    pub segmented: bool,
    /// The goal it supports.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub goal_id: Option<String>,
    pub days: BTreeMap<String, Day>,
    pub created_at: i64,
    pub updated_at: i64,
}
impl Habit {
    /// What was recorded on `day` (a rating, count or check), 0 when nothing.
    pub fn amount_on(&self, day: &str) -> u32 {
        self.days.get(day).map_or(0, |e| e.amount)
    }
    /// Each time of day as a bit.
    pub fn all_slots(&self) -> u8 {
        ((1u16 << self.slots.len()) - 1) as u8
    }
    pub fn archived_by(&self, day: &str) -> bool {
        self.end_on.as_deref().is_some_and(|end| end <= day)
    }
    /// Met, or every time of day done or let go: nothing left to do today.
    pub fn settled(&self, e: &Day) -> bool {
        let done = if self.slots.len() > 1 {
            e.checked
        } else {
            u8::from(e.met())
        };
        e.met() || (done | e.missed) == self.all_slots()
    }
    /// Checks a day's record against the habit before it is stored.
    fn validate(&self, e: &Day) -> Result<()> {
        let all = self.all_slots();
        ensure!(
            e.amount <= 1_000_000
                && (!self.negative || e.amount <= 1)
                && (!self.rating || e.amount <= RATING_SCALE),
            "invalid amount"
        );
        ensure!(
            e.missed & !all == 0 && (!self.negative || e.missed == 0),
            "invalid missed times"
        );
        if self.slots.len() > 1 {
            ensure!(
                e.checked & !all == 0
                    && e.checked & e.missed == 0
                    && e.amount == e.checked.count_ones(),
                "checked times must match the amount"
            );
        } else {
            ensure!(
                e.checked == 0,
                "only habits done at several times are checked by time"
            );
        }
        Ok(())
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct HabitPatch {
    pub id: Option<String>,
    pub title: Field<String>,
    pub negative: Field<bool>,
    pub quit: Field<bool>,
    pub start_on: Field<String>,
    pub end_on: Field<Option<String>>,
    pub weekly_goal: Field<u8>,
    pub weekdays: Field<u8>,
    pub every: Field<u16>,
    pub icon: Field<String>,
    pub hue: Field<Option<u16>>,
    pub amount_goal: Field<u32>,
    pub amount_step: Field<u32>,
    pub unit: Field<Option<String>>,
    pub slots: Field<Vec<SlotPatch>>,
    pub rating: Field<bool>,
    pub segmented: Field<bool>,
    pub goal_id: Field<Option<String>>,
    /// Restoring an archived habit: the days in between become a day off.
    pub restore_on: Option<String>,
}

impl Resource for Habit {
    type Patch = HabitPatch;
    const TABLE: &'static str = "habits";
    const EVENT: &'static str = "habits";
    fn emit(&self, events: &mut Vec<V>, _: &str) {
        events.push(json!({"type":"habits"}))
    }
    fn id(&self) -> &str {
        &self.id
    }
    fn read(r: &Row<'_>) -> Result<Self> {
        Ok(Self {
            id: r.get("id")?,
            title: r.get("title")?,
            negative: r.get("negative")?,
            quit: r.get("quit")?,
            start_on: r.get("start_on")?,
            end_on: r.get("end_on")?,
            weekly_goal: r.get("weekly_goal")?,
            weekdays: r.get("weekdays")?,
            every: r.get("every")?,
            icon: r.get("icon")?,
            hue: r.get("hue")?,
            amount_goal: r.get("amount_goal")?,
            amount_step: r.get("amount_step")?,
            unit: r.get("unit")?,
            slots: vec![],
            rating: r.get("rating")?,
            segmented: r.get("segmented")?,
            goal_id: r.get("goal_id")?,
            days: BTreeMap::new(),
            created_at: r.get("created_at")?,
            updated_at: r.get("updated_at")?,
        })
    }
    fn hydrate(&mut self, db: &Connection) -> Result<()> {
        self.slots = db
            // A stack of one is no stack: what was stacked with it is gone.
            .prepare_cached(
                "SELECT label,rank,
                    iif((SELECT count(*) FROM habit_slots o WHERE o.stack=s.stack)>1,stack,NULL)
                 FROM habit_slots s WHERE habit_id=? ORDER BY slot",
            )?
            .query_map([&self.id], |r| {
                Ok(Slot {
                    label: r.get(0)?,
                    rank: r.get(1)?,
                    stack: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        self.days = db
            .prepare_cached(
                "SELECT day,amount,goal,checked,missed FROM habit_days WHERE habit_id=?",
            )?
            .query_map([&self.id], |r| {
                Ok((
                    r.get(0)?,
                    Day {
                        amount: r.get(1)?,
                        goal: r.get(2)?,
                        checked: r.get(3)?,
                        missed: r.get(4)?,
                    },
                ))
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(())
    }
    fn save(&self, db: &Connection) -> Result<()> {
        ensure!(!self.title.trim().is_empty(), "title required");
        ensure!(self.negative || !self.quit, "only a habit to avoid is quit");
        time::day(&self.start_on)?;
        ensure!(
            (1..=1_000_000).contains(&self.amount_goal)
                && (!self.negative || self.amount_goal == 1),
            "invalid amount goal"
        );
        ensure!(
            (1..=self.amount_goal).contains(&self.amount_step),
            "the step is 1 to the goal"
        );
        ensure!(
            !self.rating
                || (!self.negative
                    && (1..=RATING_SCALE).contains(&self.amount_goal)
                    && self.amount_step == 1),
            "a rating needs a good-day bar from 1 to {RATING_SCALE}"
        );
        if let Some(end) = &self.end_on {
            time::day(end)?;
            ensure!(*end >= self.start_on, "invalid archive day");
        }
        ensure!(
            self.weekdays < 128
                && self.weekly_goal <= 7
                && (self.weekdays > 0 || self.weekly_goal > 0),
            "choose weekdays or a weekly goal"
        );
        ensure!(
            self.every == 0
                || ((2..=365).contains(&self.every) && self.weekly_goal == 0 && !self.negative),
            "a habit to build repeats every 2 to 365 days, without a weekly goal"
        );
        ensure!(
            super::ICONS.contains(&self.icon.as_str()),
            "unknown icon {}",
            self.icon
        );
        ensure!(self.hue.is_none_or(|h| h < 360), "invalid hue");
        let n = self.slots.len();
        ensure!(
            (1..=MAX_SLOTS).contains(&n)
                && self
                    .slots
                    .iter()
                    .all(|s| s.label.as_ref().is_none_or(|l| l.chars().count() <= 40)),
            "a habit takes 1 to {MAX_SLOTS} times a day, labels up to 40 characters"
        );
        ensure!(
            n == 1
                || (self.amount_goal as usize == n
                    && self.amount_step == 1
                    && !self.negative
                    && !self.rating
                    && self.weekly_goal == 0),
            "only a daily check-off habit can have several times a day"
        );
        db.execute(
            "INSERT INTO habits(id,title,negative,quit,start_on,end_on,weekly_goal,weekdays,every,icon,hue,
                amount_goal,amount_step,unit,rating,segmented,goal_id,created_at,updated_at)
             VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET
                title=excluded.title, negative=excluded.negative, quit=excluded.quit,
                start_on=excluded.start_on,
                end_on=excluded.end_on, weekly_goal=excluded.weekly_goal, weekdays=excluded.weekdays,
                every=excluded.every,
                icon=excluded.icon, hue=excluded.hue, amount_goal=excluded.amount_goal,
                amount_step=excluded.amount_step, unit=excluded.unit, rating=excluded.rating,
                segmented=excluded.segmented, goal_id=excluded.goal_id,
                updated_at=excluded.updated_at",
            params![
                self.id,
                self.title.trim(),
                self.negative,
                self.quit,
                self.start_on,
                self.end_on,
                self.weekly_goal,
                self.weekdays,
                self.every,
                self.icon,
                self.hue,
                self.amount_goal,
                self.amount_step,
                self.unit,
                self.rating,
                self.segmented,
                self.goal_id,
                self.created_at,
                self.updated_at
            ],
        )?;
        db.execute("DELETE FROM habit_slots WHERE habit_id=?", [&self.id])?;
        let mut add = db.prepare_cached(
            "INSERT INTO habit_slots(habit_id,slot,label,rank,stack) VALUES(?,?,?,?,?)",
        )?;
        for (i, s) in self.slots.iter().enumerate() {
            rank::validate(&s.rank)?;
            add.execute(params![self.id, i as i64, s.label, s.rank, s.stack])
                .map_err(|e| tags::unique(e, "another time of day already has this rank"))?;
        }
        Ok(())
    }
    fn apply(
        db: &Connection,
        events: &mut Vec<V>,
        clock: &Clock,
        prev: Option<Self>,
        p: HabitPatch,
    ) -> Result<Self> {
        let ms = now();
        let created = prev.is_none();
        let mut h = match prev {
            Some(h) => h,
            None => Self {
                id: new_id(db, "habits", p.id)?,
                title: String::new(),
                negative: false,
                quit: false,
                start_on: clock.today()?.to_string(),
                end_on: None,
                weekly_goal: 0,
                weekdays: 127,
                every: 0,
                icon: "target".into(),
                hue: None,
                amount_goal: 1,
                amount_step: 1,
                unit: None,
                slots: vec![],
                rating: false,
                segmented: false,
                goal_id: None,
                days: BTreeMap::new(),
                created_at: ms,
                updated_at: ms,
            },
        };
        let archived = h.end_on.clone();
        p.title.apply(&mut h.title);
        // A new habit to avoid is one to quit unless it says otherwise.
        if created && !p.quit.is_set() {
            h.quit = matches!(p.negative, Field::Set(true));
        }
        p.negative.apply(&mut h.negative);
        p.quit.apply(&mut h.quit);
        p.start_on.apply(&mut h.start_on);
        p.end_on.text(&mut h.end_on);
        p.weekly_goal.apply(&mut h.weekly_goal);
        p.weekdays.apply(&mut h.weekdays);
        p.every.apply(&mut h.every);
        p.icon.apply(&mut h.icon);
        p.hue.apply(&mut h.hue);
        p.amount_goal.apply(&mut h.amount_goal);
        p.amount_step.apply(&mut h.amount_step);
        p.unit.text(&mut h.unit);
        p.rating.apply(&mut h.rating);
        p.segmented.apply(&mut h.segmented);
        p.goal_id.apply(&mut h.goal_id);
        let before = h.slots.len();
        // A new time of day goes last in the routine unless placed.
        let mut tail: Option<String> =
            db.query_row("SELECT max(rank) FROM habit_slots", [], |r| r.get(0))?;
        let mut last = || -> Result<String> {
            let r = rank::between(tail.as_deref(), None)?;
            tail = Some(r.clone());
            Ok(r)
        };
        if let Field::Set(slots) = p.slots {
            let old = std::mem::take(&mut h.slots);
            for (i, s) in slots.into_iter().enumerate() {
                let rank = match s.rank.or_else(|| old.get(i).map(|o| o.rank.clone())) {
                    Some(r) => r,
                    None => last()?,
                };
                let label = s
                    .label
                    .map(|l| l.trim().to_owned())
                    .filter(|l| !l.is_empty());
                let mut stack = old.get(i).and_then(|o| o.stack.clone());
                s.stack.apply(&mut stack);
                h.slots.push(Slot { label, rank, stack });
            }
        }
        if h.slots.is_empty() {
            h.slots.push(Slot {
                label: None,
                rank: last()?,
                stack: None,
            });
        }
        // Each time of day is one check toward the day's goal.
        if h.slots.len() > 1 {
            h.amount_goal = h.slots.len() as u32;
            h.amount_step = 1;
        } else if before > 1 {
            h.amount_goal = 1;
        }
        if h.amount_goal == 1 || h.rating {
            h.amount_step = 1;
        }
        if let (Some(archive), None) = (&archived, &h.end_on) {
            let restore = time::day(p.restore_on.as_deref().context("restoreOn required")?)?;
            let archive = time::day(archive)?;
            ensure!(restore >= archive, "invalid restore day");
            if restore > archive {
                take_day_off(db, events, clock, Some(&h.id), archive, Some(restore), None)?;
            }
        }
        h.updated_at = ms;
        Ok(h)
    }
    fn deleting(&self, db: &Connection, e: &mut Vec<V>) -> Result<()> {
        sessions::owner_deleted(db, e, Owner::Habit, &self.id)?;
        entries::owner_deleted(db, e, Owner::Habit, &self.id)
    }
}

/// Habits by where they first come in the routine.
const ORDER: &str = "ORDER BY (SELECT min(rank) FROM habit_slots WHERE habit_id=habits.id),rowid";

/// Days off for all habits (None) or one habit, in order.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DayOff {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub habit_id: Option<String>,
    pub start_on: String,
    /// The day habits resume; None until resumed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_on: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}
impl DayOff {
    pub fn covers(&self, habit: &str, day: &str) -> bool {
        self.habit_id.as_deref().is_none_or(|h| h == habit)
            && day >= self.start_on.as_str()
            && self.end_on.as_deref().is_none_or(|end| day < end)
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct DayOffPatch {
    pub id: Option<String>,
    pub habit_id: Option<String>,
    pub start_on: Field<String>,
    pub end_on: Field<Option<String>>,
    pub note: Field<Option<String>>,
}

impl Resource for DayOff {
    type Patch = DayOffPatch;
    const TABLE: &'static str = "days_off";
    const EVENT: &'static str = "habits";
    fn emit(&self, events: &mut Vec<V>, _: &str) {
        events.push(json!({"type":"habits"}))
    }
    fn id(&self) -> &str {
        &self.id
    }
    fn read(r: &Row<'_>) -> Result<Self> {
        Ok(Self {
            id: r.get("id")?,
            habit_id: r.get("habit_id")?,
            start_on: r.get("start_on")?,
            end_on: r.get("end_on")?,
            note: r.get("note")?,
            created_at: r.get("created_at")?,
            updated_at: r.get("updated_at")?,
        })
    }
    fn save(&self, db: &Connection) -> Result<()> {
        let start = time::day(&self.start_on)?;
        if let Some(end) = &self.end_on {
            ensure!(time::day(end)? > start, "a day off ends after it starts");
        }
        let overlap: bool = db
            .prepare(
                "SELECT 1 FROM days_off WHERE id<>?1 AND habit_id IS ?2
                   AND (end_on IS NULL OR end_on>?3) AND (?4 IS NULL OR start_on<?4)",
            )?
            .exists(params![self.id, self.habit_id, self.start_on, self.end_on])?;
        ensure!(!overlap, "overlapping days off");
        db.execute(
            "INSERT INTO days_off VALUES(?,?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET
                start_on=excluded.start_on, end_on=excluded.end_on, note=excluded.note,
                updated_at=excluded.updated_at",
            params![
                self.id,
                self.habit_id,
                self.start_on,
                self.end_on,
                self.note,
                self.created_at,
                self.updated_at
            ],
        )?;
        Ok(())
    }
    fn apply(
        db: &Connection,
        _: &mut Vec<V>,
        _: &Clock,
        prev: Option<Self>,
        p: DayOffPatch,
    ) -> Result<Self> {
        let ms = now();
        let mut d = match prev {
            Some(d) => {
                ensure!(
                    p.habit_id.is_none(),
                    "a day off cannot move to another habit"
                );
                d
            }
            None => {
                if let Some(h) = &p.habit_id {
                    find::<Habit>(db, h)?;
                }
                Self {
                    id: new_id(db, "days_off", p.id)?,
                    habit_id: p.habit_id,
                    start_on: String::new(),
                    end_on: None,
                    note: None,
                    created_at: ms,
                    updated_at: ms,
                }
            }
        };
        p.start_on.apply(&mut d.start_on);
        p.end_on.text(&mut d.end_on);
        p.note.text(&mut d.note);
        d.updated_at = ms;
        Ok(d)
    }
}

/// Places one time of day of a habit right before or after another habit's
/// in the daily routine.
pub(super) fn place(
    s: &Store,
    clock: &Clock,
    id: &str,
    slot: usize,
    anchor: &str,
    anchor_slot: usize,
    after: bool,
) -> Result<Habit> {
    s.transaction(|db, events| {
        let anchor = find_slot(db, anchor, anchor_slot)?.rank;
        let rank = rank_beside(db, "habit_slots", "1", &[], &anchor, after)?;
        edit_slot(db, events, clock, id, slot, |p| p.rank = Some(rank))
    })
}

/// Stacks one time of day of a habit onto another's, to be done together, or
/// takes it out of its stack without `onto`.
pub(super) fn stack(
    s: &Store,
    clock: &Clock,
    id: &str,
    slot: usize,
    onto: Option<(&str, usize)>,
) -> Result<Habit> {
    s.transaction(|db, events| {
        let key = match onto {
            Some(target) => {
                ensure!(target != (id, slot), "stack onto another time of day");
                let (other, other_slot) = target;
                match find_slot(db, other, other_slot)?.stack {
                    Some(key) => Some(key),
                    None => {
                        let key = uuid::Uuid::new_v4().simple().to_string()[..16].to_owned();
                        let set = Field::Set(Some(key.clone()));
                        edit_slot(db, events, clock, other, other_slot, |p| p.stack = set)?;
                        Some(key)
                    }
                }
            }
            None => None,
        };
        edit_slot(db, events, clock, id, slot, |p| p.stack = Field::Set(key))
    })
}

fn find_slot(db: &Connection, id: &str, slot: usize) -> Result<Slot> {
    let mut habit = find::<Habit>(db, id)?;
    ensure!(slot < habit.slots.len(), "no such time of day");
    Ok(habit.slots.swap_remove(slot))
}

/// Changes one time of day of a habit, keeping the others as they are.
fn edit_slot(
    db: &Connection,
    events: &mut Vec<V>,
    clock: &Clock,
    id: &str,
    slot: usize,
    edit: impl FnOnce(&mut SlotPatch),
) -> Result<Habit> {
    let habit = find::<Habit>(db, id)?;
    ensure!(slot < habit.slots.len(), "no such time of day");
    let mut slots: Vec<SlotPatch> = habit
        .slots
        .into_iter()
        .map(|s| SlotPatch {
            label: s.label,
            ..Default::default()
        })
        .collect();
    edit(&mut slots[slot]);
    let patch = HabitPatch {
        slots: Field::Set(slots),
        ..Default::default()
    };
    write::<Habit>(db, events, clock, Some(id), patch)
}

pub(super) fn days_off(db: &Connection) -> Result<Vec<DayOff>> {
    select(db, "ORDER BY start_on", [])
}

/// Excuses `[start, end)` (open-ended without `end`), merging with days off
/// it overlaps or touches.
pub(super) fn take_day_off(
    db: &Connection,
    events: &mut Vec<V>,
    clock: &Clock,
    habit: Option<&str>,
    start: NaiveDate,
    end: Option<NaiveDate>,
    note: Option<String>,
) -> Result<DayOff> {
    let (mut start, mut end) = (start.to_string(), end.map(|d| d.to_string()));
    let mut note = note;
    for d in select::<DayOff>(
        db,
        "WHERE habit_id IS ?1 AND (end_on IS NULL OR end_on>=?2) AND (?3 IS NULL OR start_on<=?3)",
        params![habit, start, end],
    )? {
        start = start.min(d.start_on.clone());
        end = match (end, d.end_on.clone()) {
            (Some(a), Some(b)) => Some(a.max(b)),
            _ => None,
        };
        note = note.or(d.note.clone());
        remove::<DayOff>(db, events, &d.id)?;
    }
    let patch = DayOffPatch {
        habit_id: habit.map(str::to_owned),
        start_on: Field::Set(start),
        end_on: Field::Set(end),
        note: Field::Set(note),
        ..Default::default()
    };
    write::<DayOff>(db, events, clock, None, patch)
}

/// Habits resume on `day`: a day off running then ends there, and one that
/// starts later is dropped.
pub(super) fn resume(
    db: &Connection,
    events: &mut Vec<V>,
    habit: Option<&str>,
    day: NaiveDate,
) -> Result<()> {
    let day = day.to_string();
    for mut d in select::<DayOff>(
        db,
        "WHERE habit_id IS ?1 AND (end_on IS NULL OR end_on>?2)",
        params![habit, day],
    )? {
        if d.start_on >= day {
            remove::<DayOff>(db, events, &d.id)?;
        } else {
            d.end_on = Some(day.clone());
            d.updated_at = now();
            d.save(db)?;
            d.emit(events, "updated");
        }
    }
    Ok(())
}

/// Stores a day's record, keeping the goal it was first logged under.
pub(super) fn put_day(db: &Connection, h: &Habit, day: &str, e: &Day) -> Result<()> {
    h.validate(e)?;
    if e.amount == u32::from(h.negative) && e.checked == 0 && e.missed == 0 {
        db.execute(
            "DELETE FROM habit_days WHERE habit_id=? AND day=?",
            params![h.id, day],
        )?;
    } else {
        db.execute(
            "INSERT INTO habit_days VALUES(?,?,?,?,?,?) ON CONFLICT(habit_id,day) DO UPDATE
             SET amount=excluded.amount, checked=excluded.checked, missed=excluded.missed",
            params![h.id, day, e.amount, e.goal, e.checked, e.missed],
        )?;
    }
    Ok(())
}

/// What a client records for a day; the goal stays the habit's.
#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct DayInput {
    pub amount: u32,
    pub checked: u8,
    pub missed: u8,
}
pub(super) fn record(s: &Store, id: &str, day: &str, d: DayInput) -> Result<V> {
    time::day(day)?;
    s.transaction(|db, e| {
        let h = find::<Habit>(db, id)?;
        let entry = Day {
            amount: d.amount,
            goal: h.days.get(day).map_or(h.amount_goal, |old| old.goal),
            checked: d.checked,
            missed: d.missed,
        };
        put_day(db, &h, day, &entry)?;
        e.push(json!({"type":"habits"}));
        Ok(json!(entry))
    })
}
pub(super) fn set_target(s: &Store, target: u8) -> Result<V> {
    ensure!((1..=100).contains(&target), "invalid target");
    s.transaction(|db, e| {
        crate::store::put(db, "settings", "target", &json!(target))?;
        e.push(json!({"type":"habits"}));
        Ok(json!({"target":target}))
    })
}
pub(super) fn target(db: &Connection) -> Result<u32> {
    Ok(crate::store::get(db, "settings", "target")?
        .map(serde_json::from_value)
        .transpose()?
        .unwrap_or(80))
}

pub(super) fn list(db: &Connection) -> Result<Vec<Habit>> {
    select(db, ORDER, [])
}

pub(super) fn overview(s: &Store) -> Result<V> {
    s.transaction(|db, _| {
        Ok(json!({
            "habits": list(db)?,
            "daysOff": days_off(db)?,
            "target": target(db)?,
            "evening": super::Evening::load(db)?,
        }))
    })
}
