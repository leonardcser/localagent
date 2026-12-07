package agent

import (
	"context"
	"slices"
	"strings"
	"testing"

	"localagent/pkg/bus"
	"localagent/pkg/config"
	"localagent/pkg/prompts"
	"localagent/pkg/providers"
	"localagent/pkg/tools"
)

// scriptedProvider answers each LLM call with the next response and records
// what it was sent.
type scriptedProvider struct {
	responses []*providers.LLMResponse
	systems   []string
	tools     [][]string
}

func (p *scriptedProvider) Chat(_ context.Context, messages []providers.Message, defs []providers.ToolDefinition, _ string, _ map[string]any) (*providers.LLMResponse, error) {
	p.systems = append(p.systems, messages[0].Content)
	var names []string
	for _, d := range defs {
		names = append(names, d.Function.Name)
	}
	p.tools = append(p.tools, names)
	r := p.responses[0]
	p.responses = p.responses[1:]
	return r, nil
}

func (p *scriptedProvider) GetDefaultModel() string { return "test" }

// recordTool ends the turn and remembers its arguments.
type recordTool struct{ args map[string]any }

func (t *recordTool) Name() string               { return "checkin" }
func (t *recordTool) Description() string        { return "decide" }
func (t *recordTool) Parameters() map[string]any { return map[string]any{"type": "object"} }
func (t *recordTool) Execute(_ context.Context, args map[string]any) *tools.ToolResult {
	t.args = args
	return &tools.ToolResult{ForLLM: "Recorded.", Silent: true, EndTurn: true}
}

func newTestLoop(t *testing.T, p providers.LLMProvider) *AgentLoop {
	t.Helper()
	t.Setenv("HOME", t.TempDir())
	cfg := config.DefaultConfig()
	cfg.Agents.Defaults.Workspace = t.TempDir()
	al := NewAgentLoop(cfg, bus.NewMessageBus(), p)
	t.Cleanup(al.Stop)
	return al
}

func TestCheckInEndsWithDecision(t *testing.T) {
	p := &scriptedProvider{responses: []*providers.LLMResponse{{
		ToolCalls: []providers.ToolCall{{ID: "1", Name: "checkin", Arguments: map[string]any{"action": "skip", "reason": "quiet"}}},
	}}}
	al := newTestLoop(t, p)
	decide := &recordTool{}

	if err := al.ProcessCheckIn(context.Background(), "Check-in at 10:00.", "web", "default", decide); err != nil {
		t.Fatal(err)
	}

	if len(p.systems) != 1 {
		t.Fatalf("LLM called %d times, want 1: the decision ends the turn", len(p.systems))
	}
	if !strings.Contains(p.systems[0], strings.TrimSpace(prompts.CheckInSystem)) {
		t.Error("check-in system prompt lacks the check-in rules")
	}
	for _, name := range checkInHidden {
		if slices.Contains(p.tools[0], name) {
			t.Errorf("check-in offers %s", name)
		}
	}
	if !slices.Contains(p.tools[0], "checkin") || !slices.Contains(p.tools[0], "query_tasks") {
		t.Errorf("check-in tools = %v", p.tools[0])
	}
	if decide.args["reason"] != "quiet" {
		t.Errorf("decision args = %v", decide.args)
	}
	if h := al.sessions.GetHistory(checkInSession); len(h) != 0 {
		t.Errorf("check-in left %d messages of history", len(h))
	}
	if _, ok := al.tools.Get("checkin"); ok {
		t.Error("the decision tool leaked into the shared registry")
	}
}

func TestUserTurnsGoWithoutCheckInRules(t *testing.T) {
	p := &scriptedProvider{responses: []*providers.LLMResponse{{Content: "Hi."}}}
	al := newTestLoop(t, p)

	if _, err := al.ProcessDirect(context.Background(), "hello", "cli:direct"); err != nil {
		t.Fatal(err)
	}
	if strings.Contains(p.systems[0], strings.TrimSpace(prompts.CheckInSystem)) {
		t.Error("user turn carries the check-in rules")
	}
	if !slices.Contains(p.tools[0], "message") {
		t.Error("user turn lost the message tool")
	}
}
