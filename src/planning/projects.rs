//! Projects: ongoing work without a deadline, such as an app or a garden.
//! Tasks, notes, links, time blocks and sessions belong to one, a subtask
//! through its parent. A project may show a picture instead of its icon.

use super::favicons::{self, Image};
use super::links::Link;
use super::notes::Note;
use super::*;

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Active,
    /// On hold: kept, but not being worked on now.
    Paused,
    Done,
}
impl Status {
    fn as_str(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Paused => "paused",
            Self::Done => "done",
        }
    }
}

#[derive(Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub title: String,
    /// What it is and why, in Markdown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub icon: String,
    /// When its picture was last set, which also names that version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<i64>,
    /// Its color; without one it takes its icon's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hue: Option<u16>,
    /// The area it belongs to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag_id: Option<String>,
    pub status: Status,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed_at: Option<i64>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct ProjectPatch {
    pub id: Option<String>,
    pub title: Field<String>,
    pub description: Field<Option<String>>,
    pub icon: Field<String>,
    pub hue: Field<Option<u16>>,
    pub tag_id: Field<Option<String>>,
    pub status: Field<Status>,
}

impl Resource for Project {
    type Patch = ProjectPatch;
    const TABLE: &'static str = "projects";
    const EVENT: &'static str = "project";
    fn id(&self) -> &str {
        &self.id
    }
    fn read(r: &Row<'_>) -> Result<Self> {
        Ok(Self {
            id: r.get("id")?,
            title: r.get("title")?,
            description: r.get("description")?,
            icon: r.get("icon")?,
            hue: r.get("hue")?,
            tag_id: r.get("tag_id")?,
            status: serde_json::from_value(V::String(r.get("status")?))?,
            created_at: r.get("created_at")?,
            updated_at: r.get("updated_at")?,
            closed_at: r.get("closed_at")?,
            image: None,
        })
    }
    fn hydrate(&mut self, db: &Connection) -> Result<()> {
        self.image = db
            .query_row(
                "SELECT updated_at FROM project_images WHERE project_id=?",
                [&self.id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(())
    }
    fn save(&self, db: &Connection) -> Result<()> {
        ensure!(!self.title.trim().is_empty(), "title required");
        ensure!(
            super::ICONS.contains(&self.icon.as_str()),
            "unknown icon {}",
            self.icon
        );
        ensure!(self.hue.is_none_or(|h| h < 360), "invalid hue");
        db.execute(
            "INSERT INTO projects(id,title,description,icon,hue,tag_id,status,created_at,updated_at,closed_at)
             VALUES(?,?,?,?,?,?,?,?,?,?) ON CONFLICT(id) DO UPDATE SET
                title=excluded.title, description=excluded.description, icon=excluded.icon,
                hue=excluded.hue, tag_id=excluded.tag_id, status=excluded.status,
                updated_at=excluded.updated_at, closed_at=excluded.closed_at",
            params![
                self.id,
                self.title.trim(),
                self.description,
                self.icon,
                self.hue,
                self.tag_id,
                self.status.as_str(),
                self.created_at,
                self.updated_at,
                self.closed_at,
            ],
        )?;
        Ok(())
    }
    fn apply(
        db: &Connection,
        events: &mut Vec<V>,
        _: &Clock,
        prev: Option<Self>,
        p: ProjectPatch,
    ) -> Result<Self> {
        let ms = now();
        let mut project = match prev {
            Some(project) => project,
            None => Self {
                id: new_id(db, "projects", p.id)?,
                icon: "work".into(),
                created_at: ms,
                ..Default::default()
            },
        };
        p.title.apply(&mut project.title);
        p.description.text(&mut project.description);
        p.icon.apply(&mut project.icon);
        p.hue.apply(&mut project.hue);
        p.tag_id.apply(&mut project.tag_id);
        let was = project.status;
        p.status.apply(&mut project.status);
        if project.status != Status::Done {
            project.closed_at = None;
        } else if was != Status::Done || project.closed_at.is_none() {
            project.closed_at = Some(ms);
        }
        // Work stops with the project.
        if project.status != Status::Active {
            sessions::stop_for(db, events, Owner::Project, &project.id, ms)?;
        }
        project.updated_at = ms;
        Ok(project)
    }
    /// Its tasks, notes and links stay without it, as does time spent on it;
    /// its time blocks and picture go with it.
    fn deleting(&self, db: &Connection, events: &mut Vec<V>) -> Result<()> {
        for mut l in select::<Link>(db, "WHERE project_id=?", [&self.id])? {
            l.project_id = None;
            l.updated_at = now();
            l.save(db)?;
            l.emit(events, "updated");
        }
        for mut t in select::<Task>(db, "WHERE project_id=?", [&self.id])? {
            t.project_id = None;
            t.updated_at = now();
            t.save(db)?;
            t.emit(events, "updated");
        }
        for mut n in select::<Note>(db, "WHERE project_id=?", [&self.id])? {
            n.project_id = None;
            n.updated_at = now();
            n.save(db)?;
            n.emit(events, "updated");
        }
        sessions::owner_deleted(db, events, Owner::Project, &self.id)?;
        entries::owner_deleted(db, events, Owner::Project, &self.id)
    }
}

/// Sets (or with None removes) a project's picture: a PNG, JPEG, GIF, WebP
/// or ICO image of at most 512 KB.
pub fn set_image(s: &Store, id: &str, image: Option<Image>) -> Result<Project> {
    if let Some((kind, data)) = &image {
        ensure!(
            data.len() <= favicons::MAX_BYTES,
            "the picture is over 512 KB"
        );
        ensure!(
            favicons::sniff(data) == Some(kind.as_str()),
            "use a PNG, JPEG, GIF, WebP or ICO picture"
        );
    }
    s.transaction(|db, events| {
        let mut p = find::<Project>(db, id)?;
        match &image {
            Some((kind, data)) => db.execute(
                "INSERT OR REPLACE INTO project_images(project_id,type,data,updated_at) VALUES(?,?,?,?)",
                params![id, kind, data, now()],
            )?,
            None => db.execute("DELETE FROM project_images WHERE project_id=?", [id])?,
        };
        p.updated_at = now();
        p.save(db)?;
        p.hydrate(db)?;
        p.emit(events, "updated");
        Ok(p)
    })
}

/// A project's picture.
pub fn image(db: &Connection, id: &str) -> Result<Option<Image>> {
    Ok(db
        .query_row(
            "SELECT type,data FROM project_images WHERE project_id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?)
}

/// Projects by title.
pub fn list(db: &Connection) -> Result<Vec<Project>> {
    select(db, "ORDER BY title COLLATE NOCASE", [])
}

/// The project a task belongs to: its own, else its parent's.
pub(super) const TASK_PROJECT: &str =
    "coalesce(t.project_id,(SELECT project_id FROM tasks WHERE id=t.parent_id))";

/// How far a project has come: its tasks open and done, its notes, and the
/// milliseconds of sessions on it and its tasks, a running one until now.
pub struct Summary {
    pub open: i64,
    pub done: i64,
    pub notes: i64,
    pub spent: i64,
}
pub fn summary(db: &Connection, id: &str) -> Result<Summary> {
    let (open, done): (i64, i64) = db.query_row(
        &format!(
            "SELECT count(*) FILTER (WHERE t.closed_at IS NULL), count(*) FILTER (WHERE t.status='done')
             FROM tasks t WHERE {TASK_PROJECT}=?"
        ),
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let notes = db.query_row("SELECT count(*) FROM notes WHERE project_id=?", [id], |r| {
        r.get(0)
    })?;
    let spent: Option<i64> = db.query_row(
        &format!(
            "SELECT sum(coalesce(s.end_at,?2)-s.start_at) FROM sessions s LEFT JOIN tasks t ON t.id=s.task_id
             WHERE coalesce(s.project_id,{TASK_PROJECT})=?1"
        ),
        params![id, now()],
        |r| r.get(0),
    )?;
    Ok(Summary {
        open,
        done,
        notes,
        spent: spent.unwrap_or(0).max(0),
    })
}

/// The active projects, for the agent to know what the user works on.
pub fn context(db: &Connection) -> Result<String> {
    let mut lines = vec![];
    for p in list(db)?.iter().filter(|p| p.status == Status::Active) {
        let s = summary(db, &p.id)?;
        let mut line = format!(
            "- {} (id {}): {} open tasks, {} notes",
            p.title, p.id, s.open, s.notes
        );
        if let Some(d) = &p.description {
            line.push_str(&format!(". {}", d.lines().next().unwrap_or_default()));
        }
        lines.push(line);
    }
    if lines.is_empty() {
        return Ok(String::new());
    }
    Ok(format!(
        "\nActive projects (file related tasks and notes under them):\n{}",
        lines.join("\n")
    ))
}
