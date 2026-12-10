package todo

import (
	"errors"
	"testing"
	"time"

	"localagent/pkg/db"
)

func testService(t *testing.T) *TodoService {
	t.Helper()
	database, err := db.Open(":memory:")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { database.Close() })
	return NewTodoService(database)
}

func TestAddAndList(t *testing.T) {
	s := testService(t)

	task, err := s.AddTask(Task{Title: "Buy groceries"})
	if err != nil {
		t.Fatalf("AddTask: %v", err)
	}
	if task.ID == "" {
		t.Fatal("expected non-empty ID")
	}
	if task.Status != "todo" {
		t.Fatalf("expected status 'todo', got %q", task.Status)
	}

	tasks := s.ListTasks("", "")
	if len(tasks) != 1 {
		t.Fatalf("expected 1 task, got %d", len(tasks))
	}
	if tasks[0].Title != "Buy groceries" {
		t.Fatalf("expected 'Buy groceries', got %q", tasks[0].Title)
	}
}

func TestListFilterByStatus(t *testing.T) {
	s := testService(t)

	s.AddTask(Task{Title: "A", Status: "todo"})
	s.AddTask(Task{Title: "B", Status: "doing"})

	todos := s.ListTasks("todo", "")
	if len(todos) != 1 || todos[0].Title != "A" {
		t.Fatalf("expected 1 todo task 'A', got %v", todos)
	}

	doing := s.ListTasks("doing", "")
	if len(doing) != 1 || doing[0].Title != "B" {
		t.Fatalf("expected 1 doing task 'B', got %v", doing)
	}
}

func TestListFilterByTag(t *testing.T) {
	s := testService(t)

	s.AddTask(Task{Title: "A", Tags: []string{"work"}})
	s.AddTask(Task{Title: "B", Tags: []string{"personal"}})

	work := s.ListTasks("", "work")
	if len(work) != 1 || work[0].Title != "A" {
		t.Fatalf("expected 1 work task, got %v", work)
	}
}

func TestCompleteTask(t *testing.T) {
	s := testService(t)

	task, _ := s.AddTask(Task{Title: "Do laundry"})

	completed, err := s.CompleteTask(task.ID)
	if err != nil {
		t.Fatalf("CompleteTask: %v", err)
	}
	if completed.Status != "done" {
		t.Fatalf("expected status 'done', got %q", completed.Status)
	}
	if completed.DoneAtMS == nil {
		t.Fatal("expected DoneAtMS to be set")
	}
}

func TestCompleteRecurringTask(t *testing.T) {
	s := testService(t)

	task, _ := s.AddTask(Task{
		Title:      "Daily standup",
		Due:        "2026-02-20",
		Recurrence: "FREQ=DAILY",
	})

	_, err := s.CompleteTask(task.ID)
	if err != nil {
		t.Fatalf("CompleteTask: %v", err)
	}

	tasks := s.ListTasks("", "")
	if len(tasks) != 2 {
		t.Fatalf("expected 2 tasks (completed + new), got %d", len(tasks))
	}

	var newTask *Task
	for i := range tasks {
		if tasks[i].Status == "todo" {
			newTask = &tasks[i]
			break
		}
	}
	if newTask == nil {
		t.Fatal("expected a new todo task from recurrence")
	}
	if newTask.Due != "2026-02-21" {
		t.Fatalf("expected due '2026-02-21', got %q", newTask.Due)
	}
	if newTask.Recurrence != "FREQ=DAILY" {
		t.Fatalf("expected recurrence 'FREQ=DAILY', got %q", newTask.Recurrence)
	}
}

func TestCompleteWeeklyRecurrence(t *testing.T) {
	s := testService(t)

	task, _ := s.AddTask(Task{
		Title:      "Weekly review",
		Due:        "2026-02-20",
		Recurrence: "FREQ=WEEKLY",
	})

	s.CompleteTask(task.ID)

	tasks := s.ListTasks("todo", "")
	if len(tasks) != 1 || tasks[0].Due != "2026-02-27" {
		t.Fatalf("expected weekly recurrence to 2026-02-27, got %v", tasks)
	}
}

func TestCompleteMonthlyRecurrence(t *testing.T) {
	s := testService(t)

	task, _ := s.AddTask(Task{
		Title:      "Pay rent",
		Due:        "2026-02-01",
		Recurrence: "FREQ=MONTHLY",
	})

	s.CompleteTask(task.ID)

	tasks := s.ListTasks("todo", "")
	if len(tasks) != 1 || tasks[0].Due != "2026-03-01" {
		t.Fatalf("expected monthly recurrence to 2026-03-01, got %v", tasks)
	}
}

func TestUpdateTask(t *testing.T) {
	s := testService(t)

	task, _ := s.AddTask(Task{Title: "Original"})

	updated, err := s.UpdateTask(task.ID, map[string]any{
		"title":   "Updated",
		"flagged": true,
		"url":     " https://example.com/a ",
	})
	if err != nil {
		t.Fatalf("UpdateTask: %v", err)
	}
	if updated.Title != "Updated" || !updated.Flagged || updated.URL != "https://example.com/a" {
		t.Fatalf("got %+v", updated)
	}

	cleared, err := s.UpdateTask(task.ID, map[string]any{"flagged": nil, "url": nil})
	if err != nil {
		t.Fatalf("UpdateTask: %v", err)
	}
	if cleared.Flagged || cleared.URL != "" {
		t.Fatalf("null did not clear flagged and url: %+v", cleared)
	}

	for _, bad := range []map[string]any{{"flagged": "yes"}, {"url": "example.com"}, {"priority": "high"}} {
		if _, err := s.UpdateTask(task.ID, bad); err == nil {
			t.Errorf("UpdateTask(%v) was accepted", bad)
		}
	}
}

func TestRecurrenceKeepsFlagAndURL(t *testing.T) {
	s := testService(t)
	task, _ := s.AddTask(Task{Title: "Pay", Due: "2026-02-01", Recurrence: "FREQ=MONTHLY", Flagged: true, URL: "https://bank.example"})
	if _, err := s.CompleteTask(task.ID); err != nil {
		t.Fatal(err)
	}
	next := s.ListTasks("todo", "")
	if len(next) != 1 || !next[0].Flagged || next[0].URL != "https://bank.example" {
		t.Fatalf("next occurrence = %+v", next)
	}
}

func TestRemoveTask(t *testing.T) {
	s := testService(t)

	task, _ := s.AddTask(Task{Title: "To remove"})

	if err := s.RemoveTask(task.ID); err != nil {
		t.Fatalf("RemoveTask: %v", err)
	}

	tasks := s.ListTasks("", "")
	if len(tasks) != 0 {
		t.Fatalf("expected 0 tasks, got %d", len(tasks))
	}

	if err := s.RemoveTask("nonexistent"); !errors.Is(err, ErrNotFound) {
		t.Fatalf("RemoveTask(nonexistent) = %v, want ErrNotFound", err)
	}
}

func TestComputeNextDue(t *testing.T) {
	tests := []struct {
		due        string
		recurrence string
		want       string
	}{
		{"2026-02-20", "FREQ=DAILY", "2026-02-21"},
		{"2026-02-20", "FREQ=WEEKLY", "2026-02-27"},
		{"2026-02-01", "FREQ=MONTHLY", "2026-03-01"},
		{"2026-02-20", "", ""},
		{"bad-date", "FREQ=DAILY", ""},
	}

	for _, tt := range tests {
		got := computeNextDue(tt.due, tt.recurrence)
		if got != tt.want {
			t.Errorf("computeNextDue(%q, %q) = %q, want %q", tt.due, tt.recurrence, got, tt.want)
		}
	}
}

// --- Slot tests ---

func TestBlockCRUD(t *testing.T) {
	s := testService(t)

	task, _ := s.AddTask(Task{Title: "Task for blocks"})

	slot, err := s.AddBlock(Block{
		TaskID:    task.ID,
		StartAtMS: 1000000,
		EndAtMS:   2000000,
		Note:      "Focus block",
	})
	if err != nil {
		t.Fatalf("AddBlock: %v", err)
	}
	if slot.ID == "" {
		t.Fatal("expected slot ID")
	}

	// List all
	slots := s.ListBlocks("", 0, 0)
	if len(slots) != 1 {
		t.Fatalf("expected 1 slot, got %d", len(slots))
	}

	// List by task
	slots = s.ListBlocks(task.ID, 0, 0)
	if len(slots) != 1 {
		t.Fatalf("expected 1 slot for task, got %d", len(slots))
	}

	// Update
	updated, err := s.UpdateBlock(slot.ID, map[string]any{"note": "Updated note"})
	if err != nil {
		t.Fatalf("UpdateBlock: %v", err)
	}
	if updated.Note != "Updated note" {
		t.Fatalf("expected 'Updated note', got %q", updated.Note)
	}

	// Remove
	if err := s.RemoveBlock(slot.ID); err != nil {
		t.Fatalf("RemoveBlock: %v", err)
	}
	slots = s.ListBlocks("", 0, 0)
	if len(slots) != 0 {
		t.Fatalf("expected 0 slots, got %d", len(slots))
	}
}

func TestBlockCascadeOnTaskDelete(t *testing.T) {
	s := testService(t)

	task, _ := s.AddTask(Task{Title: "Task with slots"})
	s.AddBlock(Block{TaskID: task.ID, StartAtMS: 1000, EndAtMS: 2000})
	s.AddBlock(Block{TaskID: task.ID, StartAtMS: 3000, EndAtMS: 4000})

	s.RemoveTask(task.ID)

	slots := s.ListBlocks(task.ID, 0, 0)
	if len(slots) != 0 {
		t.Fatalf("expected slots to be cascade deleted, got %d", len(slots))
	}
}

func TestBlockTimeRangeQuery(t *testing.T) {
	s := testService(t)

	task, _ := s.AddTask(Task{Title: "Task"})
	s.AddBlock(Block{TaskID: task.ID, StartAtMS: 1000, EndAtMS: 2000})
	s.AddBlock(Block{TaskID: task.ID, StartAtMS: 3000, EndAtMS: 4000})
	s.AddBlock(Block{TaskID: task.ID, StartAtMS: 5000, EndAtMS: 6000})

	// Should get slots that overlap with range [2500, 4500]
	slots := s.ListBlocks("", 2500, 4500)
	if len(slots) != 1 {
		t.Fatalf("expected 1 slot in range, got %d", len(slots))
	}
	if slots[0].StartAtMS != 3000 {
		t.Fatalf("expected slot starting at 3000, got %d", slots[0].StartAtMS)
	}
}

func TestFillLinkTitleKeepsTypedTitles(t *testing.T) {
	s := testService(t)
	link, err := s.AddLink(Link{URL: "https://go.dev"})
	if err != nil {
		t.Fatal(err)
	}
	if err := s.FillLinkTitle(link.ID, "  The Go   site "); err != nil {
		t.Fatal(err)
	}
	if _, err := s.UpdateLink(link.ID, map[string]any{"title": "Mine"}); err != nil {
		t.Fatal(err)
	}
	if err := s.FillLinkTitle(link.ID, "Fetched later"); err != nil {
		t.Fatal(err)
	}
	if got := s.ListLinks("")[0].Title; got != "Mine" {
		t.Fatalf("title = %q", got)
	}
}

func TestAddKeepsClientID(t *testing.T) {
	s := testService(t)
	const id = "0123456789abcdef"

	created := time.Now().UnixMilli() - 5000
	task, err := s.AddTask(Task{ID: id, Title: "Draft", CreatedAtMS: created})
	if err != nil || task.ID != id || task.CreatedAtMS != created {
		t.Fatalf("AddTask = %+v, %v", task, err)
	}
	again, err := s.AddTask(Task{ID: id, Title: "Retry"})
	if err != nil || again.Title != "Draft" || len(s.ListTasks("", "")) != 1 {
		t.Fatalf("retried AddTask = %+v, %v", again, err)
	}
	if far, _ := s.AddTask(Task{Title: "Skewed", CreatedAtMS: 1}); far.CreatedAtMS == 1 {
		t.Error("kept a creation time far from the server clock")
	}
	if _, err := s.AddTask(Task{ID: "../x", Title: "Bad"}); !errors.As(err, new(*InvalidError)) {
		t.Fatalf("bad id error = %v", err)
	}

	block, err := s.AddBlock(Block{ID: "fedcba9876543210", TaskID: id, StartAtMS: 1, EndAtMS: 2})
	if err != nil || block.ID != "fedcba9876543210" {
		t.Fatalf("AddBlock = %+v, %v", block, err)
	}
	link, err := s.AddLink(Link{ID: "00000000000000aa", URL: "https://example.com"})
	if err != nil || link.ID != "00000000000000aa" {
		t.Fatalf("AddLink = %+v, %v", link, err)
	}
}

func TestProgressKeepsTaskInProgress(t *testing.T) {
	s := testService(t)
	task, _ := s.AddTask(Task{Title: "Write thesis"})

	updated, err := s.UpdateTask(task.ID, map[string]any{"progress": float64(40)})
	if err != nil {
		t.Fatalf("set progress: %v", err)
	}
	if updated.Status != "doing" || updated.Progress == nil || *updated.Progress != 40 {
		t.Fatalf("progress 40 should move the task to doing, got %q %v", updated.Status, updated.Progress)
	}

	updated, _ = s.UpdateTask(task.ID, map[string]any{"title": "Write thesis draft"})
	if updated.Progress == nil || *updated.Progress != 40 {
		t.Fatalf("unrelated edits should keep progress, got %v", updated.Progress)
	}

	updated, _ = s.UpdateTask(task.ID, map[string]any{"status": "todo"})
	if updated.Progress != nil {
		t.Fatalf("leaving doing should clear progress, got %d", *updated.Progress)
	}

	s.UpdateTask(task.ID, map[string]any{"progress": float64(70)})
	done, _ := s.CompleteTask(task.ID)
	if got, _ := s.GetTask(task.ID); done.Progress != nil || got.Progress != nil {
		t.Fatal("completing a task should clear its progress")
	}

	for _, fields := range []map[string]any{
		{"progress": float64(101)},
		{"progress": float64(12.5)},
		{"progress": float64(50), "status": "todo"},
	} {
		if _, err := s.UpdateTask(task.ID, fields); !errors.As(err, new(*InvalidError)) {
			t.Fatalf("%v: expected InvalidError, got %v", fields, err)
		}
	}
}
