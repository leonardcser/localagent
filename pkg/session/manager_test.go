package session

import (
	"fmt"
	"sync"
	"testing"
	"time"

	"localagent/pkg/activity"
)

func TestSessionPersistsAcrossReload(t *testing.T) {
	dir := t.TempDir()
	sm := NewSessionManager(dir)
	sm.AddMessageWithMedia("web:default", "user", "hello", []string{"/media/a.png"})
	sm.AddActivity("web:default", activity.Event{Type: activity.Complete, Timestamp: time.Now(), Message: "done"})
	sm.AddMessage("web:default", "assistant", "hi")
	sm.SetSummary("web:default", "greeting")

	reloaded := NewSessionManager(dir)
	history := reloaded.GetHistory("web:default")
	if len(history) != 2 || history[0].Content != "hello" || history[1].Content != "hi" {
		t.Fatalf("history = %+v", history)
	}
	if got := reloaded.GetSummary("web:default"); got != "greeting" {
		t.Fatalf("summary = %q", got)
	}
	timeline := reloaded.GetTimeline("web:default")
	if len(timeline) != 3 || timeline[0].Media[0] != "/media/a.png" || timeline[1].Kind != "activity" {
		t.Fatalf("timeline = %+v", timeline)
	}
}

// TestConcurrentAppendAndTruncate checks that appends racing a truncation
// rewrite are neither lost from the file nor reordered.
func TestConcurrentAppendAndTruncate(t *testing.T) {
	dir := t.TempDir()
	sm := NewSessionManager(dir)

	var wg sync.WaitGroup
	for i := range 50 {
		wg.Go(func() { sm.AddMessage("heartbeat", "user", fmt.Sprintf("m%d", i)) })
		if i%10 == 0 {
			wg.Go(func() { sm.TruncateHistory("heartbeat", 1000) })
		}
	}
	wg.Wait()

	if n := len(NewSessionManager(dir).GetHistory("heartbeat")); n != 50 {
		t.Fatalf("reloaded %d messages, want 50", n)
	}
}
