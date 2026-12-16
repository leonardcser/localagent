//! Local time. Moments are stored as UTC milliseconds and days as
//! `YYYY-MM-DD`; a `Clock` turns between them in one time zone, by default
//! the server's.
//!
//! Two kinds of day: the calendar date of a moment, and the day it counts
//! for. The day ends at a set time after midnight, so a late night still
//! counts for the evening before: habits, focus and done tasks follow it,
//! while the calendar and time tracking keep to dates.

use crate::store::Store;
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, FixedOffset, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;
use rusqlite::Connection;
use serde_json::{Value as V, json};

#[derive(Clone, Copy, Default)]
pub struct Clock {
    zone: Option<Tz>,
    /// Until then, it is still the day before.
    day_end: NaiveTime,
}

impl Clock {
    /// The zone named by an IANA id such as `Europe/Zurich`; empty is server
    /// time. Days end at midnight.
    pub fn new(zone: Option<&str>) -> Result<Self> {
        Ok(Self {
            zone: zone
                .filter(|s| !s.is_empty())
                .map(|s| s.parse::<Tz>().ok().context("invalid timezone"))
                .transpose()?,
            day_end: NaiveTime::MIN,
        })
    }
    /// A clock in `zone` whose days end when the user set.
    pub fn load(db: &Connection, zone: Option<&str>) -> Result<Self> {
        Ok(Self::new(zone)?.ending(day_end(db)?))
    }
    /// The same clock with days ending at `day_end`.
    pub fn ending(self, day_end: NaiveTime) -> Self {
        Self { day_end, ..self }
    }
    pub fn zone(&self) -> Option<Tz> {
        self.zone
    }
    pub fn day_end(&self) -> NaiveTime {
        self.day_end
    }
    pub fn at(&self, ms: i64) -> Result<DateTime<FixedOffset>> {
        let utc = DateTime::from_timestamp_millis(ms).context("invalid timestamp")?;
        Ok(match self.zone {
            Some(tz) => utc.with_timezone(&tz).fixed_offset(),
            None => utc.with_timezone(&Local).fixed_offset(),
        })
    }
    pub fn now(&self) -> Result<DateTime<FixedOffset>> {
        self.at(Utc::now().timestamp_millis())
    }
    /// The day now counts for.
    pub fn today(&self) -> Result<NaiveDate> {
        self.counted_day(Utc::now().timestamp_millis())
    }
    /// The calendar date now.
    pub fn date(&self) -> Result<NaiveDate> {
        Ok(self.now()?.date_naive())
    }
    /// The calendar date of a moment.
    pub fn day_of(&self, ms: i64) -> Result<NaiveDate> {
        Ok(self.at(ms)?.date_naive())
    }
    /// The day a moment counts for: before the day ends, the day before.
    pub fn counted_day(&self, ms: i64) -> Result<NaiveDate> {
        let t = self.at(ms)?;
        let date = t.date_naive();
        Ok(if t.time() < self.day_end {
            date.pred_opt().context("invalid day")?
        } else {
            date
        })
    }
    /// A local wall time in ms; a time skipped by DST resolves forward.
    pub fn local(&self, t: NaiveDateTime) -> Result<i64> {
        fn resolve<Z: TimeZone>(z: &Z, t: NaiveDateTime) -> Option<i64> {
            z.from_local_datetime(&t)
                .earliest()
                .or_else(|| {
                    z.from_local_datetime(&(t + chrono::Duration::hours(1)))
                        .earliest()
                })
                .map(|d| d.timestamp_millis())
        }
        match self.zone {
            Some(tz) => resolve(&tz, t),
            None => resolve(&Local, t),
        }
        .context("invalid local time")
    }
    /// The start of a local day.
    pub fn midnight(&self, day: NaiveDate) -> Result<i64> {
        self.local(day.and_time(NaiveTime::MIN))
    }
    /// RFC 3339 or a local `YYYY-MM-DDTHH:MM`, as ms. A local time DST skips
    /// or repeats is refused rather than guessed.
    pub fn moment(&self, value: &str) -> Result<i64> {
        if let Ok(d) = DateTime::parse_from_rfc3339(value) {
            return Ok(d.timestamp_millis());
        }
        let t = NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M")
            .or_else(|_| NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S"))
            .context("expected YYYY-MM-DD, YYYY-MM-DDTHH:MM or RFC 3339")?;
        match self.zone {
            Some(tz) => tz
                .from_local_datetime(&t)
                .single()
                .map(|d| d.timestamp_millis()),
            None => Local
                .from_local_datetime(&t)
                .single()
                .map(|d| d.timestamp_millis()),
        }
        .context("that local time is skipped or repeated by a clock change; use RFC 3339")
    }
    pub fn stamp(&self, ms: i64) -> Result<String> {
        Ok(self.at(ms)?.to_rfc3339())
    }
    /// The zone for recurrence rules.
    pub fn rrule(&self) -> rrule::Tz {
        self.zone.map_or(rrule::Tz::LOCAL, rrule::Tz::Tz)
    }
}

/// A `YYYY-MM-DD` day.
pub fn day(s: &str) -> Result<NaiveDate> {
    let d = s
        .parse::<NaiveDate>()
        .ok()
        .filter(|_| s.len() == 10)
        .context("expected YYYY-MM-DD")?;
    anyhow::ensure!(
        (1000..=9999).contains(&chrono::Datelike::year(&d)),
        "invalid day"
    );
    Ok(d)
}

/// When the day ends unless the user sets it.
pub const DEFAULT_DAY_END: NaiveTime = NaiveTime::from_hms_opt(4, 0, 0).unwrap();
/// The latest the day can end.
const LATEST_DAY_END: NaiveTime = NaiveTime::from_hms_opt(6, 0, 0).unwrap();

/// When the day ends.
pub fn day_end(db: &Connection) -> Result<NaiveTime> {
    match crate::store::get(db, "settings", "dayEnd")? {
        Some(v) => parse_day_end(v.as_str().context("invalid day end")?),
        None => Ok(DEFAULT_DAY_END),
    }
}

fn parse_day_end(at: &str) -> Result<NaiveTime> {
    let t = NaiveTime::parse_from_str(at, "%H:%M").context("the day end must be HH:MM")?;
    ensure!(t <= LATEST_DAY_END, "the day ends by 06:00");
    Ok(t)
}

/// The day end as the app reads it.
pub fn day_end_view(t: NaiveTime) -> V {
    json!({"dayEnd": t.format("%H:%M").to_string()})
}

pub fn set_day_end(s: &Store, at: &str) -> Result<V> {
    let t = parse_day_end(at)?;
    s.transaction(|db, events| {
        crate::store::put(
            db,
            "settings",
            "dayEnd",
            &json!(t.format("%H:%M").to_string()),
        )?;
        let view = day_end_view(t);
        events.push(json!({"type": "dayEnd", "dayEnd": view["dayEnd"]}));
        Ok(view)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_nights_count_for_the_day_before_until_the_day_ends() {
        let clock = Clock::new(Some("Europe/Zurich")).unwrap();
        let at = |s: &str| clock.moment(s).unwrap();
        let day = |s: &str| s.parse::<NaiveDate>().unwrap();
        let late = clock.ending(DEFAULT_DAY_END);
        assert_eq!(
            late.counted_day(at("2026-03-10T01:30")).unwrap(),
            day("2026-03-09")
        );
        assert_eq!(
            late.counted_day(at("2026-03-10T04:00")).unwrap(),
            day("2026-03-10")
        );
        assert_eq!(
            late.day_of(at("2026-03-10T01:30")).unwrap(),
            day("2026-03-10")
        );
        assert_eq!(
            clock.counted_day(at("2026-03-10T00:00")).unwrap(),
            day("2026-03-10")
        );
        assert!(parse_day_end("06:30").is_err());
        assert_eq!(
            parse_day_end("02:30").unwrap(),
            NaiveTime::from_hms_opt(2, 30, 0).unwrap()
        );
    }
}
