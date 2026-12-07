package todo

import (
	"context"
	"database/sql"
	"errors"
	"fmt"
	"strings"
	"time"

	"localagent/pkg/db/dbq"
)

// TagSep separates the levels of a hierarchical tag ("heig::s7::cnm"). The
// top level of a tag is its area.
const TagSep = "::"

// Area is the color chosen for an area. Areas without one get a color
// derived from their name.
type Area struct {
	Name string `json:"name"`
	Hue  int    `json:"hue"`
}

func (s *TodoService) SetAreaListener(fn func([]Area)) { s.areaListener = fn }

func (s *TodoService) notifyAreas() {
	if s.areaListener != nil {
		s.areaListener(s.ListAreas())
	}
}

// ListAreas returns the areas that have a chosen color.
func (s *TodoService) ListAreas() []Area {
	rows, err := s.q.ListAreas(context.Background())
	if err != nil {
		return nil
	}
	areas := make([]Area, len(rows))
	for i, r := range rows {
		areas[i] = Area{Name: r.Name, Hue: int(r.Hue)}
	}
	return areas
}

// SetAreaHue sets the color of an area, or clears it when hue is nil.
func (s *TodoService) SetAreaHue(name string, hue *int) error {
	if name == "" || strings.Contains(name, TagSep) {
		return invalid("an area is a top-level tag, got %q", name)
	}
	ctx := context.Background()
	var err error
	if hue == nil {
		err = s.q.DeleteArea(ctx, name)
	} else if *hue < 0 || *hue > 359 {
		return invalid("hue must be between 0 and 359, got %d", *hue)
	} else {
		err = s.q.UpsertArea(ctx, dbq.UpsertAreaParams{Name: name, Hue: int64(*hue)})
	}
	if err != nil {
		return err
	}
	s.notifyAreas()
	return nil
}

// RenameTag renames a tag and every tag nested under it on all tasks and
// links. Renaming onto an existing tag merges the two. A renamed area keeps
// its color unless the new name already has one.
func (s *TodoService) RenameTag(from, to string) error {
	to, err := normalizeTagPath(to)
	if err != nil {
		return err
	}
	if from == to {
		return nil
	}
	return s.retag(from, func(t string) string { return to + t[len(from):] },
		func(ctx context.Context, q *dbq.Queries) (bool, error) {
			return moveAreaColor(ctx, q, from, to)
		})
}

// DeleteTag removes a tag and every tag nested under it from all tasks and
// links, and forgets the area's color. The tasks and links stay.
func (s *TodoService) DeleteTag(tag string) error {
	return s.retag(tag, func(string) string { return "" },
		func(ctx context.Context, q *dbq.Queries) (bool, error) {
			if _, err := q.GetArea(ctx, tag); errors.Is(err, sql.ErrNoRows) {
				return false, nil
			} else if err != nil {
				return false, err
			}
			return true, q.DeleteArea(ctx, tag)
		})
}

// retag rewrites `from` and the tags nested under it on every task and link
// with mapTag ("" drops the tag). When from is an area, area then updates its
// color in the same transaction and reports whether it changed.
func (s *TodoService) retag(from string, mapTag func(string) string, area func(context.Context, *dbq.Queries) (bool, error)) error {
	retagged := func(tags []string) ([]string, bool) {
		out := make([]string, 0, len(tags))
		changed := false
		for _, t := range tags {
			if t == from || strings.HasPrefix(t, from+TagSep) {
				t, changed = mapTag(t), true
			}
			out = append(out, t)
		}
		return normalizeTags(out), changed
	}

	var tasks []Task
	var links []Link
	areas := false
	err := s.inTx(func(q *dbq.Queries) error {
		ctx := context.Background()
		now := time.Now().UnixMilli()
		taskRows, err := q.ListTasks(ctx)
		if err != nil {
			return err
		}
		for _, r := range taskRows {
			t := dbTaskToTask(r)
			tags, changed := retagged(t.Tags)
			if !changed {
				continue
			}
			t.Tags, t.UpdatedAtMS = tags, now
			if err := q.SetTaskTags(ctx, dbq.SetTaskTagsParams{Tags: marshalTags(tags), UpdatedAtMs: now, ID: t.ID}); err != nil {
				return err
			}
			tasks = append(tasks, t)
		}
		linkRows, err := q.ListLinks(ctx)
		if err != nil {
			return err
		}
		for _, r := range linkRows {
			l := dbLinkToLink(r)
			tags, changed := retagged(l.Tags)
			if !changed {
				continue
			}
			l.Tags, l.UpdatedAtMS = tags, now
			if err := q.SetLinkTags(ctx, dbq.SetLinkTagsParams{Tags: marshalTags(tags), UpdatedAtMs: now, ID: l.ID}); err != nil {
				return err
			}
			links = append(links, l)
		}
		if len(tasks) == 0 && len(links) == 0 {
			return fmt.Errorf("tag %s: %w", from, ErrNotFound)
		}
		if strings.Contains(from, TagSep) {
			return nil
		}
		areas, err = area(ctx, q)
		return err
	})
	if err != nil {
		return err
	}

	for _, t := range tasks {
		s.notify(TaskEvent{Action: "updated", Task: t})
	}
	for _, l := range links {
		s.notifyLink(LinkEvent{Action: "updated", Link: l})
	}
	if areas {
		s.notifyAreas()
	}
	return nil
}

// moveAreaColor carries a renamed area's color to its new name, unless that
// name is nested or has a color already. Reports whether anything changed.
func moveAreaColor(ctx context.Context, q *dbq.Queries, from, to string) (bool, error) {
	old, err := q.GetArea(ctx, from)
	if errors.Is(err, sql.ErrNoRows) {
		return false, nil
	} else if err != nil {
		return false, err
	}
	if err := q.DeleteArea(ctx, from); err != nil {
		return false, err
	}
	if strings.Contains(to, TagSep) {
		return true, nil
	}
	if _, err := q.GetArea(ctx, to); err == nil {
		return true, nil
	} else if !errors.Is(err, sql.ErrNoRows) {
		return false, err
	}
	return true, q.UpsertArea(ctx, dbq.UpsertAreaParams{Name: to, Hue: old.Hue})
}

// normalizeTagPath trims each level of a tag and rejects empty levels.
func normalizeTagPath(tag string) (string, error) {
	parts := strings.Split(tag, TagSep)
	for i, p := range parts {
		parts[i] = strings.TrimSpace(p)
		if parts[i] == "" {
			return "", invalid("tag %q has an empty level", tag)
		}
	}
	return strings.Join(parts, TagSep), nil
}
