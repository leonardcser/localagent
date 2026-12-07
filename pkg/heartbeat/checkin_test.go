package heartbeat

import (
	"context"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"localagent/pkg/bus"
	"localagent/pkg/news"
	"localagent/pkg/session"
	"localagent/pkg/todo"
	"localagent/pkg/tools"
)

var (
	release = news.Story{ID: "hn:1", Source: "Hacker News", Title: "Model X released", URL: "https://example.com/x", Discussion: "https://news.ycombinator.com/item?id=1"}
	library = news.Story{ID: "hn:2", Source: "Hacker News", Title: "Some library 2.0", URL: "https://example.com/lib", Discussion: "https://news.ycombinator.com/item?id=2"}
	rent    = todo.Task{ID: "t1", Title: "Pay rent", Status: "todo", Due: "2026-12-07"}
)

// checkInEnv is a heartbeat service whose agent is a script.
type checkInEnv struct {
	hs      *HeartbeatService
	bus     *bus.MessageBus
	tasks   []todo.Task
	stories []news.Story
	prompts []string
	// act decides each check-in the agent runs.
	act func(decide tools.Tool) *tools.ToolResult
}

func newCheckInEnv(t *testing.T) *checkInEnv {
	t.Helper()
	workspace := t.TempDir()
	e := &checkInEnv{bus: bus.NewMessageBus()}
	e.hs = NewHeartbeatService(workspace, 60, 3, true)
	e.hs.SetBus(e.bus)
	e.hs.SetSessionManager(session.NewSessionManager(filepath.Join(workspace, "sessions")))
	e.hs.state.SetLastChannel("web:default")
	e.hs.SetSources(Sources{
		Tasks:   func() []todo.Task { return e.tasks },
		Stories: func(context.Context) ([]news.Story, error) { return e.stories, nil },
	})
	e.hs.SetCheckIn(func(ctx context.Context, prompt, channel, chatID string, decide tools.Tool) error {
		e.prompts = append(e.prompts, prompt)
		if e.act != nil {
			e.act(decide)
		}
		return nil
	})
	return e
}

func send(message string, stories ...string) map[string]any {
	ids := make([]any, len(stories))
	for i, s := range stories {
		ids[i] = s
	}
	return map[string]any{"action": "send", "reason": "big release", "message": message, "stories": ids}
}

func TestCheckInShowsEverythingAndWhatWasSent(t *testing.T) {
	e := newCheckInEnv(t)
	now := time.Date(2026, 12, 7, 10, 0, 0, 0, time.Local)
	e.tasks, e.stories = []todo.Task{rent}, []news.Story{release, library}
	msg := "[Model X](https://example.com/x) just dropped."
	e.act = func(decide tools.Tool) *tools.ToolResult {
		return decide.Execute(context.Background(), send(msg, "hn:1"))
	}

	e.hs.runCheckIn(now)
	for _, want := range []string{"[hn:1] Model X released", "link: https://example.com/x", "[hn:2]", "Pay rent (due today)", "Sent in the last 48 hours\nNothing."} {
		if !strings.Contains(e.prompts[0], want) {
			t.Errorf("prompt lacks %q:\n%s", want, e.prompts[0])
		}
	}
	out, _ := e.bus.SubscribeOutbound(context.Background())
	if out.Content != msg || out.Source != string(session.SourceHeartbeat) {
		t.Fatalf("outbound = %+v", out)
	}

	// The next check-in shows the same world and the message, which counts
	// against the budget.
	e.act = nil
	e.hs.runCheckIn(now.Add(time.Hour))
	if p := e.prompts[1]; !strings.Contains(p, "[hn:1]") || !strings.Contains(p, "Messages sent today: 1 of 3.") || !strings.Contains(p, "- Mon 10:00: "+msg) {
		t.Errorf("prompt after send:\n%s", p)
	}

	// The sent message survives a restart and is forgotten after two days.
	l := newSentLog(e.hs.workspace)
	if got := l.recent(now.Add(time.Hour)); len(got) != 1 || got[0].Text != msg {
		t.Errorf("reloaded sent = %+v", got)
	}
	if got := l.recent(now.Add(49 * time.Hour)); len(got) != 0 {
		t.Errorf("sent after two days = %+v", got)
	}
}

func TestCheckInStopsAtDailyBudget(t *testing.T) {
	e := newCheckInEnv(t)
	now := time.Date(2026, 12, 7, 10, 0, 0, 0, time.Local)
	for i := range 3 {
		e.hs.sent.add(string(rune('a'+i)), now)
	}
	e.stories = []news.Story{release}
	e.hs.runCheckIn(now)
	if len(e.prompts) != 0 {
		t.Fatal("check-in over budget asked the agent")
	}
	e.hs.runCheckIn(now.Add(16 * time.Hour))
	if len(e.prompts) != 1 {
		t.Fatal("budget did not reset the next day")
	}
}

func TestDecisionRequiresStoryLinks(t *testing.T) {
	ctx := context.Background()
	for name, tc := range map[string]struct {
		args map[string]any
		ok   bool
	}{
		"skip":            {map[string]any{"action": "skip", "reason": "nothing big"}, true},
		"no reason":       {map[string]any{"action": "skip"}, false},
		"send linked":     {send("[Model X](https://example.com/x) is out", "hn:1"), true},
		"discussion link": {send("Model X, see https://news.ycombinator.com/item?id=1", "hn:1"), true},
		"send unlinked":   {send("Model X is out", "hn:1"), false},
		"unknown story":   {send("https://example.com/y", "hn:9"), false},
		"empty message":   {send(" "), false},
		"too long":        {send(strings.Repeat("a", 281)), false},
		"long link":       {send("[Model X](https://example.com/x" + strings.Repeat("y", 300) + ")"), true},
		"bad action":      {map[string]any{"action": "maybe", "reason": "?"}, false},
	} {
		d := newDecisionTool([]news.Story{release})
		res := d.Execute(ctx, tc.args)
		if res.IsError == tc.ok || res.EndTurn != tc.ok {
			t.Errorf("%s: result = %+v", name, res)
		}
		if got := d.result(); tc.ok && got.Send != (tc.args["action"] == "send") {
			t.Errorf("%s: decision = %+v", name, got)
		}
	}

	d := newDecisionTool(nil)
	d.Execute(ctx, map[string]any{"action": "skip", "reason": "quiet"})
	if res := d.Execute(ctx, send("hi")); !res.IsError {
		t.Error("second decision was accepted")
	}
	if got := newDecisionTool(nil).result(); got.Send {
		t.Error("undecided check-in sends")
	}
}
