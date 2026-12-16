//! Hierarchical tags. A top-level tag is an area and may carry a color. The
//! agent names tags by path (`Work::Design`); the app uses ids.

use super::*;

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tag {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hue: Option<u16>,
    pub rank: String,
    /// `Parent::Child`, for reading; the app derives it from the tree.
    pub path: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct TagPatch {
    pub id: Option<String>,
    pub parent_id: Field<Option<String>>,
    pub name: Field<String>,
    pub hue: Field<Option<u16>>,
    pub rank: Field<String>,
}

impl Resource for Tag {
    type Patch = TagPatch;
    const TABLE: &'static str = "tags";
    const EVENT: &'static str = "tag";
    fn id(&self) -> &str {
        &self.id
    }
    fn read(r: &Row<'_>) -> Result<Self> {
        Ok(Self {
            id: r.get("id")?,
            parent_id: r.get("parent_id")?,
            name: r.get("name")?,
            hue: r.get("hue")?,
            rank: r.get("rank")?,
            path: String::new(),
            created_at: r.get("created_at")?,
            updated_at: r.get("updated_at")?,
        })
    }
    fn hydrate(&mut self, db: &Connection) -> Result<()> {
        self.path = db.query_row(
            "WITH RECURSIVE up(id,parent_id,name,depth) AS (
                SELECT id,parent_id,name,0 FROM tags WHERE id=?
                UNION ALL SELECT t.id,t.parent_id,t.name,depth+1 FROM tags t JOIN up ON t.id=up.parent_id
             ) SELECT group_concat(name,'::') FROM (SELECT name FROM up ORDER BY depth DESC)",
            [&self.id],
            |r| r.get(0),
        )?;
        Ok(())
    }
    fn save(&self, db: &Connection) -> Result<()> {
        ensure!(
            !self.name.is_empty() && !self.name.contains("::") && self.name.trim() == self.name,
            "a tag name is non-empty text without ::"
        );
        ensure!(self.hue.is_none_or(|h| h < 360), "invalid hue");
        rank::validate(&self.rank)?;
        db.execute(
            "INSERT INTO tags VALUES(?,?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET
                parent_id=excluded.parent_id, name=excluded.name, hue=excluded.hue,
                rank=excluded.rank, updated_at=excluded.updated_at",
            params![
                self.id,
                self.parent_id,
                self.name,
                self.hue,
                self.rank,
                self.created_at,
                self.updated_at
            ],
        )
        .map_err(|e| unique(e, "a tag with this name or rank already exists here"))?;
        Ok(())
    }
    fn apply(
        db: &Connection,
        _: &mut Vec<V>,
        _: &Clock,
        prev: Option<Self>,
        p: TagPatch,
    ) -> Result<Self> {
        let ms = now();
        let created = prev.is_none();
        let mut t = match prev {
            Some(t) => t,
            None => Self {
                id: new_id(db, "tags", p.id)?,
                parent_id: None,
                name: String::new(),
                hue: None,
                rank: String::new(),
                path: String::new(),
                created_at: ms,
                updated_at: ms,
            },
        };
        let moved = p.parent_id.is_set();
        p.parent_id.apply(&mut t.parent_id);
        if let Field::Set(name) = p.name {
            t.name = name.trim().to_owned();
        }
        p.hue.apply(&mut t.hue);
        if let Some(parent) = &t.parent_id {
            let cycle: bool = db.query_row(
                "WITH RECURSIVE up(id) AS (SELECT ? UNION SELECT parent_id FROM tags JOIN up ON tags.id=up.id)
                 SELECT EXISTS(SELECT 1 FROM up WHERE id=?)",
                params![parent, t.id],
                |r| r.get(0),
            )?;
            ensure!(!cycle, "a tag cannot be nested in itself");
            find::<Tag>(db, parent)?;
        }
        match p.rank {
            Field::Set(r) => t.rank = r,
            Field::Keep if created || moved => {
                t.rank = last_rank(db, "tags", "parent_id IS ?", [&t.parent_id])?
            }
            Field::Keep => {}
        }
        t.updated_at = ms;
        Ok(t)
    }
    fn deleting(&self, db: &Connection, events: &mut Vec<V>) -> Result<()> {
        // The tag and its descendants leave every record they were on.
        let subtree = "WITH RECURSIVE sub(id) AS (SELECT ?1 UNION SELECT tags.id FROM tags JOIN sub ON tags.parent_id=sub.id)";
        let tasks: Vec<String> = db
            .prepare(&format!(
                "{subtree} SELECT DISTINCT task_id FROM task_tags WHERE tag_id IN sub"
            ))?
            .query_map([&self.id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let links: Vec<String> = db
            .prepare(&format!(
                "{subtree} SELECT DISTINCT link_id FROM link_tags WHERE tag_id IN sub"
            ))?
            .query_map([&self.id], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        db.execute(
            &format!("{subtree} DELETE FROM task_tags WHERE tag_id IN sub"),
            [&self.id],
        )?;
        db.execute(
            &format!("{subtree} DELETE FROM link_tags WHERE tag_id IN sub"),
            [&self.id],
        )?;
        db.execute(
            &format!("{subtree} DELETE FROM entry_tags WHERE tag_id IN sub"),
            [&self.id],
        )?;
        for id in tasks {
            find::<Task>(db, &id)?.emit(events, "updated");
        }
        for id in links {
            find::<links::Link>(db, &id)?.emit(events, "updated");
        }
        events.push(json!({"type":"entries"}));
        Ok(())
    }
}

/// Turns a uniqueness violation into a readable error.
pub(super) fn unique(e: rusqlite::Error, message: &str) -> anyhow::Error {
    match e {
        rusqlite::Error::SqliteFailure(f, _)
            if f.extended_code == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE =>
        {
            anyhow::anyhow!("{message}")
        }
        e => e.into(),
    }
}

pub fn list(db: &Connection) -> Result<Vec<Tag>> {
    select(db, "ORDER BY rank", [])
}

/// The id of the tag at `path`, creating missing tags along the way.
pub fn resolve(db: &Connection, events: &mut Vec<V>, clock: &Clock, path: &str) -> Result<String> {
    let mut parent: Option<String> = None;
    for name in path.split("::").map(str::trim) {
        ensure!(!name.is_empty(), "invalid tag {path}");
        let found: Option<String> = db
            .query_row(
                "SELECT id FROM tags WHERE parent_id IS ? AND name=?",
                params![parent, name],
                |r| r.get(0),
            )
            .optional()?;
        parent = Some(match found {
            Some(id) => id,
            None => {
                let patch = TagPatch {
                    parent_id: Field::Set(parent.clone()),
                    name: Field::Set(name.into()),
                    ..Default::default()
                };
                write::<Tag>(db, events, clock, None, patch)?.id
            }
        });
    }
    parent.context("empty tag")
}

/// The id of an existing tag at `path`.
pub fn lookup(db: &Connection, path: &str) -> Result<String> {
    let mut parent: Option<String> = None;
    for name in path.split("::").map(str::trim) {
        parent = Some(
            db.query_row(
                "SELECT id FROM tags WHERE parent_id IS ? AND name=?",
                params![parent, name],
                |r| r.get(0),
            )
            .optional()?
            .with_context(|| format!("no tag {path}"))?,
        );
    }
    parent.context("empty tag")
}

/// Paths of tag ids, for the agent.
pub fn paths(db: &Connection, ids: &[String]) -> Result<Vec<String>> {
    ids.iter().map(|id| Ok(find::<Tag>(db, id)?.path)).collect()
}
