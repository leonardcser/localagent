package reminder

import (
	"path/filepath"
	"testing"
	"time"

	"localagent/pkg/db"
)

type recorder struct{ sent []string }

func (r *recorder) Remind(taskID, title, when string) {
	r.sent = append(r.sent, title+" "+when)
}

func newService(t *testing.T) (*Service, *recorder) {
	t.Helper()
	database, err := db.Open(filepath.Join(t.TempDir(), "test.db"))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { database.Close() })
	r := &recorder{}
	return NewService(database, r), r
}

func setDue(t *testing.T, s *Service, id, title, due string) {
	t.Helper()
	if _, err := s.db.Exec(
		`INSERT INTO tasks (id, title, due, reminders, created_at_ms, updated_at_ms)
		 VALUES (?, ?, ?, '["0"]', 0, 0)
		 ON CONFLICT (id) DO UPDATE SET due = excluded.due`,
		id, title, due,
	); err != nil {
		t.Fatal(err)
	}
}

func at(clock string) time.Time {
	t, _ := time.ParseInLocation("2006-01-02T15:04", clock, time.Local)
	return t
}

func assertSent(t *testing.T, r *recorder, want ...string) {
	t.Helper()
	if len(r.sent) != len(want) {
		t.Fatalf("sent %q, want %q", r.sent, want)
	}
	for i := range want {
		if r.sent[i] != want[i] {
			t.Fatalf("sent %q, want %q", r.sent, want)
		}
	}
}

func TestReminderFiresOnceWhenDueTimePasses(t *testing.T) {
	s, r := newService(t)
	setDue(t, s, "a", "Letter", "2026-12-10T19:00")

	s.check(at("2026-12-10T18:59"))
	s.check(at("2026-12-10T19:00"))
	s.check(at("2026-12-10T19:01"))

	assertSent(t, r, "Letter now")
}

func TestReminderSkipsTaskMovedToPastTime(t *testing.T) {
	s, r := newService(t)
	setDue(t, s, "a", "Letter", "2026-12-08T19:00")
	s.check(at("2026-12-10T22:20"))

	setDue(t, s, "a", "Letter", "2026-12-10T19:00")
	s.check(at("2026-12-10T22:21"))

	assertSent(t, r)
}

func TestReminderCatchesUpAfterDowntime(t *testing.T) {
	s, r := newService(t)
	setDue(t, s, "a", "Recent", "2026-12-10T19:00")
	setDue(t, s, "b", "Stale", "2026-12-09T08:00")

	s.check(at("2026-12-09T07:00"))
	s.check(at("2026-12-10T20:00"))

	assertSent(t, r, "Recent now")
}
