package db

import (
	"database/sql"
	"path/filepath"
	"testing"

	_ "modernc.org/sqlite"
)

// TestMigrateFlagTasks runs migration 6 on a database at version 5.
func TestMigrateFlagTasks(t *testing.T) {
	path := filepath.Join(t.TempDir(), "v5.db")
	old, err := sql.Open("sqlite", path+"?_pragma=foreign_keys(1)")
	if err != nil {
		t.Fatal(err)
	}
	if _, err := old.Exec(`CREATE TABLE schema_version (version INTEGER NOT NULL)`); err != nil {
		t.Fatal(err)
	}
	for _, m := range migrations[:5] {
		tx, _ := old.Begin()
		if err := m.up(tx); err != nil {
			t.Fatalf("migration %d: %v", m.version, err)
		}
		tx.Exec(`INSERT INTO schema_version (version) VALUES (?)`, m.version)
		tx.Commit()
	}
	for _, stmt := range []string{
		`INSERT INTO tasks (id, title, status, priority, sort_order, created_at_ms, updated_at_ms) VALUES
			('a', 'High', 'todo', 'high', 1, 1, 1),
			('b', 'Medium', 'doing', 'medium', 2, 2, 2),
			('c', 'Done high', 'done', 'high', 3, 3, 3),
			('d', 'None', 'todo', '', 4, 4, 4)`,
		`INSERT INTO blocks (id, task_id, start_at_ms, end_at_ms, created_at_ms) VALUES ('blk', 'a', 1, 2, 1)`,
		`INSERT INTO links (id, url, created_at_ms, updated_at_ms) VALUES ('l1', 'https://example.com', 1, 1)`,
	} {
		if _, err := old.Exec(stmt); err != nil {
			t.Fatal(err)
		}
	}
	old.Close()

	database, err := Open(path)
	if err != nil {
		t.Fatal(err)
	}
	defer database.Close()

	flagged := map[string]bool{}
	rows, err := database.Query(`SELECT id, flagged, url, status FROM tasks`)
	if err != nil {
		t.Fatal(err)
	}
	for rows.Next() {
		var id, url, status string
		var f bool
		rows.Scan(&id, &f, &url, &status)
		flagged[id] = f
		if url != "" {
			t.Errorf("task %s url = %q", id, url)
		}
		if id == "b" && status != "doing" {
			t.Errorf("status of b = %q", status)
		}
	}
	rows.Close()
	if !flagged["a"] || flagged["b"] || !flagged["c"] || flagged["d"] {
		t.Errorf("flagged = %v", flagged)
	}
	if _, err := database.Exec(`SELECT priority FROM tasks`); err == nil {
		t.Error("priority column still exists")
	}
	for _, table := range []string{"blocks", "links"} {
		var n int
		database.QueryRow(`SELECT COUNT(*) FROM ` + table).Scan(&n)
		if n != 1 {
			t.Errorf("%s rows = %d, want 1", table, n)
		}
	}
}
