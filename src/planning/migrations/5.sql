ALTER TABLE links ADD COLUMN project_id TEXT REFERENCES projects(id) ON DELETE SET NULL;
CREATE INDEX link_project ON links(project_id) WHERE project_id IS NOT NULL;

CREATE TABLE project_images (
    project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
    type TEXT NOT NULL,
    data BLOB NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT;

CREATE TABLE site_icons (
    site TEXT PRIMARY KEY,
    type TEXT,
    data BLOB,
    fetched_at INTEGER NOT NULL,
    CHECK((type IS NULL)=(data IS NULL))
) STRICT;
