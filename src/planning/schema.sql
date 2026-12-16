-- Conventions: *_at is a UTC moment in ms, *_on and day are YYYY-MM-DD days,
-- ranges end exclusively, NULL means absent, and rank orders siblings
-- (fractional index keys, see rank.rs).

CREATE TABLE tags (
    id TEXT PRIMARY KEY,
    parent_id TEXT REFERENCES tags(id) ON DELETE CASCADE,
    name TEXT NOT NULL COLLATE NOCASE CHECK(name<>'' AND name=trim(name) AND instr(name,'::')=0),
    hue INTEGER CHECK(hue BETWEEN 0 AND 359),
    rank TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;
CREATE UNIQUE INDEX tag_name ON tags(ifnull(parent_id,''),name);
CREATE UNIQUE INDEX tag_rank ON tags(ifnull(parent_id,''),rank);

-- Ongoing work without a deadline. Tasks, notes, time blocks and sessions
-- belong to one; a subtask through its parent.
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
-- A project's own picture (an upload or a site's icon), shown instead of its
-- icon.
CREATE TABLE project_images (
    project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
    type TEXT NOT NULL,
    data BLOB NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;

-- Thoughts and ideas, in a project or on their own, kept until they become a
-- task or are deleted.
CREATE TABLE notes (
    id TEXT PRIMARY KEY,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    text TEXT NOT NULL CHECK(trim(text)<>''),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;
CREATE INDEX note_project ON notes(project_id) WHERE project_id IS NOT NULL;

-- What the user works toward over a period. horizon only groups goals: the
-- period is always start_on to end_on.
CREATE TABLE goals (
    id TEXT PRIMARY KEY,
    parent_id TEXT REFERENCES goals(id) ON DELETE SET NULL,
    title TEXT NOT NULL CHECK(trim(title)<>''),
    icon TEXT NOT NULL,
    hue INTEGER CHECK(hue BETWEEN 0 AND 359),
    horizon TEXT NOT NULL CHECK(horizon IN ('week','month','quarter','year','custom')),
    start_on TEXT NOT NULL,
    end_on TEXT NOT NULL CHECK(end_on>start_on),
    why TEXT,
    done_when TEXT,
    -- Progress: done or not, a number toward target, or linked tasks done.
    measure TEXT NOT NULL CHECK(measure IN ('done','number','tasks')),
    target REAL CHECK(target>0),
    unit TEXT,
    -- A stretch goal is a win at 70%; a committed one at 100%.
    stretch INTEGER NOT NULL,
    -- What could get in the way, and what the user will do then.
    obstacle TEXT,
    plan TEXT,
    tag_id TEXT REFERENCES tags(id) ON DELETE SET NULL,
    status TEXT NOT NULL CHECK(status IN ('active','achieved','dropped')),
    rank TEXT NOT NULL UNIQUE,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    closed_at INTEGER,
    CHECK((measure='number')=(target IS NOT NULL)),
    CHECK((status='active')=(closed_at IS NULL))
) STRICT;
-- Progress logged toward a number goal, per day.
CREATE TABLE goal_days (
    goal_id TEXT NOT NULL REFERENCES goals(id) ON DELETE CASCADE,
    day TEXT NOT NULL,
    amount REAL NOT NULL,
    PRIMARY KEY(goal_id,day)
) STRICT, WITHOUT ROWID;

CREATE TABLE tasks (
    id TEXT PRIMARY KEY,
    parent_id TEXT REFERENCES tasks(id),
    rank TEXT NOT NULL,
    title TEXT NOT NULL CHECK(trim(title)<>''),
    notes TEXT,
    url TEXT,
    status TEXT NOT NULL CHECK(status IN ('todo','doing','done','cancelled')),
    priority INTEGER NOT NULL CHECK(priority BETWEEN 0 AND 3),
    progress INTEGER CHECK(progress BETWEEN 0 AND 100),
    -- When the task is planned: a day, or a moment.
    due_on TEXT,
    due_at INTEGER,
    -- When it must be done by: a day, a moment, or the start of an event.
    deadline_on TEXT,
    deadline_at INTEGER,
    event_id TEXT REFERENCES entries(id) ON DELETE SET NULL,
    estimate_minutes INTEGER CHECK(estimate_minutes>0),
    rrule TEXT,
    repeat_from TEXT CHECK(repeat_from IN ('due','done')),
    -- Minutes before the planned moment.
    reminders TEXT NOT NULL CHECK(json_type(reminders)='array'),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    closed_at INTEGER,
    goal_id TEXT REFERENCES goals(id) ON DELETE SET NULL,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    CHECK(due_on IS NULL OR due_at IS NULL),
    CHECK((deadline_on IS NOT NULL)+(deadline_at IS NOT NULL)+(event_id IS NOT NULL)<=1),
    CHECK((rrule IS NULL)=(repeat_from IS NULL)),
    CHECK(rrule IS NULL OR due_on IS NOT NULL OR due_at IS NOT NULL),
    CHECK((status IN ('done','cancelled'))=(closed_at IS NOT NULL)),
    CHECK(progress IS NULL OR status='doing')
) STRICT;
CREATE UNIQUE INDEX task_rank ON tasks(ifnull(parent_id,''),rank);
CREATE INDEX task_open ON tasks(due_on,due_at) WHERE closed_at IS NULL;
CREATE INDEX task_event ON tasks(event_id) WHERE event_id IS NOT NULL;
CREATE INDEX task_goal ON tasks(goal_id) WHERE goal_id IS NOT NULL;
CREATE INDEX task_project ON tasks(project_id) WHERE project_id IS NOT NULL;
-- Days a task is one of the day's few focus tasks.
CREATE TABLE task_focus (
    task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    day TEXT NOT NULL,
    PRIMARY KEY(task_id,day)
) STRICT, WITHOUT ROWID;
CREATE INDEX task_focus_day ON task_focus(day);
-- Days a task was planned for and pushed back from.
CREATE TABLE task_postponements (
    task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    day TEXT NOT NULL,
    PRIMARY KEY(task_id,day)
) STRICT, WITHOUT ROWID;
CREATE TABLE task_tags (
    task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(task_id,tag_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX task_tag ON task_tags(tag_id);

CREATE TABLE calendar_accounts (
    id TEXT PRIMARY KEY,
    -- CalDAV server, e.g. https://caldav.icloud.com
    server TEXT NOT NULL,
    username TEXT NOT NULL,
    password TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;
-- Local calendars are edited here; caldav and ics calendars are read-only
-- copies refreshed from their url.
CREATE TABLE calendars (
    id TEXT PRIMARY KEY,
    rank TEXT NOT NULL UNIQUE,
    name TEXT NOT NULL CHECK(trim(name)<>''),
    hue INTEGER CHECK(hue BETWEEN 0 AND 359),
    source TEXT NOT NULL CHECK(source IN ('local','caldav','ics')),
    account_id TEXT REFERENCES calendar_accounts(id) ON DELETE CASCADE,
    url TEXT,
    visible INTEGER NOT NULL,
    -- What the source said last time (CalDAV ctag or HTTP ETag).
    sync_state TEXT,
    synced_at INTEGER,
    sync_error TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK((source='local')=(url IS NULL)),
    CHECK((source='caldav')=(account_id IS NOT NULL))
) STRICT;

-- An event has its own title; a time block belongs to a task, habit or
-- project.
CREATE TABLE entries (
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
    -- IANA zone a timed series repeats in; NULL is server time.
    tz TEXT,
    rrule TEXT,
    status TEXT NOT NULL CHECK(status IN ('confirmed','tentative','cancelled')),
    busy INTEGER NOT NULL,
    reminders TEXT NOT NULL CHECK(json_type(reminders)='array'),
    -- The iCalendar UID of an entry copied from a remote calendar.
    uid TEXT,
    -- Span of all occurrences for range queries; last_at NULL repeats forever.
    first_at INTEGER NOT NULL,
    last_at INTEGER,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK((task_id IS NOT NULL)+(habit_id IS NOT NULL)+(project_id IS NOT NULL)+(title IS NOT NULL)=1),
    CHECK((start_on IS NOT NULL AND end_on>start_on AND start_at IS NULL AND end_at IS NULL)
       OR (start_at IS NOT NULL AND end_at>start_at AND start_on IS NULL AND end_on IS NULL)),
    CHECK(title IS NOT NULL OR start_at IS NOT NULL)
) STRICT;
CREATE INDEX entry_range ON entries(first_at,last_at);
CREATE INDEX entry_task ON entries(task_id) WHERE task_id IS NOT NULL;
CREATE INDEX entry_habit ON entries(habit_id) WHERE habit_id IS NOT NULL;
CREATE INDEX entry_project ON entries(project_id) WHERE project_id IS NOT NULL;
CREATE UNIQUE INDEX entry_uid ON entries(calendar_id,uid) WHERE uid IS NOT NULL;
-- One occurrence of a series moved, changed or cancelled. recurrence_id is the
-- original start in iCalendar form (20260304 or 20260304T080000Z).
CREATE TABLE entry_overrides (
    entry_id TEXT NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
    recurrence_id TEXT NOT NULL,
    cancelled INTEGER NOT NULL,
    start_on TEXT,
    end_on TEXT,
    start_at INTEGER,
    end_at INTEGER,
    title TEXT,
    notes TEXT,
    location TEXT,
    PRIMARY KEY(entry_id,recurrence_id),
    CHECK((start_on IS NULL)=(end_on IS NULL) AND (start_at IS NULL)=(end_at IS NULL))
) STRICT, WITHOUT ROWID;
CREATE TABLE entry_tags (
    entry_id TEXT NOT NULL REFERENCES entries(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(entry_id,tag_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX entry_tag ON entry_tags(tag_id);

CREATE TABLE habits (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL CHECK(trim(title)<>''),
    negative INTEGER NOT NULL,
    -- A habit to quit: any slip ends its streak. Otherwise one is forgiven.
    quit INTEGER NOT NULL DEFAULT 0,
    start_on TEXT NOT NULL,
    -- Archived from this day on.
    end_on TEXT CHECK(end_on>=start_on),
    -- Days a week it is done, any days; weekdays are then the planned ones.
    weekly_goal INTEGER NOT NULL CHECK(weekly_goal BETWEEN 0 AND 7),
    weekdays INTEGER NOT NULL CHECK(weekdays BETWEEN 0 AND 127),
    -- Due this many days after it was last done, and until it is done again.
    every INTEGER NOT NULL DEFAULT 0 CHECK(every=0 OR every BETWEEN 2 AND 365),
    icon TEXT NOT NULL,
    hue INTEGER CHECK(hue BETWEEN 0 AND 359),
    amount_goal INTEGER NOT NULL CHECK(amount_goal BETWEEN 1 AND 1000000),
    amount_step INTEGER NOT NULL CHECK(amount_step BETWEEN 1 AND amount_goal),
    unit TEXT,
    rating INTEGER NOT NULL,
    segmented INTEGER NOT NULL,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    goal_id TEXT REFERENCES goals(id) ON DELETE SET NULL,
    CHECK(weekdays>0 OR weekly_goal>0)
) STRICT;
CREATE INDEX habit_goal ON habits(goal_id) WHERE goal_id IS NOT NULL;
-- The habit's places in the daily routine, one per time of day it is done.
CREATE TABLE habit_slots (
    habit_id TEXT NOT NULL REFERENCES habits(id) ON DELETE CASCADE,
    slot INTEGER NOT NULL CHECK(slot BETWEEN 0 AND 5),
    label TEXT,
    rank TEXT NOT NULL UNIQUE,
    -- Slots sharing a stack are done together, one after the other.
    stack TEXT,
    PRIMARY KEY(habit_id,slot)
) STRICT, WITHOUT ROWID;
-- A day's record. checked and missed hold one bit per slot: done at that time
-- of day, or let go for the day (a miss, decided early).
CREATE TABLE habit_days (
    habit_id TEXT NOT NULL REFERENCES habits(id) ON DELETE CASCADE,
    day TEXT NOT NULL,
    amount INTEGER NOT NULL CHECK(amount>=0),
    goal INTEGER NOT NULL CHECK(goal>0),
    checked INTEGER NOT NULL,
    missed INTEGER NOT NULL,
    PRIMARY KEY(habit_id,day)
) STRICT, WITHOUT ROWID;
-- Excused days: nothing counts, for one habit or (habit_id NULL) all of them.
CREATE TABLE days_off (
    id TEXT PRIMARY KEY,
    habit_id TEXT REFERENCES habits(id) ON DELETE CASCADE,
    start_on TEXT NOT NULL,
    end_on TEXT CHECK(end_on>start_on),
    note TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;
CREATE INDEX day_off_habit ON days_off(habit_id,start_on);

CREATE TABLE links (
    id TEXT PRIMARY KEY,
    project_id TEXT REFERENCES projects(id) ON DELETE SET NULL,
    url TEXT NOT NULL,
    title TEXT,
    notes TEXT,
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;
CREATE TABLE link_tags (
    link_id TEXT NOT NULL REFERENCES links(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY(link_id,tag_id)
) STRICT, WITHOUT ROWID;
CREATE INDEX link_tag ON link_tags(tag_id);
CREATE INDEX link_project ON links(project_id) WHERE project_id IS NOT NULL;

-- Websites' icons by site (an origin, or a GitHub owner), fetched once; a row
-- without data remembers a site that has none.
CREATE TABLE site_icons (
    site TEXT PRIMARY KEY,
    type TEXT,
    data BLOB,
    fetched_at INTEGER NOT NULL,
    CHECK((type IS NULL)=(data IS NULL))
) STRICT;

-- Time actually spent, on a task, habit, goal or project or on something
-- unplanned (title), optionally in the block it was planned in. end_at is NULL
-- while it runs, and only one runs at a time.
CREATE TABLE sessions (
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
CREATE INDEX session_start ON sessions(start_at);
CREATE UNIQUE INDEX session_running ON sessions(end_at IS NULL) WHERE end_at IS NULL;
