//! CalDAV (RFC 4791) reads: find an account's calendars, and fetch a
//! calendar's events when its ctag changed.

use super::super::calendars::Account;
use anyhow::{Context, Result, bail};
use quick_xml::{Reader, events::Event};
use reqwest::{Client, Method, StatusCode};
use serde::Serialize;
use std::collections::HashMap;
use std::time::Duration;

/// Past and future reach of a fetch, in days.
const PAST: i64 = 365;
const FUTURE: i64 = 2 * 365;

/// A calendar an account offers, to add as a read-only copy.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteCalendar {
    pub url: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hue: Option<u16>,
}

#[derive(Debug, Default)]
struct Prop {
    text: String,
    hrefs: Vec<String>,
    children: Vec<String>,
    /// `name` attributes of children, as in supported-calendar-component-set.
    names: Vec<String>,
}
#[derive(Debug, Default)]
struct Response {
    href: String,
    props: HashMap<String, Prop>,
}

/// The responses of a WebDAV multistatus body, by local element names.
fn multistatus(xml: &str) -> Result<Vec<Response>> {
    let mut reader = Reader::from_str(xml);
    let mut stack: Vec<String> = vec![];
    let mut out = vec![];
    let mut response = Response::default();
    let mut prop: Option<(String, Prop)> = None;
    let mut text = String::new();
    let local = |name: quick_xml::name::LocalName<'_>| name.as_ref().to_owned();
    loop {
        let event = reader.read_event()?;
        let (name, empty) = match &event {
            Event::Start(e) => (Some((local(e.local_name()), e.clone())), false),
            Event::Empty(e) => (Some((local(e.local_name()), e.clone())), true),
            _ => (None, false),
        };
        if let Some((name, element)) = name {
            text.clear();
            if stack.last().is_some_and(|p| p == "prop") {
                prop = Some((name.clone(), Prop::default()));
            } else if let Some((_, p)) = &mut prop {
                p.children.push(name.clone());
                if let Some(attr) = element.try_get_attribute("name")? {
                    p.names.push(
                        attr.normalized_value(quick_xml::XmlVersion::Implicit1_0)?
                            .into_owned(),
                    );
                }
            }
            if empty {
                if stack.last().is_some_and(|p| p == "prop")
                    && let Some((n, p)) = prop.take()
                {
                    response.props.insert(n, p);
                }
            } else {
                stack.push(name);
            }
            continue;
        }
        match event {
            Event::Text(t) => text.push_str(&t.xml10_content()),
            Event::CData(t) => text.push_str(&t.into_inner()),
            Event::GeneralRef(r) => match r.resolve_char_ref()? {
                Some(ch) => text.push(ch),
                None => text.push(match r.xml10_content().as_ref() {
                    "amp" => '&',
                    "lt" => '<',
                    "gt" => '>',
                    "quot" => '"',
                    "apos" => '\'',
                    other => bail!("unknown XML entity {other}"),
                }),
            },
            Event::End(_) => {
                let name = stack.pop().unwrap_or_default();
                let parent = stack.last().map(String::as_str);
                match (name.as_str(), parent) {
                    ("href", Some("response")) => response.href = text.trim().to_owned(),
                    ("href", _) => {
                        if let Some((_, p)) = &mut prop {
                            p.hrefs.push(text.trim().to_owned());
                        }
                    }
                    (_, Some("prop")) => {
                        if let Some((n, mut p)) = prop.take() {
                            p.text = std::mem::take(&mut text);
                            response.props.insert(n, p);
                        }
                    }
                    ("response", _) => out.push(std::mem::take(&mut response)),
                    _ => {}
                }
                text.clear();
            }
            Event::Eof => break,
            _ => {}
        }
    }
    Ok(out)
}

async fn dav(
    http: &Client,
    account: &Account,
    method: &[u8],
    url: &str,
    depth: &str,
    body: &str,
) -> Result<Vec<Response>> {
    let res = http
        .request(Method::from_bytes(method)?, url)
        .basic_auth(&account.username, Some(&account.password))
        .header("Depth", depth)
        .header("Content-Type", "application/xml; charset=utf-8")
        .timeout(Duration::from_secs(30))
        .body(body.to_owned())
        .send()
        .await?;
    match res.status() {
        StatusCode::MULTI_STATUS | StatusCode::OK => multistatus(&res.text().await?),
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => {
            bail!(
                "the server refused the username or password (iCloud needs an app-specific password)"
            )
        }
        s => bail!("{url} answered {s}"),
    }
}

fn join(base: &str, href: &str) -> Result<String> {
    Ok(reqwest::Url::parse(base)?.join(href)?.to_string())
}

/// The first href of a property across the responses.
fn href(responses: &[Response], name: &str) -> Option<String> {
    responses
        .iter()
        .find_map(|r| r.props.get(name)?.hrefs.first().cloned())
}

/// A hue from a `#RRGGBB(AA)` color.
/// The OKLCH hue of a `#RRGGBB[AA]` color, as the app draws colors; None
/// for grays.
fn hue(color: &str) -> Option<u16> {
    let hex = color.trim().strip_prefix('#')?;
    let channel = |i: usize| -> Option<f64> {
        let c = f64::from(u8::from_str_radix(hex.get(i..i + 2)?, 16).ok()?) / 255.0;
        Some(if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        })
    };
    let (r, g, b) = (channel(0)?, channel(2)?, channel(4)?);
    let l = (0.412_221_470_8 * r + 0.536_332_536_3 * g + 0.051_445_992_9 * b).cbrt();
    let m = (0.211_903_498_2 * r + 0.680_699_545_1 * g + 0.107_396_956_6 * b).cbrt();
    let s = (0.088_302_461_9 * r + 0.281_718_837_6 * g + 0.629_978_700_5 * b).cbrt();
    let a = 1.977_998_495_1 * l - 2.428_592_205_0 * m + 0.450_593_709_9 * s;
    let b = 0.025_904_037_1 * l + 0.782_771_766_2 * m - 0.808_675_766_0 * s;
    if a.hypot(b) < 0.03 {
        return None;
    }
    Some(b.atan2(a).to_degrees().rem_euclid(360.0).round() as u16 % 360)
}

/// The event calendars of an account.
pub async fn discover(http: &Client, account: &Account) -> Result<Vec<RemoteCalendar>> {
    let root = format!("{}/", account.server);
    let principal = dav(
        http,
        account,
        b"PROPFIND",
        &root,
        "0",
        r#"<d:propfind xmlns:d="DAV:"><d:prop><d:current-user-principal/></d:prop></d:propfind>"#,
    )
    .await?;
    let principal = join(
        &root,
        &href(&principal, "current-user-principal")
            .context("no CalDAV principal; check the server")?,
    )?;
    let home = dav(
        http,
        account,
        b"PROPFIND",
        &principal,
        "0",
        r#"<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:calendar-home-set/></d:prop></d:propfind>"#,
    )
    .await?;
    let home = join(
        &principal,
        &href(&home, "calendar-home-set").context("no calendar home")?,
    )?;
    let list = dav(
        http,
        account,
        b"PROPFIND",
        &home,
        "1",
        r#"<d:propfind xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:a="http://apple.com/ns/ical/"><d:prop><d:resourcetype/><d:displayname/><a:calendar-color/><c:supported-calendar-component-set/></d:prop></d:propfind>"#,
    )
    .await?;
    let mut out = vec![];
    for r in list {
        let calendar = r
            .props
            .get("resourcetype")
            .is_some_and(|p| p.children.iter().any(|c| c == "calendar"));
        let events = r
            .props
            .get("supported-calendar-component-set")
            .is_none_or(|p| {
                p.names.is_empty() || p.names.iter().any(|n| n.eq_ignore_ascii_case("VEVENT"))
            });
        if !calendar || !events {
            continue;
        }
        let url = join(&home, &r.href)?;
        let name = r
            .props
            .get("displayname")
            .map(|p| p.text.trim().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                r.href
                    .trim_end_matches('/')
                    .rsplit('/')
                    .next()
                    .unwrap_or("Calendar")
                    .to_owned()
            });
        let hue = r.props.get("calendar-color").and_then(|p| hue(&p.text));
        out.push(RemoteCalendar { url, name, hue });
    }
    Ok(out)
}

/// The calendar's iCalendar documents near now, unless its ctag is still `state`.
pub async fn fetch(
    http: &Client,
    account: &Account,
    url: &str,
    state: Option<&str>,
) -> Result<Option<(Option<String>, Vec<String>)>> {
    let tag = dav(
        http,
        account,
        b"PROPFIND",
        url,
        "0",
        r#"<d:propfind xmlns:d="DAV:" xmlns:cs="http://calendarserver.org/ns/"><d:prop><cs:getctag/><d:sync-token/></d:prop></d:propfind>"#,
    )
    .await?;
    let tag = tag.iter().find_map(|r| {
        ["getctag", "sync-token"].iter().find_map(|k| {
            r.props
                .get(*k)
                .map(|p| p.text.trim().to_owned())
                .filter(|s| !s.is_empty())
        })
    });
    if tag.is_some() && tag.as_deref() == state {
        return Ok(None);
    }
    let now = chrono::Utc::now();
    let stamp = |days: i64| {
        (now + chrono::Duration::days(days))
            .format("%Y%m%dT000000Z")
            .to_string()
    };
    let query = format!(
        r#"<c:calendar-query xmlns:d="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><d:prop><c:calendar-data/></d:prop><c:filter><c:comp-filter name="VCALENDAR"><c:comp-filter name="VEVENT"><c:time-range start="{}" end="{}"/></c:comp-filter></c:comp-filter></c:filter></c:calendar-query>"#,
        stamp(-PAST),
        stamp(FUTURE)
    );
    let docs = dav(http, account, b"REPORT", url, "1", &query)
        .await?
        .into_iter()
        .filter_map(|mut r| r.props.remove("calendar-data").map(|p| p.text))
        .filter(|t| !t.trim().is_empty())
        .collect();
    Ok(Some((tag, docs)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_multistatus() {
        let xml = r#"<?xml version="1.0"?>
<multistatus xmlns="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
 <response><href>/123/calendars/home/</href>
  <propstat><prop><resourcetype><collection/><C:calendar/></resourcetype>
   <displayname>Home &amp; Family</displayname>
   <C:supported-calendar-component-set><C:comp name="VEVENT"/></C:supported-calendar-component-set>
   <current-user-principal><href>/123/principal/</href></current-user-principal>
   <C:calendar-data>BEGIN:VCALENDAR&#13;
END:VCALENDAR</C:calendar-data>
  </prop></propstat></response>
</multistatus>"#;
        let r = &multistatus(xml).unwrap()[0];
        assert_eq!(r.href, "/123/calendars/home/");
        assert_eq!(r.props["displayname"].text, "Home & Family");
        assert!(
            r.props["resourcetype"]
                .children
                .contains(&"calendar".to_owned())
        );
        assert_eq!(
            r.props["supported-calendar-component-set"].names,
            ["VEVENT"]
        );
        assert_eq!(r.props["current-user-principal"].hrefs, ["/123/principal/"]);
        assert_eq!(
            r.props["calendar-data"].text,
            "BEGIN:VCALENDAR\r\nEND:VCALENDAR"
        );
        assert_eq!(hue("#FF0000"), Some(29));
        assert_eq!(hue("#808080"), None);
    }
}
