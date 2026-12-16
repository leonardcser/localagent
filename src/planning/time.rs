//! Local time. Moments are stored as UTC milliseconds and days as
//! `YYYY-MM-DD`; a `Clock` turns between them in one time zone, by default
//! the server's.

use anyhow::{Context, Result};
use chrono::{DateTime, FixedOffset, Local, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Utc};
use chrono_tz::Tz;

#[derive(Clone, Copy, Default)]
pub struct Clock(Option<Tz>);

impl Clock {
    /// The zone named by an IANA id such as `Europe/Zurich`; empty is server time.
    pub fn new(zone: Option<&str>) -> Result<Self> {
        Ok(Self(
            zone.filter(|s| !s.is_empty())
                .map(|s| s.parse::<Tz>().ok().context("invalid timezone"))
                .transpose()?,
        ))
    }
    pub fn zone(&self) -> Option<Tz> {
        self.0
    }
    pub fn at(&self, ms: i64) -> Result<DateTime<FixedOffset>> {
        let utc = DateTime::from_timestamp_millis(ms).context("invalid timestamp")?;
        Ok(match self.0 {
            Some(tz) => utc.with_timezone(&tz).fixed_offset(),
            None => utc.with_timezone(&Local).fixed_offset(),
        })
    }
    pub fn now(&self) -> Result<DateTime<FixedOffset>> {
        self.at(Utc::now().timestamp_millis())
    }
    pub fn today(&self) -> Result<NaiveDate> {
        Ok(self.now()?.date_naive())
    }
    pub fn day_of(&self, ms: i64) -> Result<NaiveDate> {
        Ok(self.at(ms)?.date_naive())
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
        match self.0 {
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
        match self.0 {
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
        self.0.map_or(rrule::Tz::LOCAL, rrule::Tz::Tz)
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
