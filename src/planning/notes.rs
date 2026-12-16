//! Notes: thoughts and ideas, in a project or on their own. A note is kept
//! until it becomes a task or is deleted.

use super::tasks::TaskPatch;
use super::*;

#[derive(Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Note {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub text: String,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct NotePatch {
    pub id: Option<String>,
    pub project_id: Field<Option<String>>,
    pub text: Field<String>,
}

impl Resource for Note {
    type Patch = NotePatch;
    const TABLE: &'static str = "notes";
    const EVENT: &'static str = "note";
    fn id(&self) -> &str {
        &self.id
    }
    fn read(r: &Row<'_>) -> Result<Self> {
        Ok(Self {
            id: r.get("id")?,
            project_id: r.get("project_id")?,
            text: r.get("text")?,
            created_at: r.get("created_at")?,
            updated_at: r.get("updated_at")?,
        })
    }
    fn save(&self, db: &Connection) -> Result<()> {
        ensure!(!self.text.trim().is_empty(), "text required");
        db.execute(
            "INSERT INTO notes(id,project_id,text,created_at,updated_at) VALUES(?,?,?,?,?)
             ON CONFLICT(id) DO UPDATE SET
                project_id=excluded.project_id, text=excluded.text, updated_at=excluded.updated_at",
            params![
                self.id,
                self.project_id,
                self.text,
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
        p: NotePatch,
    ) -> Result<Self> {
        let ms = now();
        let mut n = match prev {
            Some(n) => n,
            None => Self {
                id: new_id(db, "notes", p.id)?,
                created_at: ms,
                ..Default::default()
            },
        };
        p.project_id.apply(&mut n.project_id);
        if let Field::Set(text) = p.text {
            n.text = text.trim().to_owned();
        }
        n.updated_at = ms;
        Ok(n)
    }
}

/// Notes, newest first.
pub fn list(db: &Connection) -> Result<Vec<Note>> {
    select(db, "ORDER BY created_at DESC,rowid DESC", [])
}

/// Turns a note into a task in its project: the first line is the title and
/// the rest its notes. The note is gone after.
pub fn to_task(db: &Connection, events: &mut Vec<V>, clock: &Clock, id: &str) -> Result<Task> {
    let note = remove::<Note>(db, events, id)?;
    let text = note.text.trim();
    let (title, rest) = text.split_once('\n').unwrap_or((text, ""));
    let patch = TaskPatch {
        title: Field::Set(title.trim().to_owned()),
        notes: Field::Set(Some(rest.trim().to_owned())),
        project_id: Field::Set(note.project_id),
        ..Default::default()
    };
    write::<Task>(db, events, clock, None, patch)
}
