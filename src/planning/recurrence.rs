//! Recurrence rules (RFC 5545 `RRULE`). All-day series repeat by date, in UTC
//! so no day is lost to DST; timed series repeat by wall time in their zone.

use super::time::Clock;
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, NaiveDate, NaiveTime, TimeZone, Utc};
use rrule::{RRule, RRuleSet, Tz, Unvalidated};

/// Occurrences examined at most, so a runaway rule cannot stall a request.
const LIMIT: usize = 20_000;

/// Where a series starts: a day for all-day items, or a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Start {
    Day(NaiveDate),
    At(i64),
}

fn parse(rule: &str) -> Result<RRule<Unvalidated>> {
    ensure!(
        !rule.contains('\n') && !rule.to_ascii_uppercase().starts_with("RRULE"),
        "give the rule without RRULE:, like FREQ=WEEKLY;BYDAY=MO"
    );
    rule.parse()
        .map_err(|e| anyhow::anyhow!("invalid recurrence: {e}"))
}

fn set(rule: &str, start: Start, clock: &Clock) -> Result<RRuleSet> {
    let dt = match start {
        Start::Day(d) => Tz::UTC.from_utc_datetime(&d.and_time(NaiveTime::MIN)),
        Start::At(ms) => {
            let utc = DateTime::<Utc>::from_timestamp_millis(ms).context("invalid time")?;
            clock.rrule().from_utc_datetime(&utc.naive_utc())
        }
    };
    let rule = parse(rule)?
        .validate(dt)
        .map_err(|e| anyhow::anyhow!("invalid recurrence: {e}"))?;
    Ok(RRuleSet::new(dt).rrule(rule))
}

fn value(dt: DateTime<Tz>, start: Start) -> Start {
    match start {
        Start::Day(_) => Start::Day(dt.date_naive()),
        Start::At(_) => Start::At(dt.timestamp_millis()),
    }
}

/// Fails unless the rule is valid from `start`.
pub fn validate(rule: &str, start: Start, clock: &Clock) -> Result<()> {
    set(rule, start, clock).map(|_| ())
}

/// The first occurrence strictly after `start`, if the series continues.
pub fn next(rule: &str, start: Start, clock: &Clock) -> Result<Option<Start>> {
    Ok(set(rule, start, clock)?
        .into_iter()
        .take(LIMIT)
        .map(|dt| value(dt, start))
        .find(|s| *s != start))
}

/// The last occurrence, or None when the series never ends.
pub fn last(rule: &str, start: Start, clock: &Clock) -> Result<Option<Start>> {
    let rule_set = set(rule, start, clock)?;
    let bounded = rule_set
        .get_rrule()
        .iter()
        .all(|r| r.get_count().is_some() || r.get_until().is_some());
    if !bounded {
        return Ok(None);
    }
    Ok(rule_set
        .into_iter()
        .take(LIMIT)
        .last()
        .map(|dt| value(dt, start)))
}

/// Occurrence starts from `start` while `keep` holds, in order.
pub fn starts(
    rule: &str,
    start: Start,
    clock: &Clock,
    mut keep: impl FnMut(Start) -> bool,
) -> Result<Vec<Start>> {
    Ok(set(rule, start, clock)?
        .into_iter()
        .take(LIMIT)
        .map(|dt| value(dt, start))
        .take_while(|s| keep(*s))
        .collect())
}

/// The RFC 5545 RECURRENCE-ID of an occurrence: `20260304` or `20260304T080000Z`.
pub fn id(start: Start) -> Result<String> {
    Ok(match start {
        Start::Day(d) => d.format("%Y%m%d").to_string(),
        Start::At(ms) => DateTime::<Utc>::from_timestamp_millis(ms)
            .context("invalid time")?
            .format("%Y%m%dT%H%M%SZ")
            .to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_by_rule() {
        let clock = Clock::new(Some("Europe/Zurich")).unwrap();
        let day = |s: &str| Start::Day(s.parse().unwrap());
        assert_eq!(
            next("FREQ=MONTHLY", day("2026-01-31"), &clock).unwrap(),
            Some(day("2026-03-31")),
            "months without the day are skipped"
        );
        assert_eq!(
            next("FREQ=WEEKLY;BYDAY=MO,FR", day("2026-03-04"), &clock).unwrap(),
            Some(day("2026-03-06"))
        );
        assert_eq!(last("FREQ=DAILY", day("2026-03-04"), &clock).unwrap(), None);
        assert_eq!(
            last("FREQ=DAILY;COUNT=3", day("2026-03-04"), &clock).unwrap(),
            Some(day("2026-03-06"))
        );
        // 09:00 in Zurich stays 09:00 across the March DST change.
        let nine = clock.moment("2026-03-27T09:00").unwrap();
        let Some(Start::At(after)) =
            next("FREQ=DAILY;INTERVAL=2", Start::At(nine), &clock).unwrap()
        else {
            panic!("expected a moment")
        };
        assert_eq!(
            clock
                .at(after)
                .unwrap()
                .format("%Y-%m-%d %H:%M")
                .to_string(),
            "2026-03-29 09:00"
        );
        assert!(validate("RRULE:FREQ=DAILY", day("2026-03-04"), &clock).is_err());
        assert_eq!(id(day("2026-03-04")).unwrap(), "20260304");
    }
}
