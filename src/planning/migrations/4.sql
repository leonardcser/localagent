CREATE TABLE projects (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL CHECK(trim(title)<>''),
    description TEXT,
    icon TEXT NOT NULL,
    hue INTEGER CHECK(hue BETWEEN 0 AND 359),
    tag_id TEXT REFERENCES tags(id) ON DELETE SET NULL,
    status TEXT NOT NULL CHECK(status IN ('active','paused','done')),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    closed_at INTEGER,
    CHECK((status='done')=(closed_at IS NOT NULL))
) STRICT;
CREATE TABLE notes (
    id TEXT PRIMARY KEY,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    text TEXT NOT NULL CHECK(trim(text)<>''),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;
CREATE INDEX note_project ON notes(project_id) WHERE project_id IS NOT NULL;

ALTER TABLE tasks ADD COLUMN project_id TEXT REFERENCES projects(id) ON DELETE SET NULL;
CREATE INDEX task_project ON tasks(project_id) WHERE project_id IS NOT NULL;

-- Projects own time blocks and sessions: both tables are rebuilt with the
-- new owner in their checks.
CREATE TABLE entries_new (
    id TEXT PRIMARY KEY,
    calendar_id TEXT NOT NULL REFERENCES calendars(id) ON DELETE CASCADE,
    task_id TEXT REFERENCES tasks(id) ON DELETE CASCADE,
    habit_id TEXT REFERENCES habits(id) ON DELETE CASCADE,
    project_id TEXT REFERENCES projects(id) ON DELETE CASCADE,
    title TEXT CHECK(trim(title)<>''),
    notes TEXT,
    location TEXT,
    start_on TEXT,
    end_on TEXT,
    start_at INTEGER,
    end_at INTEGER,
    tz TEXT,
    rrule TEXT,
    status TEXT NOT NULL CHECK(status IN ('confirmed','tentative','cancelled')),
    busy INTEGER NOT NULL,
    reminders TEXT NOT NULL CHECK(json_type(reminders)='array'),
    uid TEXT,
    first_at INTEGER NOT NULL,
    last_at INTEGER,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK((task_id IS NOT NULL)+(habit_id IS NOT NULL)+(project_id IS NOT NULL)+(title IS NOT NULL)=1),
    CHECK((start_on IS NOT NULL AND end_on>start_on AND start_at IS NULL AND end_at IS NULL)
       OR (start_at IS NOT NULL AND end_at>start_at AND start_on IS NULL AND end_on IS NULL)),
    CHECK(title IS NOT NULL OR start_at IS NOT NULL)
) STRICT;
INSERT INTO entries_new(id,calendar_id,task_id,habit_id,title,notes,location,start_on,end_on,
    start_at,end_at,tz,rrule,status,busy,reminders,uid,first_at,last_at,created_at,updated_at)
SELECT id,calendar_id,task_id,habit_id,title,notes,location,start_on,end_on,
    start_at,end_at,tz,rrule,status,busy,reminders,uid,first_at,last_at,created_at,updated_at
FROM entries;
DROP TABLE entries;
ALTER TABLE entries_new RENAME TO entries;
CREATE INDEX entry_range ON entries(first_at,last_at);
CREATE INDEX entry_task ON entries(task_id) WHERE task_id IS NOT NULL;
CREATE INDEX entry_habit ON entries(habit_id) WHERE habit_id IS NOT NULL;
CREATE INDEX entry_project ON entries(project_id) WHERE project_id IS NOT NULL;
CREATE UNIQUE INDEX entry_uid ON entries(calendar_id,uid) WHERE uid IS NOT NULL;

CREATE TABLE sessions_new (
    id TEXT PRIMARY KEY,
    task_id TEXT REFERENCES tasks(id) ON DELETE SET NULL,
    habit_id TEXT REFERENCES habits(id) ON DELETE SET NULL,
    goal_id TEXT REFERENCES goals(id) ON DELETE SET NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    entry_id TEXT REFERENCES entries(id) ON DELETE SET NULL,
    title TEXT CHECK(trim(title)<>''),
    note TEXT,
    start_at INTEGER NOT NULL,
    end_at INTEGER CHECK(end_at>start_at),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK((task_id IS NOT NULL)+(habit_id IS NOT NULL)+(goal_id IS NOT NULL)+(project_id IS NOT NULL)<=1)
) STRICT;
INSERT INTO sessions_new(id,task_id,habit_id,goal_id,entry_id,title,note,start_at,end_at,
    created_at,updated_at)
SELECT id,task_id,habit_id,goal_id,entry_id,title,note,start_at,end_at,created_at,updated_at
FROM sessions;
DROP TABLE sessions;
ALTER TABLE sessions_new RENAME TO sessions;
CREATE INDEX session_start ON sessions(start_at);
CREATE UNIQUE INDEX session_running ON sessions(end_at IS NULL) WHERE end_at IS NULL;
