//! Calendars hold entries. Local ones are edited here; CalDAV and iCalendar
//! (`.ics`) feeds are read-only copies that `sync` refreshes.

use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Local,
    Caldav,
    Ics,
}
impl Source {
    fn as_str(self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Caldav => "caldav",
            Self::Ics => "ics",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Calendar {
    pub id: String,
    pub rank: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hue: Option<u16>,
    pub source: Source,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    pub visible: bool,
    #[serde(skip)]
    pub sync_state: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub synced_at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sync_error: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}
impl Calendar {
    pub fn editable(&self) -> bool {
        self.source == Source::Local
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct CalendarPatch {
    pub id: Option<String>,
    pub name: Field<String>,
    pub hue: Field<Option<u16>>,
    pub rank: Field<String>,
    pub visible: Field<bool>,
    /// Set on creation only, like `accountId` and `url`.
    pub source: Option<Source>,
    pub account_id: Option<String>,
    pub url: Option<String>,
}

impl Resource for Calendar {
    type Patch = CalendarPatch;
    const TABLE: &'static str = "calendars";
    const EVENT: &'static str = "calendar";
    fn id(&self) -> &str {
        &self.id
    }
    fn read(r: &Row<'_>) -> Result<Self> {
        Ok(Self {
            id: r.get("id")?,
            rank: r.get("rank")?,
            name: r.get("name")?,
            hue: r.get("hue")?,
            source: serde_json::from_value(V::String(r.get("source")?))?,
            account_id: r.get("account_id")?,
            url: r.get("url")?,
            visible: r.get("visible")?,
            sync_state: r.get("sync_state")?,
            synced_at: r.get("synced_at")?,
            sync_error: r.get("sync_error")?,
            created_at: r.get("created_at")?,
            updated_at: r.get("updated_at")?,
        })
    }
    fn save(&self, db: &Connection) -> Result<()> {
        ensure!(!self.name.trim().is_empty(), "name required");
        ensure!(self.hue.is_none_or(|h| h < 360), "invalid hue");
        rank::validate(&self.rank)?;
        db.execute(
            "INSERT INTO calendars VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET
                rank=excluded.rank, name=excluded.name, hue=excluded.hue, visible=excluded.visible,
                sync_state=excluded.sync_state, synced_at=excluded.synced_at,
                sync_error=excluded.sync_error, updated_at=excluded.updated_at",
            params![
                self.id,
                self.rank,
                self.name.trim(),
                self.hue,
                self.source.as_str(),
                self.account_id,
                self.url,
                self.visible,
                self.sync_state,
                self.synced_at,
                self.sync_error,
                self.created_at,
                self.updated_at
            ],
        )
        .map_err(|e| tags::unique(e, "another calendar already has this rank"))?;
        Ok(())
    }
    fn apply(
        db: &Connection,
        _: &mut Vec<V>,
        _: &Clock,
        prev: Option<Self>,
        p: CalendarPatch,
    ) -> Result<Self> {
        let ms = now();
        let mut c = match prev {
            Some(c) => {
                ensure!(
                    p.source.is_none() && p.account_id.is_none() && p.url.is_none(),
                    "a calendar's source cannot change"
                );
                c
            }
            None => {
                let source = p.source.unwrap_or(Source::Local);
                let url = match source {
                    Source::Local => {
                        ensure!(
                            p.url.is_none() && p.account_id.is_none(),
                            "a local calendar has no url"
                        );
                        None
                    }
                    _ => Some(feed_url(p.url.as_deref().context("url required")?)?),
                };
                if source == Source::Caldav {
                    let account = p.account_id.as_deref().context("accountId required")?;
                    find::<Account>(db, account)?;
                } else {
                    ensure!(
                        p.account_id.is_none(),
                        "only CalDAV calendars have an account"
                    );
                }
                Self {
                    id: new_id(db, "calendars", p.id)?,
                    rank: last_rank(db, "calendars", "1", params![])?,
                    name: String::new(),
                    hue: None,
                    source,
                    account_id: p.account_id,
                    url,
                    visible: true,
                    sync_state: None,
                    synced_at: None,
                    sync_error: None,
                    created_at: ms,
                    updated_at: ms,
                }
            }
        };
        p.name.apply(&mut c.name);
        p.hue.apply(&mut c.hue);
        p.rank.apply(&mut c.rank);
        p.visible.apply(&mut c.visible);
        c.updated_at = ms;
        Ok(c)
    }
    fn deleting(&self, db: &Connection, events: &mut Vec<V>) -> Result<()> {
        if self.editable() {
            let others: bool = db
                .prepare("SELECT 1 FROM calendars WHERE source='local' AND id<>?")?
                .exists([&self.id])?;
            ensure!(others, "keep at least one local calendar");
        }
        events.push(json!({"type":"entries"}));
        Ok(())
    }
}

/// An http(s) feed URL; `webcal://` is the same feed over https.
fn feed_url(url: &str) -> Result<String> {
    let url = url.trim();
    let url = match url.strip_prefix("webcal://") {
        Some(rest) => format!("https://{rest}"),
        None => url.to_owned(),
    };
    ensure!(
        matches!(reqwest::Url::parse(&url)?.scheme(), "http" | "https"),
        "expected an http(s) or webcal URL"
    );
    Ok(url)
}

pub fn list(db: &Connection) -> Result<Vec<Calendar>> {
    select(db, "ORDER BY rank", [])
}

pub fn create_default(db: &Connection) -> Result<()> {
    let ms = now();
    db.execute(
        "INSERT INTO calendars(id,rank,name,source,visible,created_at,updated_at)
         VALUES(?,'a0','Personal','local',1,?,?)",
        params![new_id(db, "calendars", None)?, ms, ms],
    )?;
    Ok(())
}

/// Where new entries go unless a calendar is chosen: the first local one.
pub fn default_id(db: &Connection) -> Result<String> {
    Ok(db.query_row(
        "SELECT id FROM calendars WHERE source='local' ORDER BY rank LIMIT 1",
        [],
        |r| r.get(0),
    )?)
}

/// A CalDAV login. The password stays on the server.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub server: String,
    pub username: String,
    #[serde(skip)]
    pub password: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct AccountPatch {
    pub id: Option<String>,
    pub server: Field<String>,
    pub username: Field<String>,
    pub password: Field<String>,
}

impl Resource for Account {
    type Patch = AccountPatch;
    const TABLE: &'static str = "calendar_accounts";
    const EVENT: &'static str = "account";
    fn id(&self) -> &str {
        &self.id
    }
    fn read(r: &Row<'_>) -> Result<Self> {
        Ok(Self {
            id: r.get("id")?,
            server: r.get("server")?,
            username: r.get("username")?,
            password: r.get("password")?,
            created_at: r.get("created_at")?,
            updated_at: r.get("updated_at")?,
        })
    }
    fn save(&self, db: &Connection) -> Result<()> {
        feed_url(&self.server)?;
        ensure!(
            !self.username.is_empty() && !self.password.is_empty(),
            "username and password required"
        );
        db.execute(
            "INSERT INTO calendar_accounts VALUES(?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET
                server=excluded.server, username=excluded.username, password=excluded.password,
                updated_at=excluded.updated_at",
            params![
                self.id,
                self.server,
                self.username,
                self.password,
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
        p: AccountPatch,
    ) -> Result<Self> {
        let ms = now();
        let mut a = match prev {
            Some(a) => a,
            None => Self {
                id: new_id(db, "calendar_accounts", p.id)?,
                server: "https://caldav.icloud.com".into(),
                username: String::new(),
                password: String::new(),
                created_at: ms,
                updated_at: ms,
            },
        };
        p.server.apply(&mut a.server);
        a.server = a.server.trim().trim_end_matches('/').to_owned();
        p.username.apply(&mut a.username);
        a.username = a.username.trim().to_owned();
        p.password.apply(&mut a.password);
        a.updated_at = ms;
        Ok(a)
    }
    fn deleting(&self, _: &Connection, events: &mut Vec<V>) -> Result<()> {
        events.push(json!({"type":"calendars"}));
        events.push(json!({"type":"entries"}));
        Ok(())
    }
}

pub fn accounts(db: &Connection) -> Result<Vec<Account>> {
    select(db, "ORDER BY created_at", [])
}
