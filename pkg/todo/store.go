package todo

import (
	"context"
	"database/sql"
	"encoding/json"
	"errors"
	"fmt"
	"regexp"
	"slices"
	"strings"
	"time"

	"localagent/pkg/db/dbq"
	"localagent/pkg/utils"

	"github.com/teambition/rrule-go"
)

type Task struct {
	ID          string   `json:"id"`
	Title       string   `json:"title"`
	Description string   `json:"description,omitempty"`
	Status      string   `json:"status"`
	Progress    *int64   `json:"progress,omitempty"`
	Flagged     bool     `json:"flagged"`
	URL         string   `json:"url,omitempty"`
	Due         string   `json:"due,omitempty"`
	Recurrence  string   `json:"recurrence,omitempty"`
	Tags        []string `json:"tags,omitempty"`
	Reminders   []string `json:"reminders,omitempty"`
	ParentID    string   `json:"parentId,omitempty"`
	Order       float64  `json:"order"`
	CreatedAtMS int64    `json:"createdAtMs"`
	UpdatedAtMS int64    `json:"updatedAtMs"`
	DoneAtMS    *int64   `json:"doneAtMs,omitempty"`
}

type TaskEvent struct {
	Action string `json:"action"`
	Task   Task   `json:"task"`
}

type TodoService struct {
	db            *sql.DB
	q             *dbq.Queries
	listener      func(TaskEvent)
	blockListener func(BlockEvent)
	linkListener  func(LinkEvent)
	areaListener  func([]Area)
}

func NewTodoService(database *sql.DB) *TodoService {
	return &TodoService{
		db: database,
		q:  dbq.New(database),
	}
}

func (s *TodoService) DB() *sql.DB                          { return s.db }
func (s *TodoService) SetListener(fn func(TaskEvent))       { s.listener = fn }
func (s *TodoService) SetBlockListener(fn func(BlockEvent)) { s.blockListener = fn }
func (s *TodoService) SetLinkListener(fn func(LinkEvent))   { s.linkListener = fn }

func (s *TodoService) notify(evt TaskEvent) {
	if s.listener != nil {
		s.listener(evt)
	}
}

func (s *TodoService) notifyBlock(evt BlockEvent) {
	if s.blockListener != nil {
		s.blockListener(evt)
	}
}

func (s *TodoService) notifyLink(evt LinkEvent) {
	if s.linkListener != nil {
		s.linkListener(evt)
	}
}

// inTx runs fn in a transaction, so read-modify-write updates cannot
// interleave and lose each other's fields.
func (s *TodoService) inTx(fn func(q *dbq.Queries) error) error {
	tx, err := s.db.Begin()
	if err != nil {
		return err
	}
	if err := fn(s.q.WithTx(tx)); err != nil {
		tx.Rollback()
		return err
	}
	return tx.Commit()
}

func notFound(err error, what, id string) error {
	if errors.Is(err, sql.ErrNoRows) {
		return fmt.Errorf("%s %s: %w", what, id, ErrNotFound)
	}
	return err
}

func deleted(res sql.Result, err error, what, id string) error {
	if err != nil {
		return err
	}
	if n, _ := res.RowsAffected(); n == 0 {
		return fmt.Errorf("%s %s: %w", what, id, ErrNotFound)
	}
	return nil
}

// --- Tasks ---

// TaskQuery holds filter parameters for querying tasks.
type TaskQuery struct {
	ID        string // exact match by ID
	Status    string // filter by status
	Flagged   *bool  // filter by flag
	Tag       string // filter by tag (any single tag)
	ParentID  string // filter by parent ID ("none" = top-level only)
	Search    string // full-text search in title + description
	DueAfter  string // due >= this date (YYYY-MM-DD)
	DueBefore string // due <= this date (YYYY-MM-DD)
	Limit     int    // max results (0 = unlimited)
}

// QueryTasks returns tasks matching the given filters.
func (s *TodoService) QueryTasks(q TaskQuery) []Task {
	ctx := context.Background()

	if q.ID != "" {
		t, err := s.GetTask(q.ID)
		if err != nil {
			return nil
		}
		return []Task{t}
	}

	var rows []dbq.Task
	var err error
	if q.Status != "" {
		rows, err = s.q.ListTasksByStatus(ctx, q.Status)
	} else {
		rows, err = s.q.ListTasks(ctx)
	}
	if err != nil {
		return nil
	}

	search := strings.ToLower(q.Search)
	var tasks []Task
	for _, r := range rows {
		t := dbTaskToTask(r)

		if q.Tag != "" && !slices.Contains(t.Tags, q.Tag) {
			continue
		}
		if q.Flagged != nil && t.Flagged != *q.Flagged {
			continue
		}
		if q.ParentID == "none" && t.ParentID != "" {
			continue
		} else if q.ParentID != "" && q.ParentID != "none" && t.ParentID != q.ParentID {
			continue
		}
		if search != "" &&
			!strings.Contains(strings.ToLower(t.Title), search) &&
			!strings.Contains(strings.ToLower(t.Description), search) {
			continue
		}
		if q.DueAfter != "" && (t.Due == "" || dueDatePart(t.Due) < q.DueAfter) {
			continue
		}
		if q.DueBefore != "" && (t.Due == "" || dueDatePart(t.Due) > q.DueBefore) {
			continue
		}

		tasks = append(tasks, t)
		if q.Limit > 0 && len(tasks) >= q.Limit {
			break
		}
	}
	return tasks
}

// ListTasks returns tasks, optionally filtered by status and tag.
func (s *TodoService) ListTasks(status, tag string) []Task {
	return s.QueryTasks(TaskQuery{Status: status, Tag: tag})
}

// GetTask returns a single task by ID.
func (s *TodoService) GetTask(id string) (Task, error) {
	row, err := s.q.GetTask(context.Background(), id)
	if err != nil {
		return Task{}, notFound(err, "task", id)
	}
	return dbTaskToTask(row), nil
}

// TagCount represents a tag and the number of tasks using it.
type TagCount struct {
	Tag   string `json:"tag"`
	Count int    `json:"count"`
}

// ListTaskTags returns distinct tags across all tasks with their usage counts,
// sorted by descending count then alphabetically.
func (s *TodoService) ListTaskTags() []TagCount {
	rows, err := s.q.ListTasks(context.Background())
	if err != nil {
		return nil
	}
	counts := make(map[string]int)
	for _, r := range rows {
		var tags []string
		if err := json.Unmarshal([]byte(r.Tags), &tags); err != nil {
			continue
		}
		for _, t := range tags {
			counts[t]++
		}
	}
	out := make([]TagCount, 0, len(counts))
	for tag, n := range counts {
		out = append(out, TagCount{Tag: tag, Count: n})
	}
	slices.SortFunc(out, func(a, b TagCount) int {
		if a.Count != b.Count {
			return b.Count - a.Count
		}
		return strings.Compare(a.Tag, b.Tag)
	})
	return out
}

// checkTaskRef verifies that id names an existing task.
func checkTaskRef(ctx context.Context, q *dbq.Queries, what, id string) error {
	if _, err := q.GetTask(ctx, id); err != nil {
		if errors.Is(err, sql.ErrNoRows) {
			return invalid("%s %s does not exist", what, id)
		}
		return err
	}
	return nil
}

func checkParent(ctx context.Context, q *dbq.Queries, taskID, parentID string) error {
	if parentID == "" {
		return nil
	}
	if parentID == taskID {
		return invalid("a task cannot be its own parent")
	}
	return checkTaskRef(ctx, q, "parent task", parentID)
}

// AddTask validates and stores a new task. IDs, timestamps and order are
// assigned by the service.
func (s *TodoService) AddTask(task Task) (*Task, error) {
	if err := normalizeTask(&task); err != nil {
		return nil, err
	}
	id, err := newID(task.ID)
	if err != nil {
		return nil, err
	}
	if existing, err := s.GetTask(id); err == nil {
		return &existing, nil
	}
	now := time.Now().UnixMilli()
	task.ID = id
	task.CreatedAtMS = createdAt(task.CreatedAtMS, now)
	task.UpdatedAtMS = now
	task.DoneAtMS = nil
	if task.Status == "done" {
		task.DoneAtMS = &now
	}

	err = s.inTx(func(q *dbq.Queries) error {
		ctx := context.Background()
		if err := checkParent(ctx, q, task.ID, task.ParentID); err != nil {
			return err
		}
		maxOrder, err := q.MaxTaskOrder(ctx)
		if err != nil {
			return err
		}
		task.Order = maxOrder + 1
		return q.InsertTask(ctx, dbq.InsertTaskParams{
			ID:          task.ID,
			Title:       task.Title,
			Description: task.Description,
			Status:      task.Status,
			Progress:    nullInt(task.Progress),
			Flagged:     boolInt(task.Flagged),
			Url:         task.URL,
			Due:         task.Due,
			Recurrence:  task.Recurrence,
			Tags:        marshalTags(task.Tags),
			Reminders:   marshalTags(task.Reminders),
			ParentID:    task.ParentID,
			SortOrder:   task.Order,
			CreatedAtMs: task.CreatedAtMS,
			UpdatedAtMs: task.UpdatedAtMS,
			DoneAtMs:    nullInt(task.DoneAtMS),
		})
	})
	if err != nil {
		return nil, err
	}

	s.notify(TaskEvent{Action: "created", Task: task})
	return &task, nil
}

// UpdateTask applies a JSON-style patch (see patch) to a task. Moving a task
// to "done" completes it, including spawning the next recurrence.
func (s *TodoService) UpdateTask(taskID string, fields map[string]any) (*Task, error) {
	var task Task
	var completed bool
	err := s.inTx(func(q *dbq.Queries) error {
		ctx := context.Background()
		row, err := q.GetTask(ctx, taskID)
		if err != nil {
			return notFound(err, "task", taskID)
		}
		task = dbTaskToTask(row)
		wasDone := task.Status == "done"
		if err := patch(fields).applyTask(&task); err != nil {
			return err
		}
		if err := normalizeTask(&task); err != nil {
			return err
		}
		if err := checkParent(ctx, q, task.ID, task.ParentID); err != nil {
			return err
		}

		now := time.Now().UnixMilli()
		task.UpdatedAtMS = now
		switch {
		case task.Status != "done":
			task.DoneAtMS = nil
		case !wasDone:
			task.DoneAtMS = &now
			completed = true
		}
		return q.UpdateTask(ctx, dbq.UpdateTaskParams{
			ID:          task.ID,
			Title:       task.Title,
			Description: task.Description,
			Status:      task.Status,
			Progress:    nullInt(task.Progress),
			Flagged:     boolInt(task.Flagged),
			Url:         task.URL,
			Due:         task.Due,
			Recurrence:  task.Recurrence,
			Tags:        marshalTags(task.Tags),
			Reminders:   marshalTags(task.Reminders),
			ParentID:    task.ParentID,
			SortOrder:   task.Order,
			UpdatedAtMs: task.UpdatedAtMS,
			DoneAtMs:    nullInt(task.DoneAtMS),
		})
	})
	if err != nil {
		return nil, err
	}

	s.notify(TaskEvent{Action: "updated", Task: task})
	if completed {
		s.spawnNextOccurrence(task)
	}
	return &task, nil
}

// CompleteTask marks a task done and, for recurring tasks, creates the next
// occurrence. Completing a task that is already done changes nothing.
func (s *TodoService) CompleteTask(taskID string) (*Task, error) {
	task, err := s.GetTask(taskID)
	if err != nil {
		return nil, err
	}
	if task.Status == "done" {
		return &task, nil
	}

	now := time.Now().UnixMilli()
	err = s.q.CompleteTask(context.Background(), dbq.CompleteTaskParams{
		DoneAtMs:    sql.NullInt64{Int64: now, Valid: true},
		UpdatedAtMs: now,
		ID:          taskID,
	})
	if err != nil {
		return nil, err
	}
	task.Status = "done"
	task.Progress = nil
	task.DoneAtMS = &now
	task.UpdatedAtMS = now

	s.notify(TaskEvent{Action: "updated", Task: task})
	s.spawnNextOccurrence(task)
	return &task, nil
}

func (s *TodoService) spawnNextOccurrence(task Task) {
	if task.Recurrence == "" || task.Due == "" {
		return
	}
	nextDue := computeNextDue(task.Due, task.Recurrence)
	if nextDue == "" {
		return
	}
	s.AddTask(Task{
		Title:       task.Title,
		Description: task.Description,
		Flagged:     task.Flagged,
		URL:         task.URL,
		Due:         nextDue,
		Recurrence:  task.Recurrence,
		Tags:        task.Tags,
		Reminders:   task.Reminders,
		ParentID:    task.ParentID,
	})
}

// RemoveTask deletes a task together with its subtasks and blocks.
func (s *TodoService) RemoveTask(taskID string) error {
	err := s.inTx(func(q *dbq.Queries) error {
		ctx := context.Background()
		if err := q.DeleteTaskChildren(ctx, taskID); err != nil {
			return err
		}
		res, err := q.DeleteTask(ctx, taskID)
		return deleted(res, err, "task", taskID)
	})
	if err != nil {
		return err
	}
	s.notify(TaskEvent{Action: "deleted", Task: Task{ID: taskID}})
	return nil
}

// BatchComplete completes multiple tasks by ID. Returns completed tasks and any errors.
func (s *TodoService) BatchComplete(ids []string) ([]Task, []string) {
	completed, errs := []Task{}, []string{}
	for _, id := range ids {
		if t, err := s.CompleteTask(id); err != nil {
			errs = append(errs, err.Error())
		} else {
			completed = append(completed, *t)
		}
	}
	return completed, errs
}

// BatchUpdate applies the same patch to multiple tasks. Returns updated tasks and any errors.
func (s *TodoService) BatchUpdate(ids []string, fields map[string]any) ([]Task, []string) {
	updated, errs := []Task{}, []string{}
	for _, id := range ids {
		if t, err := s.UpdateTask(id, fields); err != nil {
			errs = append(errs, err.Error())
		} else {
			updated = append(updated, *t)
		}
	}
	return updated, errs
}

// BatchDelete removes multiple tasks by ID. Returns deleted IDs and any errors.
func (s *TodoService) BatchDelete(ids []string) ([]string, []string) {
	removed, errs := []string{}, []string{}
	for _, id := range ids {
		if err := s.RemoveTask(id); err != nil {
			errs = append(errs, err.Error())
		} else {
			removed = append(removed, id)
		}
	}
	return removed, errs
}

// --- Blocks ---

func (s *TodoService) ListBlocks(taskID string, startAfter, endBefore int64) []Block {
	ctx := context.Background()
	var rows []dbq.Block
	var err error

	hasTask := taskID != ""
	hasRange := startAfter > 0 && endBefore > 0

	switch {
	case hasTask && hasRange:
		rows, err = s.q.ListBlocksByTaskAndRange(ctx, dbq.ListBlocksByTaskAndRangeParams{
			TaskID:    taskID,
			EndAtMs:   startAfter,
			StartAtMs: endBefore,
		})
	case hasTask:
		rows, err = s.q.ListBlocksByTask(ctx, taskID)
	case hasRange:
		rows, err = s.q.ListBlocksByRange(ctx, dbq.ListBlocksByRangeParams{
			EndAtMs:   startAfter,
			StartAtMs: endBefore,
		})
	default:
		rows, err = s.q.ListBlocks(ctx)
	}
	if err != nil {
		return nil
	}

	blocks := make([]Block, len(rows))
	for i, r := range rows {
		blocks[i] = dbBlockToBlock(r)
	}
	return blocks
}

func (s *TodoService) AddBlock(block Block) (*Block, error) {
	if err := normalizeBlock(&block); err != nil {
		return nil, err
	}
	id, err := newID(block.ID)
	if err != nil {
		return nil, err
	}
	if row, err := s.q.GetBlock(context.Background(), id); err == nil {
		existing := dbBlockToBlock(row)
		return &existing, nil
	}
	block.ID = id
	block.CreatedAtMS = createdAt(block.CreatedAtMS, time.Now().UnixMilli())

	err = s.inTx(func(q *dbq.Queries) error {
		ctx := context.Background()
		if err := checkTaskRef(ctx, q, "task", block.TaskID); err != nil {
			return err
		}
		return q.InsertBlock(ctx, dbq.InsertBlockParams{
			ID:          block.ID,
			TaskID:      block.TaskID,
			StartAtMs:   block.StartAtMS,
			EndAtMs:     block.EndAtMS,
			Note:        block.Note,
			CreatedAtMs: block.CreatedAtMS,
		})
	})
	if err != nil {
		return nil, err
	}

	s.notifyBlock(BlockEvent{Action: "created", Block: block})
	return &block, nil
}

func (s *TodoService) UpdateBlock(blockID string, fields map[string]any) (*Block, error) {
	var block Block
	err := s.inTx(func(q *dbq.Queries) error {
		ctx := context.Background()
		row, err := q.GetBlock(ctx, blockID)
		if err != nil {
			return notFound(err, "block", blockID)
		}
		block = dbBlockToBlock(row)
		if err := patch(fields).applyBlock(&block); err != nil {
			return err
		}
		if err := normalizeBlock(&block); err != nil {
			return err
		}
		if err := checkTaskRef(ctx, q, "task", block.TaskID); err != nil {
			return err
		}
		return q.UpdateBlock(ctx, dbq.UpdateBlockParams{
			ID:        block.ID,
			TaskID:    block.TaskID,
			StartAtMs: block.StartAtMS,
			EndAtMs:   block.EndAtMS,
			Note:      block.Note,
		})
	})
	if err != nil {
		return nil, err
	}

	s.notifyBlock(BlockEvent{Action: "updated", Block: block})
	return &block, nil
}

func (s *TodoService) RemoveBlock(blockID string) error {
	res, err := s.q.DeleteBlock(context.Background(), blockID)
	if err := deleted(res, err, "block", blockID); err != nil {
		return err
	}
	s.notifyBlock(BlockEvent{Action: "deleted", Block: Block{ID: blockID}})
	return nil
}

// --- Links ---

func (s *TodoService) ListLinks(tag string) []Link {
	rows, err := s.q.ListLinks(context.Background())
	if err != nil {
		return nil
	}
	var links []Link
	for _, r := range rows {
		l := dbLinkToLink(r)
		if tag != "" && !slices.Contains(l.Tags, tag) {
			continue
		}
		links = append(links, l)
	}
	return links
}

func (s *TodoService) AddLink(link Link) (*Link, error) {
	if err := normalizeLink(&link); err != nil {
		return nil, err
	}
	id, err := newID(link.ID)
	if err != nil {
		return nil, err
	}
	if row, err := s.q.GetLink(context.Background(), id); err == nil {
		existing := dbLinkToLink(row)
		return &existing, nil
	}
	now := time.Now().UnixMilli()
	link.ID = id
	link.CreatedAtMS = createdAt(link.CreatedAtMS, now)
	link.UpdatedAtMS = now

	err = s.q.InsertLink(context.Background(), dbq.InsertLinkParams{
		ID:          link.ID,
		Url:         link.URL,
		Title:       link.Title,
		Description: link.Description,
		Tags:        marshalTags(link.Tags),
		CreatedAtMs: link.CreatedAtMS,
		UpdatedAtMs: link.UpdatedAtMS,
	})
	if err != nil {
		return nil, err
	}

	s.notifyLink(LinkEvent{Action: "created", Link: link})
	return &link, nil
}

func (s *TodoService) UpdateLink(linkID string, fields map[string]any) (*Link, error) {
	var link Link
	err := s.inTx(func(q *dbq.Queries) error {
		ctx := context.Background()
		row, err := q.GetLink(ctx, linkID)
		if err != nil {
			return notFound(err, "link", linkID)
		}
		link = dbLinkToLink(row)
		if err := patch(fields).applyLink(&link); err != nil {
			return err
		}
		if err := normalizeLink(&link); err != nil {
			return err
		}
		link.UpdatedAtMS = time.Now().UnixMilli()
		return q.UpdateLink(ctx, dbq.UpdateLinkParams{
			ID:          link.ID,
			Url:         link.URL,
			Title:       link.Title,
			Description: link.Description,
			Tags:        marshalTags(link.Tags),
			UpdatedAtMs: link.UpdatedAtMS,
		})
	})
	if err != nil {
		return nil, err
	}

	s.notifyLink(LinkEvent{Action: "updated", Link: link})
	return &link, nil
}

// FillLinkTitle sets the title of a link that still has none, so a title
// fetched in the background never overwrites one the user typed meanwhile.
func (s *TodoService) FillLinkTitle(linkID, title string) error {
	var link Link
	filled := false
	err := s.inTx(func(q *dbq.Queries) error {
		ctx := context.Background()
		row, err := q.GetLink(ctx, linkID)
		if err != nil {
			return notFound(err, "link", linkID)
		}
		link = dbLinkToLink(row)
		if link.Title != "" {
			return nil
		}
		link.Title = title
		if err := normalizeLink(&link); err != nil {
			return err
		}
		link.UpdatedAtMS = time.Now().UnixMilli()
		filled = true
		return q.UpdateLink(ctx, dbq.UpdateLinkParams{
			ID:          link.ID,
			Url:         link.URL,
			Title:       link.Title,
			Description: link.Description,
			Tags:        marshalTags(link.Tags),
			UpdatedAtMs: link.UpdatedAtMS,
		})
	})
	if err != nil || !filled {
		return err
	}
	s.notifyLink(LinkEvent{Action: "updated", Link: link})
	return nil
}

func (s *TodoService) RemoveLink(linkID string) error {
	res, err := s.q.DeleteLink(context.Background(), linkID)
	if err := deleted(res, err, "link", linkID); err != nil {
		return err
	}
	s.notifyLink(LinkEvent{Action: "deleted", Link: Link{ID: linkID}})
	return nil
}

// --- helpers ---

func dbTaskToTask(r dbq.Task) Task {
	t := Task{
		ID:          r.ID,
		Title:       r.Title,
		Description: r.Description,
		Status:      r.Status,
		Flagged:     r.Flagged != 0,
		URL:         r.Url,
		Due:         r.Due,
		Recurrence:  r.Recurrence,
		ParentID:    r.ParentID,
		Order:       r.SortOrder,
		CreatedAtMS: r.CreatedAtMs,
		UpdatedAtMS: r.UpdatedAtMs,
	}
	json.Unmarshal([]byte(r.Tags), &t.Tags)
	json.Unmarshal([]byte(r.Reminders), &t.Reminders)
	if r.Progress.Valid {
		t.Progress = &r.Progress.Int64
	}
	if r.DoneAtMs.Valid {
		t.DoneAtMS = &r.DoneAtMs.Int64
	}
	return t
}

func dbBlockToBlock(r dbq.Block) Block {
	return Block{
		ID:          r.ID,
		TaskID:      r.TaskID,
		StartAtMS:   r.StartAtMs,
		EndAtMS:     r.EndAtMs,
		Note:        r.Note,
		CreatedAtMS: r.CreatedAtMs,
	}
}

func dbLinkToLink(r dbq.Link) Link {
	l := Link{
		ID:          r.ID,
		URL:         r.Url,
		Title:       r.Title,
		Description: r.Description,
		CreatedAtMS: r.CreatedAtMs,
		UpdatedAtMS: r.UpdatedAtMs,
	}
	json.Unmarshal([]byte(r.Tags), &l.Tags)
	return l
}

func nullInt(v *int64) sql.NullInt64 {
	if v == nil {
		return sql.NullInt64{}
	}
	return sql.NullInt64{Int64: *v, Valid: true}
}

func boolInt(b bool) int64 {
	if b {
		return 1
	}
	return 0
}

func marshalTags(tags []string) string {
	if tags == nil {
		return "[]"
	}
	data, _ := json.Marshal(tags)
	return string(data)
}

func dueDatePart(due string) string {
	date, _, _ := strings.Cut(due, "T")
	return date
}

func computeNextDue(due string, recurrence string) string {
	if recurrence == "" || due == "" {
		return ""
	}

	hasTime := strings.Contains(due, "T")
	var dueDate time.Time
	var err error
	if hasTime {
		dueDate, err = time.ParseInLocation(dateTimeLayout, due, time.Now().Location())
	} else {
		dueDate, err = time.Parse(dateLayout, due)
	}
	if err != nil {
		return ""
	}

	opt, err := rrule.StrToROption(recurrence)
	if err != nil {
		return ""
	}
	opt.Dtstart = dueDate

	rule, err := rrule.NewRRule(*opt)
	if err != nil {
		return ""
	}

	next := rule.After(dueDate.AddDate(0, 0, 1), true)
	if next.IsZero() {
		return ""
	}
	if hasTime {
		return next.Format(dateTimeLayout)
	}
	return next.Format(dateLayout)
}

// idPattern is the form of every task, block and link ID.
var idPattern = regexp.MustCompile(`^[0-9a-f]{16}$`)

// newID returns the ID for a new item: the one the client chose, so its
// optimistic copy keeps its identity, or a fresh one. Creating an item whose
// ID exists returns the existing item, which makes a retried create safe.
func newID(id string) (string, error) {
	if id == "" {
		return utils.RandHex(8), nil
	}
	if !idPattern.MatchString(id) {
		return "", invalid("id must be 16 lowercase hex characters, got %q", id)
	}
	return id, nil
}

// createdAt is the creation time of a new item: the client's, so its
// optimistic copy keeps its place in lists sorted by age, unless it is more
// than a day from the server's clock.
func createdAt(client, now int64) int64 {
	const day = int64(24 * time.Hour / time.Millisecond)
	if client == 0 || client < now-day || client > now+day {
		return now
	}
	return client
}
