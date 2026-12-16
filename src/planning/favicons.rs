//! Websites' icons: found in a page's `<link rel=icon>` tags or at
//! `/favicon.ico`, or a GitHub owner's avatar, and kept per site. Only
//! raster images are kept, so a picture can never carry script.

use super::*;
use reqwest::Url;
use std::time::Duration;

/// A picture's media type and bytes.
pub type Image = (String, Vec<u8>);

/// Pictures larger than this are refused.
pub const MAX_BYTES: usize = 512 * 1024;
/// A site found without an icon is asked again after this long.
const RETRY_MS: i64 = 7 * 86_400_000;
const TIMEOUT: Duration = Duration::from_secs(10);
const AGENT: &str = "Mozilla/5.0 (compatible; localagent)";

/// The media type of a PNG, JPEG, GIF, WebP or ICO image.
pub fn sniff(bytes: &[u8]) -> Option<&'static str> {
    Some(match bytes {
        [0x89, b'P', b'N', b'G', ..] => "image/png",
        [0xFF, 0xD8, 0xFF, ..] => "image/jpeg",
        [b'G', b'I', b'F', b'8', ..] => "image/gif",
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => "image/webp",
        [0, 0, 1, 0, ..] => "image/x-icon",
        _ => return None,
    })
}

/// The site a link belongs to: a GitHub owner, else its origin.
fn site(url: &Url) -> Result<String> {
    if let Some(owner) = github_owner(url) {
        return Ok(format!("github.com/{owner}"));
    }
    ensure!(
        matches!(url.scheme(), "http" | "https") && url.host_str().is_some(),
        "not a web address"
    );
    Ok(url.origin().ascii_serialization())
}

fn github_owner(url: &Url) -> Option<&str> {
    matches!(url.host_str()?, "github.com" | "www.github.com")
        .then(|| url.path_segments()?.next())
        .flatten()
        .filter(|owner| !owner.is_empty())
}

/// The icon of the site `url` is on, fetched the first time and kept.
pub async fn icon(db: &Store, http: &reqwest::Client, url: &str) -> Result<Option<Image>> {
    let url = Url::parse(url)?;
    let site = site(&url)?;
    let cached = db.transaction(|db, _| {
        Ok(db
            .query_row(
                "SELECT type,data,fetched_at FROM site_icons WHERE site=?",
                [&site],
                |r| {
                    Ok((
                        r.get::<_, Option<String>>(0)?,
                        r.get::<_, Option<Vec<u8>>>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                },
            )
            .optional()?)
    })?;
    match cached {
        Some((Some(kind), Some(data), _)) => return Ok(Some((kind, data))),
        Some((_, _, at)) if now() - at < RETRY_MS => return Ok(None),
        _ => {}
    }
    let found = discover(http, &url).await;
    db.transaction(|db, _| {
        let (kind, data) = found.as_ref().map(|(k, d)| (k, d)).unzip();
        db.execute(
            "INSERT OR REPLACE INTO site_icons(site,type,data,fetched_at) VALUES(?,?,?,?)",
            params![site, kind, data, now()],
        )?;
        Ok(())
    })?;
    Ok(found)
}

/// Tries the page's declared icons, best first, then `/favicon.ico`.
async fn discover(http: &reqwest::Client, url: &Url) -> Option<Image> {
    let mut candidates = vec![];
    if let Some(owner) = github_owner(url) {
        candidates.push(format!("https://github.com/{owner}.png?size=128"));
    } else {
        if let Ok((base, bytes)) = fetch(http, url.as_str()).await {
            candidates.extend(declared(&String::from_utf8_lossy(&bytes), &base));
        }
        if let Ok(ico) = url.join("/favicon.ico") {
            candidates.push(ico.into());
        }
    }
    for candidate in candidates {
        if let Ok((_, bytes)) = fetch(http, &candidate).await
            && let Some(kind) = sniff(&bytes)
        {
            return Some((kind.into(), bytes));
        }
    }
    None
}

/// The final address after redirects and at most `MAX_BYTES` of the body.
async fn fetch(http: &reqwest::Client, url: &str) -> Result<(Url, Vec<u8>)> {
    let mut res = http
        .get(url)
        .timeout(TIMEOUT)
        .header("user-agent", AGENT)
        .send()
        .await?
        .error_for_status()?;
    let base = res.url().clone();
    let mut body = vec![];
    while let Some(chunk) = res.chunk().await? {
        body.extend_from_slice(&chunk);
        if body.len() > MAX_BYTES {
            bail!("too large");
        }
    }
    Ok((base, body))
}

/// The raster icons a page declares, best first: touch icons, then by size.
fn declared(html: &str, base: &Url) -> Vec<String> {
    let lower = html.to_ascii_lowercase();
    let mut found: Vec<(u32, String)> = vec![];
    let mut at = 0;
    while let Some(start) = lower[at..].find("<link").map(|i| at + i) {
        let end = lower[start..].find('>').map_or(lower.len(), |i| start + i);
        at = end;
        let attrs = attributes(&html[start + 5..end]);
        let get = |name: &str| {
            attrs
                .iter()
                .find(|(k, _)| k == name)
                .map(|(_, v)| v.as_str())
        };
        let rel = get("rel").unwrap_or_default().to_ascii_lowercase();
        let rels: Vec<&str> = rel.split_whitespace().collect();
        let touch = rels.iter().any(|r| r.starts_with("apple-touch-icon"));
        if !touch && !rels.contains(&"icon") {
            continue;
        }
        let Some(href) = get("href").map(|h| h.replace("&amp;", "&")) else {
            continue;
        };
        let vector = get("type").is_some_and(|t| t.contains("svg"))
            || href
                .split(['?', '#'])
                .next()
                .is_some_and(|p| p.ends_with(".svg"));
        let Ok(url) = base.join(&href) else { continue };
        if vector || !matches!(url.scheme(), "http" | "https") {
            continue;
        }
        let size = get("sizes")
            .and_then(|s| s.split(['x', 'X']).next()?.parse().ok())
            .unwrap_or(16);
        found.push((if touch { 1000 + size } else { size }, url.into()));
    }
    found.sort_by_key(|(rank, _)| std::cmp::Reverse(*rank));
    found.into_iter().map(|(_, url)| url).collect()
}

/// A tag's attributes, names in lower case: `a="1" b='2' c=3 d`.
fn attributes(tag: &str) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut rest = tag.trim_start();
    while !rest.is_empty() {
        let name_end = rest
            .find(|c: char| c == '=' || c.is_whitespace() || c == '/')
            .unwrap_or(rest.len());
        let name = rest[..name_end].to_ascii_lowercase();
        rest = rest[name_end..].trim_start();
        let mut value = String::new();
        if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            let (v, tail) = match after.chars().next() {
                Some(q @ ('"' | '\'')) => {
                    let body = &after[1..];
                    let close = body.find(q).unwrap_or(body.len());
                    (&body[..close], body.get(close + 1..).unwrap_or_default())
                }
                _ => {
                    let close = after.find(char::is_whitespace).unwrap_or(after.len());
                    (&after[..close], &after[close..])
                }
            };
            value = v.to_owned();
            rest = tail;
        } else if name.is_empty() {
            rest = rest.get(1..).unwrap_or_default();
        }
        if !name.is_empty() {
            out.push((name, value));
        }
        rest = rest.trim_start();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_declare_icons_best_first() {
        let base = Url::parse("https://example.com/docs/").unwrap();
        let html = r#"<head><LINK rel="icon" href="/favicon-16.png" sizes="16x16">
            <link rel='shortcut icon' href=favicon.ico>
            <link rel="mask-icon" href="/mask.svg">
            <link rel="icon" type="image/svg+xml" href="/icon.svg">
            <link href="/touch.png?v=1&amp;x=2" rel="apple-touch-icon" sizes="180x180" /></head>"#;
        assert_eq!(
            declared(html, &base),
            [
                "https://example.com/touch.png?v=1&x=2",
                "https://example.com/favicon-16.png",
                "https://example.com/docs/favicon.ico",
            ]
        );
    }

    #[test]
    fn github_links_take_their_owner() {
        let site = |u: &str| site(&Url::parse(u).unwrap()).unwrap();
        assert_eq!(site("https://github.com/leo/localagent"), "github.com/leo");
        assert_eq!(site("https://github.com/"), "https://github.com");
        assert_eq!(
            site("http://Example.com:8080/a?b"),
            "http://example.com:8080"
        );
    }

    #[test]
    fn only_raster_pictures_are_kept() {
        assert_eq!(sniff(b"\x89PNG\r\n"), Some("image/png"));
        assert_eq!(sniff(b"RIFF\0\0\0\0WEBPVP8"), Some("image/webp"));
        assert_eq!(sniff(b"<svg onload=alert(1)>"), None);
    }
}
