//! Reads the events of an iCalendar (RFC 5545) document.

use super::super::entries::Status;
use super::super::recurrence::{self, Start};
use super::super::time::Clock;
use anyhow::{Context, Result, anyhow, bail};
use chrono::{Duration, NaiveDate, NaiveDateTime};
use icalendar::parser::{Component, Property, read_calendar, unfold};

/// A VEVENT. An event with `recurrence_id` changes one occurrence of the
/// series with the same `uid`.
#[derive(Debug, Clone)]
pub struct Event {
    pub uid: String,
    pub recurrence_id: Option<String>,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub location: Option<String>,
    pub start: Start,
    pub end: Start,
    pub tz: Option<String>,
    pub rrule: Option<String>,
    /// Occurrences left out of the series, as recurrence ids.
    pub excluded: Vec<String>,
    pub status: Status,
    pub busy: bool,
}

pub fn parse(text: &str) -> Result<Vec<Event>> {
    let text = unfold(text);
    let calendar = read_calendar(&text).map_err(|e| anyhow!("invalid iCalendar: {e}"))?;
    let mut out = vec![];
    collect(&calendar.components, &mut out);
    Ok(out)
}

fn collect(components: &[Component<'_>], out: &mut Vec<Event>) {
    for c in components {
        if c.name.as_str().eq_ignore_ascii_case("VEVENT") {
            // A malformed event is left out rather than failing the calendar.
            if let Ok(e) = event(c) {
                out.push(e);
            }
        }
        collect(&c.components, out);
    }
}

fn prop<'a>(c: &'a Component<'a>, name: &str) -> Option<&'a Property<'a>> {
    c.properties
        .iter()
        .find(|p| p.name.as_str().eq_ignore_ascii_case(name))
}
fn param<'a>(p: &'a Property<'a>, name: &str) -> Option<&'a str> {
    p.params
        .iter()
        .find(|x| x.key.as_str().eq_ignore_ascii_case(name))
        .and_then(|x| x.val.as_ref())
        .map(|v| v.as_str().trim_matches('"'))
}
fn text(c: &Component<'_>, name: &str) -> Option<String> {
    let raw = prop(c, name)?.val.as_str();
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n' | 'N') => out.push('\n'),
                Some(other) => out.push(other),
                None => {}
            }
        } else {
            out.push(ch);
        }
    }
    let out = out.trim().to_owned();
    (!out.is_empty()).then_some(out)
}

/// A DATE or DATE-TIME value, with the IANA zone it named if any.
fn moment(value: &str, tzid: Option<&str>, date: bool) -> Result<(Start, Option<String>)> {
    let value = value.trim();
    if date || value.len() == 8 {
        return Ok((
            Start::Day(NaiveDate::parse_from_str(value, "%Y%m%d")?),
            None,
        ));
    }
    if let Some(utc) = value.strip_suffix('Z') {
        let t = NaiveDateTime::parse_from_str(utc, "%Y%m%dT%H%M%S")?;
        return Ok((Start::At(t.and_utc().timestamp_millis()), None));
    }
    let t = NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%S")?;
    // An unknown zone (say, a Windows name) is read as local time.
    let zone = tzid
        .map(|z| z.trim_start_matches('/'))
        .filter(|z| Clock::new(Some(z)).is_ok());
    let clock = Clock::new(zone)?;
    Ok((Start::At(clock.local(t)?), zone.map(str::to_owned)))
}
fn when(p: &Property<'_>) -> Result<(Start, Option<String>)> {
    let date = param(p, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE"));
    moment(p.val.as_str(), param(p, "TZID"), date)
}

/// An RFC 5545 duration such as `PT1H30M` or `P1D`: (days, ms).
fn duration(value: &str) -> Result<(i64, i64)> {
    let (sign, rest) = match value.trim().strip_prefix('-') {
        Some(r) => (-1, r),
        None => (1, value.trim().trim_start_matches('+')),
    };
    let rest = rest.strip_prefix('P').context("invalid duration")?;
    let (mut days, mut ms, mut n, mut in_time) = (0i64, 0i64, 0i64, false);
    for ch in rest.chars() {
        match ch {
            '0'..='9' => n = n * 10 + i64::from(ch as u8 - b'0'),
            'T' => in_time = true,
            'W' => (days, n) = (days + 7 * n, 0),
            'D' => (days, n) = (days + n, 0),
            'H' if in_time => (ms, n) = (ms + n * 3_600_000, 0),
            'M' if in_time => (ms, n) = (ms + n * 60_000, 0),
            'S' if in_time => (ms, n) = (ms + n * 1000, 0),
            _ => bail!("invalid duration"),
        }
    }
    Ok((sign * days, sign * ms))
}

fn event(c: &Component<'_>) -> Result<Event> {
    let uid = text(c, "UID").context("event without UID")?;
    let (start, tz) = when(prop(c, "DTSTART").context("event without start")?)?;
    let end = match (prop(c, "DTEND"), prop(c, "DURATION")) {
        (Some(p), _) => when(p)?.0,
        (None, Some(p)) => {
            let (days, ms) = duration(p.val.as_str())?;
            match start {
                Start::Day(d) => Start::Day(d + Duration::days(days.max(1))),
                Start::At(t) => Start::At(t + days * 86_400_000 + ms),
            }
        }
        (None, None) => match start {
            Start::Day(d) => Start::Day(d + Duration::days(1)),
            Start::At(t) => Start::At(t),
        },
    };
    // A zero-length moment still shows as a minute.
    let end = match (start, end) {
        (Start::Day(a), Start::Day(b)) if b <= a => Start::Day(a + Duration::days(1)),
        (Start::At(a), Start::At(b)) if b <= a => Start::At(a + 60_000),
        (Start::Day(_), Start::Day(_)) | (Start::At(_), Start::At(_)) => end,
        _ => bail!("start and end differ in kind"),
    };
    let mut excluded = vec![];
    for p in c
        .properties
        .iter()
        .filter(|p| p.name.as_str().eq_ignore_ascii_case("EXDATE"))
    {
        let date = param(p, "VALUE").is_some_and(|v| v.eq_ignore_ascii_case("DATE"));
        for v in p.val.as_str().split(',') {
            excluded.push(recurrence::id(moment(v, param(p, "TZID"), date)?.0)?);
        }
    }
    let recurrence_id = prop(c, "RECURRENCE-ID")
        .map(|p| when(p).and_then(|(s, _)| recurrence::id(s)))
        .transpose()?;
    let status = match text(c, "STATUS")
        .as_deref()
        .map(str::to_ascii_uppercase)
        .as_deref()
    {
        Some("CANCELLED") => Status::Cancelled,
        Some("TENTATIVE") => Status::Tentative,
        _ => Status::Confirmed,
    };
    Ok(Event {
        uid,
        recurrence_id,
        title: text(c, "SUMMARY"),
        notes: text(c, "DESCRIPTION"),
        location: text(c, "LOCATION"),
        start,
        end,
        tz,
        rrule: prop(c, "RRULE").map(|p| p.val.as_str().trim().to_owned()),
        excluded,
        status,
        busy: !text(c, "TRANSP").is_some_and(|t| t.eq_ignore_ascii_case("TRANSPARENT")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_events_series_and_changes() {
        let ics = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:a\r\nSUMMARY:Stand-up\\, daily\r\n\
DTSTART;TZID=Europe/Zurich:20260302T090000\r\nDTEND;TZID=Europe/Zurich:20260302T091500\r\n\
RRULE:FREQ=DAILY;COUNT=5\r\nEXDATE;TZID=Europe/Zurich:20260303T090000\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:a\r\nRECURRENCE-ID;TZID=Europe/Zurich:20260304T090000\r\nSUMMARY:Stand-up\r\n\
DTSTART;TZID=Europe/Zurich:20260304T100000\r\nDURATION:PT30M\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nUID:b\r\nSUMMARY:Holiday\r\nDTSTART;VALUE=DATE:20260406\r\nTRANSP:TRANSPARENT\r\n\
DESCRIPTION:Line one\\nline\r\n  two\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let events = parse(ics).unwrap();
        assert_eq!(events.len(), 3);
        let series = &events[0];
        assert_eq!(series.title.as_deref(), Some("Stand-up, daily"));
        assert_eq!(series.tz.as_deref(), Some("Europe/Zurich"));
        assert_eq!(series.excluded, ["20260303T080000Z"]);
        assert_eq!(events[1].recurrence_id.as_deref(), Some("20260304T080000Z"));
        let Start::At(moved) = events[1].start else {
            panic!()
        };
        assert_eq!(events[1].end, Start::At(moved + 30 * 60_000));
        let holiday = &events[2];
        assert_eq!(holiday.start, Start::Day("2026-04-06".parse().unwrap()));
        assert_eq!(holiday.end, Start::Day("2026-04-07".parse().unwrap()));
        assert!(!holiday.busy);
        assert_eq!(holiday.notes.as_deref(), Some("Line one\nline two"));
    }
}
