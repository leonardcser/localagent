//! The link library: bookmarks with notes and tags, some for a project.

use super::*;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Link {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub notes: Option<String>,
    pub tag_ids: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct LinkPatch {
    pub id: Option<String>,
    pub project_id: Field<Option<String>>,
    pub url: Field<String>,
    pub title: Field<Option<String>>,
    pub notes: Field<Option<String>>,
    pub tag_ids: Field<Vec<String>>,
}

impl Resource for Link {
    type Patch = LinkPatch;
    const TABLE: &'static str = "links";
    const EVENT: &'static str = "link";
    fn id(&self) -> &str {
        &self.id
    }
    fn read(r: &Row<'_>) -> Result<Self> {
        Ok(Self {
            id: r.get("id")?,
            project_id: r.get("project_id")?,
            url: r.get("url")?,
            title: r.get("title")?,
            notes: r.get("notes")?,
            tag_ids: vec![],
            created_at: r.get("created_at")?,
            updated_at: r.get("updated_at")?,
        })
    }
    fn hydrate(&mut self, db: &Connection) -> Result<()> {
        self.tag_ids = tags_of(db, "link", &self.id)?;
        Ok(())
    }
    fn save(&self, db: &Connection) -> Result<()> {
        ensure!(
            matches!(reqwest::Url::parse(&self.url)?.scheme(), "http" | "https"),
            "invalid URL"
        );
        db.execute(
            "INSERT INTO links(id,project_id,url,title,notes,created_at,updated_at)
             VALUES(?,?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET
                project_id=excluded.project_id, url=excluded.url, title=excluded.title,
                notes=excluded.notes, updated_at=excluded.updated_at",
            params![
                self.id,
                self.project_id,
                self.url,
                self.title,
                self.notes,
                self.created_at,
                self.updated_at
            ],
        )?;
        set_tags(db, "link", &self.id, &self.tag_ids)
    }
    fn apply(
        db: &Connection,
        _: &mut Vec<V>,
        _: &Clock,
        prev: Option<Self>,
        p: LinkPatch,
    ) -> Result<Self> {
        let ms = now();
        let mut l = match prev {
            Some(l) => l,
            None => Self {
                id: new_id(db, "links", p.id)?,
                created_at: ms,
                ..Default::default()
            },
        };
        if let Field::Set(url) = p.url {
            l.url = url.trim().to_owned();
        }
        p.project_id.apply(&mut l.project_id);
        p.title.text(&mut l.title);
        p.notes.text(&mut l.notes);
        p.tag_ids.apply(&mut l.tag_ids);
        l.updated_at = ms;
        Ok(l)
    }
}

/// Links, newest first; with a tag, those under it; with a project, its
/// links ("none": those without one).
pub fn list(db: &Connection, tag: Option<&str>, project: Option<&str>) -> Result<Vec<Link>> {
    select(
        db,
        "WHERE (?1 IS NULL OR id IN (
            WITH RECURSIVE sub(id) AS (SELECT ?1 UNION SELECT tags.id FROM tags JOIN sub ON tags.parent_id=sub.id)
            SELECT link_id FROM link_tags WHERE tag_id IN sub))
           AND (?2 IS NULL OR ifnull(project_id,'none')=?2)
         ORDER BY created_at DESC,rowid DESC",
        params![tag, project],
    )
}
