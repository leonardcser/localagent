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
-- Days a task is one of the day's few focus tasks.
CREATE TABLE task_focus (
    task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    day TEXT NOT NULL,
    PRIMARY KEY(task_id,day)
) STRICT, WITHOUT ROWID;
CREATE INDEX task_focus_day ON task_focus(day);
ALTER TABLE tasks ADD COLUMN goal_id TEXT REFERENCES goals(id) ON DELETE SET NULL;
CREATE INDEX task_goal ON tasks(goal_id) WHERE goal_id IS NOT NULL;
ALTER TABLE habits ADD COLUMN goal_id TEXT REFERENCES goals(id) ON DELETE SET NULL;
CREATE INDEX habit_goal ON habits(goal_id) WHERE goal_id IS NOT NULL;
-- Time actually spent, on a task, habit or goal or on something unplanned
-- (title), optionally in the block it was planned in. end_at is NULL while it
-- runs, and only one runs at a time.
CREATE TABLE sessions (
    id TEXT PRIMARY KEY,
    task_id TEXT REFERENCES tasks(id) ON DELETE SET NULL,
    habit_id TEXT REFERENCES habits(id) ON DELETE SET NULL,
    goal_id TEXT REFERENCES goals(id) ON DELETE SET NULL,
    entry_id TEXT REFERENCES entries(id) ON DELETE SET NULL,
    title TEXT CHECK(trim(title)<>''),
    note TEXT,
    start_at INTEGER NOT NULL,
    end_at INTEGER CHECK(end_at>start_at),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK((task_id IS NOT NULL)+(habit_id IS NOT NULL)+(goal_id IS NOT NULL)<=1)
) STRICT;
CREATE INDEX session_start ON sessions(start_at);
CREATE UNIQUE INDEX session_running ON sessions(end_at IS NULL) WHERE end_at IS NULL;
