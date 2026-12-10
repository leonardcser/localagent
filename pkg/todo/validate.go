package todo

import (
	"errors"
	"fmt"
	"net/url"
	"slices"
	"strings"
	"time"

	"github.com/teambition/rrule-go"
)

// ErrNotFound reports that a task, block or link does not exist.
var ErrNotFound = errors.New("not found")

// InvalidError reports input that fails validation. Its message is meant for
// the caller (API client or model) and says how to fix the input.
type InvalidError struct{ Msg string }

func (e *InvalidError) Error() string { return e.Msg }

func invalid(format string, args ...any) error {
	return &InvalidError{Msg: fmt.Sprintf(format, args...)}
}

// Statuses are the states a task can be in.
var Statuses = []string{"todo", "doing", "done"}

// ReminderOffsets maps reminder keys to how long before the due time they fire.
var ReminderOffsets = map[string]time.Duration{
	"0":   0,
	"15m": 15 * time.Minute,
	"30m": 30 * time.Minute,
	"1h":  time.Hour,
	"2h":  2 * time.Hour,
	"1d":  24 * time.Hour,
	"2d":  48 * time.Hour,
	"1w":  7 * 24 * time.Hour,
}

const (
	dateLayout     = "2006-01-02"
	dateTimeLayout = "2006-01-02T15:04"
)

// normalizeTask trims and validates the user-editable fields of a task.
func normalizeTask(t *Task) error {
	t.Title = strings.TrimSpace(t.Title)
	if t.Title == "" {
		return invalid("title is required")
	}
	if t.Status == "" {
		t.Status = "todo"
		if t.Progress != nil {
			t.Status = "doing"
		}
	}
	if !slices.Contains(Statuses, t.Status) {
		return invalid("status must be one of %s", strings.Join(Statuses, ", "))
	}
	if t.Progress != nil {
		if *t.Progress < 0 || *t.Progress > 100 {
			return invalid("progress must be a percentage from 0 to 100, got %d", *t.Progress)
		}
		if t.Status != "doing" {
			return invalid("progress is only for tasks in progress (status doing)")
		}
	}
	t.URL = strings.TrimSpace(t.URL)
	if t.URL != "" && !absoluteURL(t.URL) {
		return invalid("url must be an absolute URL such as https://example.com")
	}
	t.Due = strings.TrimSpace(t.Due)
	if t.Due != "" && !validDue(t.Due) {
		return invalid("due must be YYYY-MM-DD or YYYY-MM-DDTHH:MM, got %q", t.Due)
	}
	t.Recurrence = strings.TrimSpace(t.Recurrence)
	if t.Recurrence != "" {
		if _, err := rrule.StrToROption(t.Recurrence); err != nil {
			return invalid("recurrence must be an RRULE such as FREQ=WEEKLY;BYDAY=MO: %v", err)
		}
	}
	t.Tags = normalizeTags(t.Tags)
	for _, r := range t.Reminders {
		if _, ok := ReminderOffsets[r]; !ok {
			return invalid("unknown reminder %q (use 0, 15m, 30m, 1h, 2h, 1d, 2d or 1w)", r)
		}
	}
	t.Reminders = dedupe(t.Reminders)
	return nil
}

func validDue(due string) bool {
	layout := dateLayout
	if strings.Contains(due, "T") {
		layout = dateTimeLayout
	}
	_, err := time.Parse(layout, due)
	return err == nil
}

func normalizeTags(tags []string) []string {
	out := make([]string, 0, len(tags))
	for _, t := range tags {
		if t = strings.TrimSpace(t); t != "" {
			out = append(out, t)
		}
	}
	return dedupe(out)
}

func dedupe(items []string) []string {
	if len(items) == 0 {
		return nil
	}
	out := items[:0:0]
	for _, it := range items {
		if !slices.Contains(out, it) {
			out = append(out, it)
		}
	}
	return out
}

func normalizeBlock(b *Block) error {
	if b.TaskID == "" {
		return invalid("taskId is required")
	}
	if b.StartAtMS <= 0 || b.EndAtMS <= b.StartAtMS {
		return invalid("endAtMs must be after startAtMs")
	}
	b.Note = strings.TrimSpace(b.Note)
	return nil
}

func absoluteURL(raw string) bool {
	u, err := url.Parse(raw)
	return err == nil && u.Scheme != "" && (u.Host != "" || u.Opaque != "")
}

func normalizeLink(l *Link) error {
	l.URL = strings.TrimSpace(l.URL)
	if !absoluteURL(l.URL) {
		return invalid("url must be an absolute URL such as https://example.com")
	}
	l.Title = strings.TrimSpace(l.Title)
	l.Description = strings.TrimSpace(l.Description)
	l.Tags = normalizeTags(l.Tags)
	return nil
}

// patch applies JSON-decoded fields to dst. A null value clears the field.
type patch map[string]any

func (p patch) str(key string, dst *string) error {
	v, ok := p[key]
	if !ok {
		return nil
	}
	switch v := v.(type) {
	case nil:
		*dst = ""
	case string:
		*dst = v
	default:
		return invalid("%s must be a string", key)
	}
	return nil
}

func (p patch) strings(key string, dst *[]string) error {
	v, ok := p[key]
	if !ok {
		return nil
	}
	switch v := v.(type) {
	case nil:
		*dst = nil
	case []string:
		*dst = v
	case []any:
		out := make([]string, 0, len(v))
		for _, item := range v {
			s, ok := item.(string)
			if !ok {
				return invalid("%s must be a list of strings", key)
			}
			out = append(out, s)
		}
		*dst = out
	default:
		return invalid("%s must be a list of strings", key)
	}
	return nil
}

func (p patch) number(key string, dst *float64) error {
	v, ok := p[key]
	if !ok {
		return nil
	}
	switch v := v.(type) {
	case float64:
		*dst = v
	case int:
		*dst = float64(v)
	case int64:
		*dst = float64(v)
	default:
		return invalid("%s must be a number", key)
	}
	return nil
}

func (p patch) bool(key string, dst *bool) error {
	v, ok := p[key]
	if !ok {
		return nil
	}
	switch v := v.(type) {
	case nil:
		*dst = false
	case bool:
		*dst = v
	default:
		return invalid("%s must be true or false", key)
	}
	return nil
}

func (p patch) millis(key string, dst *int64) error {
	f := float64(*dst)
	if err := p.number(key, &f); err != nil {
		return err
	}
	*dst = int64(f)
	return nil
}

// progress applies the progress percentage. Setting one puts the task in
// progress; moving the task out of progress clears it.
func (p patch) progress(t *Task) error {
	v, ok := p["progress"]
	if !ok {
		if p.has("status") && t.Status != "doing" {
			t.Progress = nil
		}
		return nil
	}
	if v == nil {
		t.Progress = nil
		return nil
	}
	var f float64
	if err := p.number("progress", &f); err != nil {
		return err
	}
	if f != float64(int64(f)) {
		return invalid("progress must be a whole percentage, got %v", f)
	}
	n := int64(f)
	t.Progress = &n
	if !p.has("status") {
		t.Status = "doing"
	}
	return nil
}

func (p patch) has(keys ...string) bool {
	for _, k := range keys {
		if _, ok := p[k]; ok {
			return true
		}
	}
	return false
}

var taskPatchKeys = []string{"title", "description", "status", "progress", "flagged", "url", "due", "recurrence", "tags", "reminders", "parentId", "order"}

func (p patch) applyTask(t *Task) error {
	if !p.has(taskPatchKeys...) {
		return invalid("no fields to update (use %s)", strings.Join(taskPatchKeys, ", "))
	}
	for _, f := range []struct {
		key string
		dst *string
	}{
		{"title", &t.Title},
		{"description", &t.Description},
		{"status", &t.Status},
		{"url", &t.URL},
		{"due", &t.Due},
		{"recurrence", &t.Recurrence},
		{"parentId", &t.ParentID},
	} {
		if err := p.str(f.key, f.dst); err != nil {
			return err
		}
	}
	if err := p.progress(t); err != nil {
		return err
	}
	if err := p.bool("flagged", &t.Flagged); err != nil {
		return err
	}
	if err := p.strings("tags", &t.Tags); err != nil {
		return err
	}
	if err := p.strings("reminders", &t.Reminders); err != nil {
		return err
	}
	return p.number("order", &t.Order)
}

func (p patch) applyBlock(b *Block) error {
	if !p.has("taskId", "startAtMs", "endAtMs", "note") {
		return invalid("no fields to update (use taskId, startAtMs, endAtMs, note)")
	}
	if err := p.str("taskId", &b.TaskID); err != nil {
		return err
	}
	if err := p.millis("startAtMs", &b.StartAtMS); err != nil {
		return err
	}
	if err := p.millis("endAtMs", &b.EndAtMS); err != nil {
		return err
	}
	return p.str("note", &b.Note)
}

func (p patch) applyLink(l *Link) error {
	if !p.has("url", "title", "description", "tags") {
		return invalid("no fields to update (use url, title, description, tags)")
	}
	for _, f := range []struct {
		key string
		dst *string
	}{
		{"url", &l.URL},
		{"title", &l.Title},
		{"description", &l.Description},
	} {
		if err := p.str(f.key, f.dst); err != nil {
			return err
		}
	}
	return p.strings("tags", &l.Tags)
}
