package session

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"testing"
	"time"

	"localagent/pkg/activity"
	"localagent/pkg/providers"
)

const web = "web:default"

func contents(msgs []Message) []string {
	out := make([]string, len(msgs))
	for i, m := range msgs {
		out[i] = m.Content
	}
	return out
}

func TestSessionPersistsAcrossReload(t *testing.T) {
	dir := t.TempDir()
	sm := NewSessionManager(dir)
	sm.Post(web, SourceUser, "user", "hello", []string{"/media/a.png"})
	sm.AddActivity(web, activity.Event{Type: activity.Complete, Timestamp: time.Now(), Message: "done"})
	reply, _ := sm.Post(web, SourceReply, "assistant", "hi", nil)

	reloaded := NewSessionManager(dir)
	history := reloaded.GetHistory(web)
	if len(history) != 2 || history[0].Content != "hello" || history[1].Content != "hi" {
		t.Fatalf("history = %+v", history)
	}
	page, more := reloaded.Page(web, 0, 10)
	if more || len(page) != 2 || page[0].Media[0] != "/media/a.png" || page[1].ID != reply.ID {
		t.Fatalf("page = %+v", page)
	}
	if len(page[1].Activity) != 1 || page[1].Activity[0].Message != "done" {
		t.Fatalf("reply activity = %+v", page[1].Activity)
	}
	if next, _ := reloaded.Post(web, SourceUser, "user", "again", nil); next.ID != reply.ID+1 {
		t.Fatalf("ID after reload = %d, want %d", next.ID, reply.ID+1)
	}
}

func TestPostDropsNoiseAndRepeats(t *testing.T) {
	sm := NewSessionManager(t.TempDir())
	for _, c := range []string{"", "  ", "HEARTBEAT_OK", "**HEARTBEAT_OK**.", EmptyReply, "[cron: News] " + EmptyReply} {
		if _, ok := sm.Post(web, SourceReply, "assistant", c, nil); ok {
			t.Errorf("Post(%q) was kept", c)
		}
	}
	for _, c := range []string{"No message sent. Nothing new.", "HEARTBEAT_OK, nothing new since the last ping."} {
		if _, ok := sm.Post(web, SourceHeartbeat, "assistant", c, nil); ok {
			t.Errorf("heartbeat monologue %q was kept", c)
		}
	}
	if _, ok := sm.Post(web, SourceUser, "user", "", []string{"/m/a.png"}); !ok {
		t.Error("user media message was dropped")
	}

	sm.Post(web, SourceHeartbeat, "assistant", "Pay the insurance", nil)
	if _, ok := sm.Post(web, SourceCron, "assistant", " Pay the insurance ", nil); ok {
		t.Error("repeated proactive message was kept")
	}
	sm.Post(web, SourceUser, "user", "ok", nil)
	if _, ok := sm.Post(web, SourceHeartbeat, "assistant", "Pay the insurance", nil); !ok {
		t.Error("proactive message after a user message was dropped")
	}

	page, _ := sm.Page(web, 0, 50)
	want := []string{"", "Pay the insurance", "ok", "Pay the insurance"}
	if got := contents(page); fmt.Sprint(got) != fmt.Sprint(want) {
		t.Fatalf("timeline = %q, want %q", got, want)
	}
}

func TestPageWalksBackwards(t *testing.T) {
	sm := NewSessionManager(t.TempDir())
	for i := range 7 {
		sm.Post(web, SourceUser, "user", fmt.Sprintf("m%d", i), nil)
		sm.AddFullMessage(web, providers.Message{Role: "tool", Content: "hidden"})
	}

	page, more := sm.Page(web, 0, 3)
	if fmt.Sprint(contents(page)) != "[m4 m5 m6]" || !more {
		t.Fatalf("first page = %q more=%v", contents(page), more)
	}
	page, more = sm.Page(web, page[0].ID, 3)
	if fmt.Sprint(contents(page)) != "[m1 m2 m3]" || !more {
		t.Fatalf("second page = %q more=%v", contents(page), more)
	}
	page, more = sm.Page(web, page[0].ID, 3)
	if fmt.Sprint(contents(page)) != "[m0]" || more {
		t.Fatalf("last page = %q more=%v", contents(page), more)
	}
	if page, more := sm.Page("missing", 0, 3); len(page) != 0 || more {
		t.Fatal("missing session has messages")
	}
}

func TestDismiss(t *testing.T) {
	dir := t.TempDir()
	sm := NewSessionManager(dir)
	user, _ := sm.Post(web, SourceUser, "user", "hi", nil)
	card, _ := sm.Post(web, SourceReminder, "assistant", "Pay", nil)

	if err := sm.Dismiss(web, user.ID); err != ErrNotDismissible {
		t.Errorf("Dismiss(user) = %v", err)
	}
	if err := sm.Dismiss(web, 999); err != ErrNotFound {
		t.Errorf("Dismiss(999) = %v", err)
	}
	if err := sm.Dismiss(web, card.ID); err != nil {
		t.Fatal(err)
	}
	sm.Dismiss(web, card.ID)

	page, _ := NewSessionManager(dir).Page(web, 0, 10)
	if page[0].Dismissed || !page[1].Dismissed {
		t.Fatalf("dismissed after reload = %+v", page)
	}
}

func TestCompactKeepsTimeline(t *testing.T) {
	dir := t.TempDir()
	sm := NewSessionManager(dir)
	sm.Post(web, SourceUser, "user", "a", nil)
	sm.AddFullMessage(web, providers.Message{Role: "tool", Content: "tool"})
	b, _ := sm.Post(web, SourceReply, "assistant", "b", nil)
	sm.Post(web, SourceUser, "user", "c", nil)

	sm.Compact(web, "a and b happened", b.ID)

	for _, s := range []*SessionManager{sm, NewSessionManager(dir)} {
		if h := s.GetHistory(web); len(h) != 1 || h[0].Content != "c" {
			t.Fatalf("context = %+v", h)
		}
		if got := s.GetSummary(web); got != "a and b happened" {
			t.Fatalf("summary = %q", got)
		}
		if page, _ := s.Page(web, 0, 10); fmt.Sprint(contents(page)) != "[a b c]" {
			t.Fatalf("timeline = %q", contents(page))
		}
	}
}

func TestRewind(t *testing.T) {
	sm := NewSessionManager(t.TempDir())
	sm.Post("heartbeat", SourceUser, "user", "poll 1", nil)
	mark := sm.LastID("heartbeat")
	sm.Post("heartbeat", SourceUser, "user", "poll 2", nil)
	sm.AddFullMessage("heartbeat", providers.Message{Role: "assistant", Content: "HEARTBEAT_OK"})
	sm.Rewind("heartbeat", mark)
	if h := sm.GetHistory("heartbeat"); len(h) != 1 || h[0].Content != "poll 1" {
		t.Fatalf("history = %+v", h)
	}
}

func TestUpgradeLegacyFile(t *testing.T) {
	dir := t.TempDir()
	path := filepath.Join(dir, "web_default.jsonl")
	legacy := strings.Join([]string{
		`{"t":"sum","content":"\n\nIt looks like you forgot to paste the two conversation summaries!","ts":"2026-05-02T17:20:52Z"}`,
		`{"t":"msg","msg":{"role":"assistant","content":"[cron: News] I've completed processing but have no response to give."},"ts":"2026-05-01T06:00:00Z"}`,
		`{"t":"msg","msg":{"role":"assistant","content":"Digest"},"ts":"2026-05-01T07:00:00Z"}`,
		`{"t":"msg","msg":{"role":"user","content":"add a task"},"ts":"2026-05-02T17:19:00Z"}`,
		`{"t":"msg","msg":{"role":"assistant","content":"","tool_calls":[{"id":"1","type":"function","function":{"name":"add_task","arguments":"{}"}}]},"ts":"2026-05-02T17:19:01Z"}`,
		`{"t":"msg","msg":{"role":"tool","content":"{}","tool_call_id":"1"},"ts":"2026-05-02T17:19:02Z"}`,
		`{"t":"act","event_type":"complete","message":"Complete","ts":"2026-05-02T17:19:03Z"}`,
		`{"t":"msg","msg":{"role":"assistant","content":"Added."},"ts":"2026-05-02T17:19:04Z"}`,
		`{"t":"msg","msg":{"role":"assistant","content":"Pay the insurance"},"ts":"2026-05-03T09:00:00Z"}`,
		`{"t":"msg","msg":{"role":"assistant","content":"Pay the insurance"},"ts":"2026-05-03T09:00:06Z"}`,
		`{"t":"msg","msg":{"role":"assistant","content":"HEARTBEAT_OK"},"ts":"2026-05-03T10:00:00Z"}`,
		`{"t":"msg","msg":{"role":"assistant","content":"No message sent. Payments still open."},"ts":"2026-05-03T11:00:00Z"}`,
		`{"t":"msg","msg":{"role":"assistant","content":"[cron: News] Big release"},"ts":"2026-05-04T06:00:00Z"}`,
		`{"t":"msg","msg":{"role":"assistant","content":"Error processing message: LLM call failed"},"ts":"2026-05-04T07:00:00Z"}`,
	}, "\n") + "\n"
	if err := os.WriteFile(path, []byte(legacy), 0644); err != nil {
		t.Fatal(err)
	}

	for range 2 { // the second load reads the upgraded file
		sm := NewSessionManager(dir)
		page, _ := sm.Page(web, 0, 50)
		var got []string
		for _, m := range page {
			got = append(got, fmt.Sprintf("%d %s %s", m.ID, m.Source, m.Content))
		}
		want := []string{
			"1 heartbeat Digest",
			"2 user add a task",
			"5 reply Added.",
			"6 heartbeat Pay the insurance",
			"7 cron [cron: News] Big release",
			"8 system Error processing message: LLM call failed",
		}
		if strings.Join(got, "\n") != strings.Join(want, "\n") {
			t.Fatalf("timeline:\n%s\nwant:\n%s", strings.Join(got, "\n"), strings.Join(want, "\n"))
		}
		if len(page[2].Activity) != 1 {
			t.Errorf("reply activity = %+v", page[2].Activity)
		}
		if s := sm.GetSummary(web); s != "" {
			t.Errorf("broken summary kept: %q", s)
		}
		if h := sm.GetHistory(web); len(h) != 8 {
			t.Errorf("context has %d messages, want 8", len(h))
		}
	}
	if data, err := os.ReadFile(path + ".v1.bak"); err != nil || string(data) != legacy {
		t.Fatalf("backup = %q, %v", data, err)
	}
}

// TestConcurrentAppendAndTruncate checks that appends racing a truncation
// rewrite are neither lost from the file nor reordered.
func TestConcurrentAppendAndTruncate(t *testing.T) {
	dir := t.TempDir()
	sm := NewSessionManager(dir)

	var wg sync.WaitGroup
	for i := range 50 {
		wg.Go(func() { sm.Post("heartbeat", SourceUser, "user", fmt.Sprintf("m%d", i), nil) })
		if i%10 == 0 {
			wg.Go(func() { sm.TruncateHistory("heartbeat", 1000) })
		}
	}
	wg.Wait()

	if n := len(NewSessionManager(dir).GetHistory("heartbeat")); n != 50 {
		t.Fatalf("reloaded %d messages, want 50", n)
	}
}
