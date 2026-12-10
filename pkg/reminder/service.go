package reminder

import (
	"database/sql"
	"encoding/json"
	"strings"
	"time"

	"localagent/pkg/logger"
	"localagent/pkg/todo"
)

// Notifier delivers a reminder that a task is due (when: "now", "in 1 hour").
type Notifier interface {
	Remind(taskID, title, when string)
}

// maxLateness bounds how late a reminder missed while the gateway was down is
// still delivered.
const maxLateness = 24 * time.Hour

// dayLevelOffsets are offsets that make sense for date-only dues (no time component).
var dayLevelOffsets = map[string]bool{
	"0": true, "1d": true, "2d": true, "1w": true,
}

type taskRow struct {
	id        string
	title     string
	due       string
	reminders string
}

type Service struct {
	db     *sql.DB
	notify Notifier
	stop   chan struct{}
	done   chan struct{}
}

func NewService(db *sql.DB, notify Notifier) *Service {
	return &Service{db: db, notify: notify, stop: make(chan struct{}), done: make(chan struct{})}
}

func (s *Service) Start() {
	go func() {
		defer close(s.done)
		ticker := time.NewTicker(30 * time.Second)
		defer ticker.Stop()
		s.check(time.Now()) // run immediately on start
		for {
			select {
			case <-ticker.C:
				s.check(time.Now())
			case <-s.stop:
				return
			}
		}
	}()
	logger.Info("reminder service started")
}

// Stop ends the check loop and waits for a running check to finish.
func (s *Service) Stop() {
	close(s.stop)
	<-s.done
}

// check sends the reminders whose fire time passed since the previous check.
// A task moved to a time that already passed gets no reminder.
func (s *Service) check(now time.Time) {
	nowMs := now.UnixMilli()
	sinceMs := max(s.lastCheck(nowMs), nowMs-maxLateness.Milliseconds())

	rows, err := s.db.Query(
		`SELECT id, title, due, reminders FROM tasks
		 WHERE status != 'done' AND reminders != '[]' AND due != ''`,
	)
	if err != nil {
		logger.Error("reminder: query tasks: %v", err)
		return
	}

	var tasks []taskRow
	for rows.Next() {
		var t taskRow
		if err := rows.Scan(&t.id, &t.title, &t.due, &t.reminders); err != nil {
			continue
		}
		tasks = append(tasks, t)
	}
	rows.Close()

	for _, t := range tasks {
		dueTime, hasTime := parseDue(t.due, now.Location())
		if dueTime.IsZero() {
			continue
		}

		var reminderOffsets []string
		if err := json.Unmarshal([]byte(t.reminders), &reminderOffsets); err != nil {
			continue
		}

		for _, offsetKey := range reminderOffsets {
			dur, ok := todo.ReminderOffsets[offsetKey]
			if !ok {
				continue
			}
			// Skip sub-day offsets for date-only dues
			if !hasTime && !dayLevelOffsets[offsetKey] {
				continue
			}

			fireAtMs := dueTime.Add(-dur).UnixMilli()
			if fireAtMs <= sinceMs || fireAtMs > nowMs {
				continue
			}

			s.notify.Remind(t.id, t.title, humanizeOffset(offsetKey))
			logger.Info("reminder: sent %s for task %q (%s)", offsetKey, t.title, t.id)
		}
	}

	if _, err := s.db.Exec(
		`INSERT INTO reminder_checkpoint (id, checked_at_ms) VALUES (1, ?)
		 ON CONFLICT (id) DO UPDATE SET checked_at_ms = excluded.checked_at_ms`,
		nowMs,
	); err != nil {
		logger.Error("reminder: save checkpoint: %v", err)
	}
}

// lastCheck returns when reminders were last checked, or nowMs on the first run.
func (s *Service) lastCheck(nowMs int64) int64 {
	var ms int64
	if err := s.db.QueryRow(`SELECT checked_at_ms FROM reminder_checkpoint WHERE id = 1`).Scan(&ms); err != nil {
		return nowMs
	}
	return ms
}

func parseDue(due string, loc *time.Location) (time.Time, bool) {
	if strings.Contains(due, "T") {
		t, err := time.ParseInLocation("2006-01-02T15:04", due, loc)
		if err != nil {
			return time.Time{}, false
		}
		return t, true
	}
	t, err := time.ParseInLocation("2006-01-02", due, loc)
	if err != nil {
		return time.Time{}, false
	}
	// Default to 6am local time for date-only dues
	t = t.Add(6 * time.Hour)
	return t, false
}

func humanizeOffset(key string) string {
	switch key {
	case "0":
		return "now"
	case "15m":
		return "in 15 minutes"
	case "30m":
		return "in 30 minutes"
	case "1h":
		return "in 1 hour"
	case "2h":
		return "in 2 hours"
	case "1d":
		return "tomorrow"
	case "2d":
		return "in 2 days"
	case "1w":
		return "in 1 week"
	default:
		return "soon"
	}
}
