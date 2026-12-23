use anyhow::{Context, Result};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value as V, json};
use std::{path::Path, sync::Mutex};
use tokio::sync::broadcast;

pub struct Store {
    db: Mutex<Connection>,
    pub events: broadcast::Sender<V>,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let mut db = Connection::open(path)?;
        db.execute_batch("PRAGMA journal_mode=WAL;
        PRAGMA foreign_keys=ON;
        CREATE TABLE IF NOT EXISTS docs(kind TEXT NOT NULL,id TEXT NOT NULL,data TEXT NOT NULL CHECK(json_valid(data)),PRIMARY KEY(kind,id));
        CREATE TABLE IF NOT EXISTS messages(id INTEGER PRIMARY KEY AUTOINCREMENT,ts INTEGER NOT NULL,data TEXT NOT NULL);
        CREATE INDEX IF NOT EXISTS messages_ts ON messages(ts);
        CREATE TABLE IF NOT EXISTS coding_refs(id INTEGER PRIMARY KEY, node TEXT NOT NULL, target TEXT NOT NULL, UNIQUE(node,target));")?;
        crate::planning::initialize(&mut db)?;
        Ok(Self {
            db: Mutex::new(db),
            events: broadcast::channel(256).0,
        })
    }
    // Publish changes only after commit, in the same order as the writes.
    pub fn transaction<T>(
        &self,
        f: impl FnOnce(&Connection, &mut Vec<V>) -> Result<T>,
    ) -> Result<T> {
        let mut db = self.db.lock().unwrap();
        let tx = db.transaction()?;
        let mut events = vec![];
        let out = f(&tx, &mut events)?;
        tx.commit()?;
        for e in events {
            self.emit(e)
        }
        Ok(out)
    }
    pub fn emit(&self, v: V) {
        let _ = self.events.send(v);
    }
    pub fn list(&self, kind: &str) -> Result<Vec<V>> {
        list(&self.db.lock().unwrap(), kind)
    }
    pub fn get(&self, kind: &str, id: &str) -> Result<Option<V>> {
        get(&self.db.lock().unwrap(), kind, id)
    }
    pub fn put(&self, kind: &str, id: &str, v: &V) -> Result<()> {
        put(&self.db.lock().unwrap(), kind, id, v)
    }
    pub fn message(&self, source: &str, text: &str, media: V, activity: V) -> Result<V> {
        self.transaction(|db, events| {
            Self::insert_message(db, events, source, text, media, activity)
        })
    }
    pub(crate) fn insert_message(
        db: &Connection,
        events: &mut Vec<V>,
        source: &str,
        text: &str,
        media: V,
        activity: V,
    ) -> Result<V> {
        let now = chrono::Utc::now();
        let role = if matches!(source, "user" | "voice") {
            "user"
        } else {
            "assistant"
        };
        let mut v = json!({
            "ts": now.to_rfc3339(), "source": source, "role": role,
            "content": text, "media": media, "activity": activity, "dismissed": false
        });
        db.execute(
            "INSERT INTO messages(ts,data) VALUES(?,?)",
            params![now.timestamp_millis(), v.to_string()],
        )?;
        v["id"] = json!(db.last_insert_rowid());
        let mut e = v.clone();
        e["type"] = json!("message");
        events.push(e);
        Ok(v)
    }
    pub fn dismiss(&self, id: i64) -> Result<()> {
        self.transaction(|db, events| {
            let n = db.execute(
                "UPDATE messages SET data=json_set(data,'$.dismissed',json('true')) WHERE id=?",
                [id],
            )?;
            anyhow::ensure!(n == 1, "not found");
            events.push(json!({"type":"dismissed","id":id}));
            Ok(())
        })
    }
    /// Removes a message from the timeline on every device.
    pub fn retract(&self, id: i64) -> Result<()> {
        self.transaction(|db, events| {
            let n = db.execute("DELETE FROM messages WHERE id=?", [id])?;
            anyhow::ensure!(n == 1, "not found");
            events.push(json!({"type":"retracted","id":id}));
            Ok(())
        })
    }
    pub fn history(&self, before: i64, limit: usize, since: i64) -> Result<V> {
        let db = self.db.lock().unwrap();
        let mut stmt = db.prepare(
            "SELECT id,data FROM messages WHERE id<? AND ts>=? ORDER BY id DESC LIMIT ?",
        )?;
        let mut rows = stmt.query(params![before, since, (limit + 1) as i64])?;
        let mut messages = vec![];
        while let Some(row) = rows.next()? {
            let mut v: V = serde_json::from_str(row.get_ref(1)?.as_str()?)?;
            v["id"] = json!(row.get::<_, i64>(0)?);
            messages.push(v);
        }
        let more = messages.len() > limit;
        messages.truncate(limit);
        messages.reverse();
        Ok(json!({"messages":messages,"has_more":more}))
    }
}

pub fn list(db: &Connection, kind: &str) -> Result<Vec<V>> {
    let mut stmt = db.prepare("SELECT data FROM docs WHERE kind=? ORDER BY rowid")?;
    let rows = stmt.query_map([kind], |r| r.get::<_, String>(0))?;
    rows.map(|r| Ok(serde_json::from_str(&r?)?)).collect()
}
pub fn get(db: &Connection, kind: &str, id: &str) -> Result<Option<V>> {
    let data: Option<String> = db
        .query_row(
            "SELECT data FROM docs WHERE kind=? AND id=?",
            [kind, id],
            |r| r.get(0),
        )
        .optional()?;
    data.map(|s| serde_json::from_str(&s).context("invalid stored data"))
        .transpose()
}
pub fn put(db: &Connection, kind: &str, id: &str, v: &V) -> Result<()> {
    db.execute(
        "INSERT INTO docs VALUES(?,?,?) ON CONFLICT(kind,id) DO UPDATE SET data=excluded.data",
        params![kind, id, v.to_string()],
    )?;
    Ok(())
}
pub fn remove(db: &Connection, kind: &str, id: &str) -> Result<()> {
    db.execute("DELETE FROM docs WHERE kind=? AND id=?", [kind, id])?;
    Ok(())
}
