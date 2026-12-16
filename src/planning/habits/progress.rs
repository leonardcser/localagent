use super::*;
use chrono::{Datelike, Duration, Weekday};

const DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];

/// Everything streaks and targets are computed from.
pub(in crate::planning) struct Tracker {
    pub habits: Vec<Habit>,
    pub target: u32,
    pub days_off: Vec<DayOff>,
}
impl Tracker {
    pub fn load(db: &Connection) -> Result<Self> {
        Ok(Self {
            habits: list(db)?,
            target: target(db)?,
            days_off: days_off(db)?,
        })
    }
    pub fn off(&self, h: &Habit, day: &str) -> bool {
        self.days_off.iter().any(|d| d.covers(&h.id, day))
    }
    /// The record of a day the habit is due, or None when it is not.
    pub fn day(&self, h: &Habit, date: NaiveDate) -> Option<Day> {
        let day = date.to_string();
        if day < h.start_on
            || h.archived_by(&day)
            || (h.weekly_goal == 0
                && h.every == 0
                && h.weekdays & (1 << date.weekday().num_days_from_monday()) == 0)
            || self.off(h, &day)
            || resting(h, date)
        {
            return None;
        }
        Some(h.days.get(&day).cloned().unwrap_or(Day {
            amount: h.negative.into(),
            goal: h.amount_goal,
            ..Default::default()
        }))
    }
    pub fn done(&self, h: &Habit, date: NaiveDate) -> Option<bool> {
        self.day(h, date).map(|e| e.met())
    }
    /// Due and still to do: neither met nor let go for the day.
    pub fn open(&self, h: &Habit, date: NaiveDate) -> bool {
        self.day(h, date).is_some_and(|e| !h.settled(&e))
    }
    /// Days done this week through `date`, and whether a day of it was off.
    pub fn week(&self, h: &Habit, date: NaiveDate) -> (u8, bool) {
        let mut n = 0;
        let mut off = false;
        for offset in 0..=date.weekday().num_days_from_monday() {
            let day = date - Duration::days(offset.into());
            n += u8::from(self.done(h, day) == Some(true));
            off |= self.off(h, &day.to_string());
        }
        (n, off)
    }
    /// Met periods back from `through`, forgiving single misses: two missed
    /// periods in a row end the streak, and any slip ends a habit to quit. Also whether the latest one was missed.
    /// An open current period neither counts nor breaks it; a day let go is a
    /// miss right away. Days off are passed over.
    pub fn streak(&self, h: &Habit, through: NaiveDate) -> Result<(u32, bool)> {
        let through = match &h.end_on {
            Some(end) => through.min(time::day(end)?.pred_opt().context("invalid archive day")?),
            None => through,
        };
        let start = time::day(&h.start_on)?;
        let (mut n, mut missed, mut fragile, mut newest) = (0, false, false, true);
        let mut date = through;
        while date >= start {
            let met = if h.weekly_goal > 0 {
                let (count, off) = self.week(h, date);
                let open = date == through && !(h.negative && date.weekday() == Weekday::Sun);
                let met = count >= h.weekly_goal;
                date -= Duration::days(date.weekday().number_from_monday().into());
                if !met && (off || open) {
                    continue;
                }
                met
            } else {
                let day = self.day(h, date);
                let today = date == through;
                date -= Duration::days(1);
                match day {
                    Some(e) if today && !h.negative && !h.settled(&e) => continue,
                    Some(e) => e.met(),
                    None => continue,
                }
            };
            if met {
                n += 1;
            } else if missed || h.quit {
                break;
            }
            if newest {
                fragile = !met;
                newest = false;
            }
            missed = !met;
        }
        Ok((n, fragile && n > 0))
    }
}

/// Between two times of a habit repeated every few days: done fewer than
/// `every` days before `date`.
fn resting(h: &Habit, date: NaiveDate) -> bool {
    h.every > 0
        && h.days
            .range(..date.to_string())
            .rev()
            .find(|(_, e)| e.met())
            .and_then(|(d, _)| time::day(d).ok())
            .is_some_and(|last| (date - last).num_days() < i64::from(h.every))
}

/// Habits one small step from finishing today's target or this week's goal.
pub fn opportunities(db: &Connection, today: NaiveDate) -> Result<Vec<String>> {
    let tr = Tracker::load(db)?;
    let (mut daily, mut weekly) = (vec![], vec![]);
    let (mut done, mut due) = (0, 0);
    for h in &tr.habits {
        let Some(e) = tr.day(h, today) else {
            continue;
        };
        if e.missed != 0 {
            continue;
        }
        if h.weekly_goal > 0 {
            if !h.negative
                && e.amount < e.goal
                && today.weekday() == Weekday::Sun
                && tr.week(h, today).0 + 1 == h.weekly_goal
            {
                weekly.push(h.title.clone());
            }
        } else {
            due += 1;
            if e.met() {
                done += 1;
            } else if !h.negative && e.amount.saturating_add(h.amount_step) >= e.goal {
                daily.push(h.title.clone());
            }
        }
    }
    if done * 100 < tr.target * due && (done + 1) * 100 >= tr.target * due {
        weekly.extend(daily);
    }
    Ok(weekly)
}

/// One check-in: exactly one of `done`, `amount`, `delta` or `miss`, for one
/// time of day (`slot`) or all of them.
#[derive(Default)]
pub(in crate::planning) struct Check {
    pub done: Option<bool>,
    pub amount: Option<i64>,
    pub delta: Option<i64>,
    pub miss: Option<bool>,
    pub slot: Option<usize>,
}

pub(in crate::planning) fn check(s: &Store, id: &str, date: NaiveDate, c: Check) -> Result<V> {
    s.transaction(|db, e| {
        let tr = Tracker::load(db)?;
        let h = tr
            .habits
            .iter()
            .find(|h| h.id == id)
            .context("unknown habit id")?;
        let mut day = tr.day(h, date).context("not due that day, or a day off")?;
        let all = h.all_slots();
        let slots = match c.slot {
            Some(i) => {
                ensure!(i < h.slots.len(), "no such time of day");
                1 << i
            }
            None => all,
        };
        let several = h.slots.len() > 1;
        match (c.done, c.amount, c.delta, c.miss) {
            (None, None, None, Some(miss)) => {
                ensure!(!h.negative, "log a slip with done:false instead");
                let open = if several {
                    !day.checked
                } else if day.met() {
                    0
                } else {
                    all
                };
                if miss {
                    day.missed |= slots & open;
                } else {
                    day.missed &= !slots;
                }
            }
            (Some(_), None, None, None) if h.rating => bail!("rate with amount"),
            (Some(done), None, None, None) if several => {
                if done {
                    day.checked |= slots;
                } else {
                    day.checked &= !slots;
                }
                day.missed &= !day.checked;
                day.amount = day.checked.count_ones();
            }
            (_, _, _, None) if several => bail!("check times of day with done and slot"),
            (Some(done), None, None, None) => day.amount = if done { day.goal } else { 0 },
            (None, Some(n), None, None) => {
                day.amount = u32::try_from(n).context("invalid amount")?;
            }
            (None, None, Some(delta), None) => {
                ensure!(
                    !h.negative && !h.rating && day.goal > 1 && delta != 0,
                    "invalid increment"
                );
                day.amount = u32::try_from(i64::from(day.amount) + delta)
                    .ok()
                    .filter(|n| *n <= 1_000_000)
                    .context("invalid amount")?;
            }
            _ => bail!("provide exactly one of done, amount, delta or miss"),
        }
        // Doing it after all takes back letting it go.
        if !several && day.amount > 0 && c.miss.is_none() {
            day.missed = 0;
        }
        put_day(db, h, &date.to_string(), &day)?;
        e.push(json!({"type":"habits"}));
        Ok(json!(day))
    })
}
/// How often each time of day was done over the days a habit was due.
fn slot_rates(h: &Habit, history: &BTreeMap<String, Day>) -> V {
    let due = history.len().max(1) as u32;
    json!(
        h.slots
            .iter()
            .enumerate()
            .map(|(i, slot)| {
                let done = history
                    .values()
                    .filter(|e| e.checked & (1 << i) != 0)
                    .count() as u32;
                json!({"label":slot.label,"percent":100 * done / due})
            })
            .collect::<Vec<_>>()
    )
}
/// Habits in routine order on `day` with streaks and the last `days` days;
/// one habit with `id`, archived ones too with `archived`.
pub(in crate::planning) fn report(
    s: &Store,
    id: Option<&str>,
    day: NaiveDate,
    days: i64,
    archived: bool,
) -> Result<V> {
    ensure!((1..=366).contains(&days), "days must be 1-366");
    let tr = s.transaction(|db, _| Tracker::load(db))?;
    let (mut done, mut due) = (0u32, 0u32);
    let mut rows = vec![];
    for h in &tr.habits {
        let status = tr.done(h, day);
        if h.weekly_goal == 0
            && let Some(hit) = status
        {
            due += 1;
            done += u32::from(hit);
        }
        if let Some(id) = id {
            if id != h.id {
                continue;
            }
        } else if !archived && h.archived_by(&day.to_string()) {
            continue;
        }
        let mut history = BTreeMap::new();
        for offset in 0..days {
            let d = day - Duration::days(offset);
            if let Some(entry) = tr.day(h, d) {
                history.insert(d.to_string(), entry);
            }
        }
        let (streak, missed_last) = tr.streak(h, day)?;
        let mut row = json!({"habit":h,"scheduled":status.is_some(),"done":status.unwrap_or(false),"streak":streak,"missedLast":missed_last});
        if h.slots.len() > 1 {
            row["slotRates"] = slot_rates(h, &history);
        }
        row["habit"]["days"] = json!(history);
        if h.weekly_goal > 0 {
            row["weekCount"] = json!(tr.week(h, day).0);
        }
        if h.every == 0 {
            row["weekdays"] = json!(
                DAYS.iter()
                    .enumerate()
                    .filter_map(|(i, d)| (h.weekdays & (1 << i) != 0).then_some(d))
                    .collect::<Vec<_>>()
            );
        }
        rows.push(row);
    }
    ensure!(id.is_none() || !rows.is_empty(), "unknown habit id");
    let mut out = json!({"day":day.to_string(),"habits":rows,"target":tr.target,"dailyDone":done,"dailyDue":due,"daysOff":tr.days_off});
    if let Some(percent) = (100 * done).checked_div(due) {
        out["dailyPercent"] = json!(percent);
        out["targetReached"] = json!(100 * done >= tr.target * due);
    }
    Ok(out)
}

/// The weekday mask of names such as `["Mon", "Wed"]`.
pub(in crate::planning) fn weekday_mask(names: &[String]) -> Result<u8> {
    ensure!(!names.is_empty(), "choose at least one weekday");
    names.iter().try_fold(0u8, |mask, name| {
        let i = DAYS
            .iter()
            .position(|d| d.eq_ignore_ascii_case(name.trim()))
            .context("expected Mon through Sun")?;
        Ok(mask | 1 << i)
    })
}
