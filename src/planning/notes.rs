//! Notes: thoughts and ideas, in a project or on their own. A note is kept
//! until it becomes a task or is deleted.

use super::projects::Project;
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
/// the rest its notes. Titles hold no mentions, so a first line with some
/// stays in the notes too. The note is gone after, and mentions of it point
/// to the task.
pub fn to_task(db: &Connection, events: &mut Vec<V>, clock: &Clock, id: &str) -> Result<Task> {
    let note = remove::<Note>(db, events, id)?;
    let text = note.text.trim();
    let (first, rest) = text.split_once('\n').unwrap_or((text, ""));
    let title = plain_text(first);
    let notes = if title == first { rest } else { text };
    let patch = TaskPatch {
        title: Field::Set(title.trim().to_owned()),
        notes: Field::Set(Some(notes.trim().to_owned())),
        project_id: Field::Set(note.project_id),
        ..Default::default()
    };
    let task = write::<Task>(db, events, clock, None, patch)?;
    let (from, to) = (format!("](note:{id})"), format!("](task:{})", task.id));
    retarget::<Task>(db, events, "notes", &from, &to)?;
    retarget::<Note>(db, events, "text", &from, &to)?;
    retarget::<Project>(db, events, "description", &from, &to)?;
    Ok(task)
}

/// Text with each mention, `[label](task:id)`, as its label.
fn plain_text(text: &str) -> String {
    let is_ref = |target: &str| {
        target.split_once(':').is_some_and(|(kind, id)| {
            matches!(kind, "task" | "note" | "project")
                && id.len() == 16
                && id.bytes().all(|b| b.is_ascii_hexdigit())
        })
    };
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once("](") {
        match (before.rsplit_once('['), after.split_once(')')) {
            (Some((lead, label)), Some((target, tail))) if is_ref(target) => {
                out.extend([lead, label]);
                rest = tail;
            }
            _ => {
                out.extend([before, "]("]);
                rest = after;
            }
        }
    }
    out + rest
}

/// Replaces `from` with `to` in `column` of every `R` that holds it.
fn retarget<R: Resource>(
    db: &Connection,
    events: &mut Vec<V>,
    column: &str,
    from: &str,
    to: &str,
) -> Result<()> {
    let table = R::TABLE;
    let ids: Vec<String> = db
        .prepare(&format!(
            "UPDATE {table} SET {column}=replace({column},?1,?2) WHERE instr({column},?1) RETURNING id"
        ))?
        .query_map([from, to], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in ids {
        find::<R>(db, &id)?.emit(events, "updated");
    }
    Ok(())
}
