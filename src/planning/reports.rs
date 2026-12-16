//! Read-only views for the agent: the calendar around a range, and statistics
//! comparing periods.

use super::entries::{self, Entry, Filter, Occurrence};
use super::habits::Tracker;
use super::tasks::Status;
use super::*;
use chrono::{Datelike, Duration, NaiveDate, Timelike};
use std::collections::BTreeMap;

/// Occurrences in `[from, to)` with free gaps between busy times, overlaps,
/// and tasks planned or due in the range. Times are given in `clock`'s zone.
pub(super) fn agenda(db: &Connection, clock: &Clock, from: i64, to: i64, f: Filter) -> Result<V> {
    ensure!(from < to, "invalid range");
    let (list, occurrences) = entries::range(
        db,
        &Filter {
            start: Some(from),
            end: Some(to),
            ..f.clone()
        },
    )?;
    let by_id: BTreeMap<&str, &Entry> = list.iter().map(|e| (e.id.as_str(), e)).collect();
    let busy: Vec<&Occurrence> = occurrences
        .iter()
        .filter(|o| {
            let e = by_id[o.entry_id.as_str()];
            e.busy && e.status != entries::Status::Cancelled && o.start_on.is_none()
        })
        .collect();
    let mut free = vec![];
    let mut cursor = from;
    for o in &busy {
        if o.start > cursor {
            free.push(json!({"start":clock.stamp(cursor)?,"end":clock.stamp(o.start)?}));
        }
        cursor = cursor.max(o.end);
    }
    if cursor < to {
        free.push(json!({"start":clock.stamp(cursor)?,"end":clock.stamp(to)?}));
    }
    let mut rows = vec![];
    for o in &occurrences {
        let e = by_id[o.entry_id.as_str()];
        let mut row = json!({
            "id": e.id, "calendarId": e.calendar_id, "title": o.title,
            "status": e.status, "busy": e.busy,
        });
        if let (Some(a), Some(b)) = (&o.start_on, &o.end_on) {
            row["startDay"] = json!(a);
            row["endDay"] = json!(b);
        } else {
            row["start"] = json!(clock.stamp(o.start)?);
            row["end"] = json!(clock.stamp(o.end)?);
        }
        for (key, value) in [
            ("recurrenceId", json!(o.recurrence_id)),
            ("rrule", json!(e.rrule)),
            ("taskId", json!(e.task_id)),
            ("habitId", json!(e.habit_id)),
            ("projectId", json!(e.project_id)),
            ("location", json!(o.location)),
            ("notes", json!(o.notes)),
        ] {
            if !value.is_null() {
                row[key] = value;
            }
        }
        if o.start_on.is_none() && busy.iter().any(|b| std::ptr::eq(*b, o)) {
            let overlaps: Vec<_> = busy
                .iter()
                .filter(|b| !std::ptr::eq(**b, o) && b.start < o.end && b.end > o.start)
                .map(|b| &b.title)
                .collect();
            if !overlaps.is_empty() {
                row["overlaps"] = json!(overlaps);
            }
        }
        rows.push(row);
    }
    let (first, last) = (clock.day_of(from)?, clock.day_of(to - 1)?);
    let mut tasks = vec![];
    for t in open_tasks(db)? {
        let planned = t.planned(clock).filter(|d| (first..=last).contains(d));
        let deadline = t.deadline(clock).filter(|d| (first..=last).contains(d));
        if f.task_id.as_ref().is_some_and(|id| *id != t.id)
            || f.habit_id.is_some()
            || f.project_id.is_some()
        {
            continue;
        }
        if planned.is_some() || deadline.is_some() {
            tasks.push(json!({"id":t.id,"title":t.title,"status":t.status,"planned":planned.map(|d| d.to_string()),"deadline":deadline.map(|d| d.to_string())}));
        }
    }
    Ok(json!({"entries":rows,"tasks":tasks,"free":free}))
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Period {
    days: Option<usize>,
    end: Option<String>,
    daily: bool,
    hours: bool,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Day {
    day: String,
    completed: u32,
    /// Tasks done by the day they were planned for.
    kept: u32,
    /// Tasks planned for this day that were pushed back, done late or left open.
    broken: u32,
    /// The day's focus tasks, and those of them done by the day.
    focus: u32,
    focus_done: u32,
    habit_done: u32,
    habit_due: u32,
    scheduled_minutes: f64,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Hour {
    tasks: u32,
    scheduled_minutes: f64,
}

fn band(mut values: Vec<f64>, mean: f64) -> V {
    let mut result = json!({"mean":mean});
    if values.len() > 1 {
        values.sort_by(f64::total_cmp);
        for (key, q) in [("lower", 0.25), ("upper", 0.75)] {
            let pos = (values.len() - 1) as f64 * q;
            let i = pos as usize;
            result[key] = json!(values[i] + (values[i + 1] - values[i]) * pos.fract());
        }
    }
    result
}
fn rolling(days: &[Day]) -> V {
    let average = |values: Vec<f64>| {
        let mean = values.iter().sum::<f64>() / days.len() as f64;
        band(values, mean)
    };
    let mut out = json!({"completed":average(days.iter().map(|d|d.completed as f64).collect()),"scheduledMinutes":average(days.iter().map(|d|d.scheduled_minutes).collect())});
    let due = days.iter().map(|d| d.habit_due).sum::<u32>();
    if due > 0 {
        let rates = days
            .iter()
            .filter(|d| d.habit_due > 0)
            .map(|d| (100 * d.habit_done / d.habit_due) as f64)
            .collect();
        out["habitPercent"] = band(
            rates,
            100.0 * days.iter().map(|d| d.habit_done).sum::<u32>() as f64 / due as f64,
        );
    }
    out
}

/// A won day: something to win, the habit target reached and enough of the
/// day's focus tasks done. Neither needs to be perfect.
fn won(d: &Day, target: u32, focus_target: u32) -> bool {
    (d.habit_due > 0 || d.focus > 0)
        && d.habit_done * 100 >= d.habit_due * target
        && d.focus_done >= d.focus.min(focus_target)
}

/// What scheduled time was for.
#[derive(Clone, Copy)]
enum Kind {
    /// Work: a block for a task or project.
    Task,
    Habit,
    Event,
}

struct Snapshot<'a> {
    clock: &'a Clock,
    tasks: Vec<Task>,
    focus_target: u32,
    tracker: Tracker,
    /// Timed occurrences that were not cancelled.
    scheduled: Vec<(i64, i64, Kind)>,
}
impl Snapshot<'_> {
    fn summarize(
        &self,
        start: NaiveDate,
        days: usize,
        today: NaiveDate,
        hours: bool,
    ) -> Result<(V, Vec<Day>)> {
        let after = start + Duration::days(days as i64);
        let from = self.clock.midnight(start)?;
        let to = self.clock.midnight(after)?;
        let mut bars: Vec<_> = start
            .iter_days()
            .take(days)
            .map(|d| Day {
                day: d.to_string(),
                ..Default::default()
            })
            .collect();
        let mut heat = BTreeMap::<String, Hour>::new();
        let key = |t: chrono::DateTime<chrono::FixedOffset>| {
            format!("{} {:02}:00", t.weekday(), t.hour() / 2 * 2)
        };
        let index = |day: NaiveDate| {
            let i = (day - start).num_days();
            (0..days as i64).contains(&i).then_some(i as usize)
        };
        let (mut created, mut deadlines, mut deadlines_met) = (0, 0, 0);
        for task in &self.tasks {
            if (from..to).contains(&task.created_at) {
                created += 1;
            }
            for day in &task.postponed {
                if let Some(i) = day.parse().ok().and_then(index) {
                    bars[i].broken += 1;
                }
            }
            if task.status == Status::Cancelled {
                continue;
            }
            let done_on = match (task.status, task.closed_at) {
                (Status::Done, Some(ms)) => Some(self.clock.day_of(ms)?),
                _ => None,
            };
            for day in &task.focus {
                if let Ok(day) = time::day(day)
                    && let Some(i) = index(day)
                {
                    bars[i].focus += 1;
                    bars[i].focus_done += u32::from(done_on.is_some_and(|d| d <= day));
                }
            }
            let planned = task.planned(self.clock);
            let Some(ms) = task.closed_at.filter(|_| task.status == Status::Done) else {
                // Still open after its day: a commitment not kept.
                if let Some(i) = planned.filter(|d| *d < today).and_then(index) {
                    bars[i].broken += 1;
                }
                continue;
            };
            let at = self.clock.at(ms)?;
            let done = at.date_naive();
            if let Some(day) = planned
                && let Some(i) = index(day)
            {
                if done <= day {
                    bars[i].kept += 1;
                } else {
                    bars[i].broken += 1;
                }
            }
            if !(from..to).contains(&ms) {
                continue;
            }
            bars[(done - start).num_days() as usize].completed += 1;
            heat.entry(key(at)).or_default().tasks += 1;
            if let Some(deadline) = task.deadline(self.clock) {
                deadlines += 1;
                if done <= deadline {
                    deadlines_met += 1;
                }
            }
        }
        let mut rows = vec![];
        let mut weekly = 0;
        for h in &self.tracker.habits {
            let (mut done, mut due) = (0u32, 0u32);
            for (day, bar) in start.iter_days().zip(&mut bars) {
                if let Some(hit) = self.tracker.done(h, day) {
                    due += 1;
                    done += u32::from(hit);
                    if h.weekly_goal == 0 {
                        bar.habit_due += 1;
                        bar.habit_done += u32::from(hit);
                    }
                }
            }
            if due == 0 {
                continue;
            }
            let mut row = json!({"id":h.id,"title":h.title,"done":done});
            if h.weekly_goal > 0 {
                weekly += done;
                row["weeklyGoal"] = json!(h.weekly_goal);
            } else {
                row["due"] = json!(due);
            }
            rows.push(row);
        }
        let (mut event_min, mut task_min, mut habit_min, mut count) = (0.0, 0.0, 0.0, 0);
        for &(a, b, kind) in &self.scheduled {
            let mut cursor = from.max(a);
            let end = to.min(b);
            if cursor >= end {
                continue;
            }
            count += 1;
            let minutes = (end - cursor) as f64 / 60000.0;
            match kind {
                Kind::Task => task_min += minutes,
                Kind::Habit => habit_min += minutes,
                Kind::Event => event_min += minutes,
            }
            // Split at local hour boundaries, including short and long DST days.
            while cursor < end {
                let at = self.clock.at(cursor)?;
                let next = end.min(
                    cursor + 3_600_000
                        - at.naive_local()
                            .and_utc()
                            .timestamp_millis()
                            .rem_euclid(3_600_000),
                );
                let min = (next - cursor) as f64 / 60000.0;
                bars[(at.date_naive() - start).num_days() as usize].scheduled_minutes += min;
                heat.entry(key(at)).or_default().scheduled_minutes += min;
                cursor = next;
            }
        }
        let done = bars.iter().map(|b| b.habit_done).sum::<u32>();
        let due = bars.iter().map(|b| b.habit_due).sum::<u32>();
        let tracked: Vec<_> = bars.iter().filter(|b| b.habit_due > 0).collect();
        let minutes = event_min + task_min + habit_min;
        let kept = bars.iter().map(|b| b.kept).sum::<u32>();
        let broken = bars.iter().map(|b| b.broken).sum::<u32>();
        let target = self.tracker.target;
        let won = bars
            .iter()
            .filter(|b| won(b, target, self.focus_target))
            .count();
        let focus_days: Vec<_> = bars.iter().filter(|b| b.focus > 0).collect();
        let postponed = self
            .tasks
            .iter()
            .flat_map(|t| &t.postponed)
            .filter(|d| d.parse().ok().and_then(index).is_some())
            .count();
        let mut report = json!({
            "start": start.to_string(), "end": (after-Duration::days(1)).to_string(),
            "daysWon": won,
            "focus": {
                "days": focus_days.len(),
                "tasks": focus_days.iter().map(|b| b.focus).sum::<u32>(),
                "done": focus_days.iter().map(|b| b.focus_done).sum::<u32>(),
                "daysMet": focus_days.iter().filter(|b| b.focus_done >= b.focus.min(self.focus_target)).count()
            },
            "tasks": {
                "created": created,
                "completed": bars.iter().map(|b| b.completed).sum::<u32>(),
                "completionDays": bars.iter().filter(|b| b.completed > 0).count(),
                "kept": kept, "broken": broken, "keptPercent": (100*kept).checked_div(kept+broken),
                "postponed": postponed,
                "deadlines": deadlines, "deadlinesMet": deadlines_met
            },
            "habits": {
                "done": done, "due": due, "percent": (100*done).checked_div(due),
                "trackedDays": tracked.len(), "weeklyCheckIns": weekly, "rows": rows,
                "wins": tracked.iter().filter(|b| b.habit_done*100 >= b.habit_due*target).count(),
                "perfectDays": tracked.iter().filter(|b| b.habit_done == b.habit_due).count()
            },
            "scheduled": {
                "count": count, "minutes": minutes, "eventMinutes": event_min,
                "taskMinutes": task_min, "habitMinutes": habit_min
            }
        });
        if count > 0 {
            report["scheduled"]["averageMinutes"] = json!(minutes / count as f64);
        }
        if hours {
            report["hours"] = json!(heat);
        }
        Ok((report, bars))
    }
}

pub(super) fn statistics(s: &Store, clock: &Clock, today: NaiveDate, p: Period) -> Result<V> {
    let days = p.days.unwrap_or(7);
    ensure!((1..=366).contains(&days), "days must be 1-366");
    let end = p
        .end
        .as_deref()
        .map(time::day)
        .transpose()?
        .unwrap_or(today);
    ensure!(end <= today, "invalid end date");
    let start = end - Duration::days(days as i64 - 1);
    let prior = start - Duration::days(days as i64);
    let snapshot = s.transaction(|db, _| {
        let range = Filter {
            start: Some(clock.midnight(prior)?),
            end: Some(clock.midnight(end + Duration::days(1))?),
            ..Default::default()
        };
        let (list, occurrences) = entries::range(db, &range)?;
        let by_id: BTreeMap<&str, &Entry> = list.iter().map(|e| (e.id.as_str(), e)).collect();
        let scheduled = occurrences
            .iter()
            .filter_map(|o| {
                let e = by_id[o.entry_id.as_str()];
                let kind = match (&e.habit_id, &e.title) {
                    (Some(_), _) => Kind::Habit,
                    (_, Some(_)) => Kind::Event,
                    _ => Kind::Task,
                };
                (o.start_on.is_none() && e.status != entries::Status::Cancelled)
                    .then_some((o.start, o.end, kind))
            })
            .collect();
        Ok(Snapshot {
            clock,
            tasks: tasks::list(db)?,
            focus_target: u32::from(tasks::focus_target(db)?),
            tracker: Tracker::load(db)?,
            scheduled,
        })
    })?;
    let (mut previous, mut past) = snapshot.summarize(prior, days, today, p.hours)?;
    let (mut current, bars) = snapshot.summarize(start, days, today, p.hours)?;
    if p.daily {
        previous["daily"] = json!(past);
        current["daily"] = json!(bars);
        past.extend(bars);
        for i in 0..days {
            let end = days + i + 1;
            current["daily"][i]["rollingWeek"] = rolling(&past[end.saturating_sub(7)..end]);
        }
    }
    Ok(
        json!({"target":snapshot.tracker.target,"focusTarget":snapshot.focus_target,"previous":previous,"current":current}),
    )
}
