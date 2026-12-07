package heartbeat

import (
	"context"
	"fmt"
	"regexp"
	"strings"
	"unicode/utf8"

	"localagent/pkg/news"
	"localagent/pkg/tools"
)

// maxMessage caps a check-in message: it is a phone notification. Markdown
// link targets do not count.
const maxMessage = 280

var linkTarget = regexp.MustCompile(`\]\([^)]*\)`)

// Decision is the outcome of a check-in.
type Decision struct {
	Send    bool
	Message string
	Reason  string
}

// decisionTool is the tool that ends a check-in: the model either sends one
// message or skips, and gives the reason either way. A message that cites a
// story must contain its link.
type decisionTool struct {
	stories  map[string]news.Story
	decision *Decision
}

func newDecisionTool(stories []news.Story) *decisionTool {
	byID := make(map[string]news.Story, len(stories))
	for _, s := range stories {
		byID[s.ID] = s
	}
	return &decisionTool{stories: byID}
}

func (t *decisionTool) Name() string { return "checkin" }

func (t *decisionTool) Description() string {
	return "Finish this check-in. Call it exactly once: action \"skip\" stays silent, action \"send\" delivers message to the user's phone. Give the reason either way."
}

func (t *decisionTool) Parameters() map[string]any {
	return map[string]any{
		"type": "object",
		"properties": map[string]any{
			"action": map[string]any{
				"type": "string",
				"enum": []string{"skip", "send"},
			},
			"reason": map[string]any{
				"type":        "string",
				"description": "One sentence: why this deserves an interruption, or why it does not.",
			},
			"message": map[string]any{
				"type":        "string",
				"description": "For send: the message, in Markdown. Link every story as [title](link).",
			},
			"stories": map[string]any{
				"type":        "array",
				"items":       map[string]any{"type": "string"},
				"description": "For send: the IDs of the stories the message mentions, e.g. hn:41234567.",
			},
		},
		"required": []string{"action", "reason"},
	}
}

func (t *decisionTool) Execute(_ context.Context, args map[string]any) *tools.ToolResult {
	if t.decision != nil {
		return tools.ErrorResult("This check-in is already decided.")
	}
	action, _ := args["action"].(string)
	reason, _ := args["reason"].(string)
	message, _ := args["message"].(string)
	reason, message = strings.TrimSpace(reason), strings.TrimSpace(message)
	if reason == "" {
		return tools.ErrorResult("reason is required.")
	}

	switch action {
	case "skip":
		t.decision = &Decision{Reason: reason}
	case "send":
		if message == "" {
			return tools.ErrorResult("message is required to send.")
		}
		if n := utf8.RuneCountInString(linkTarget.ReplaceAllString(message, "]")); n > maxMessage {
			return tools.ErrorResult(fmt.Sprintf("message is %d characters; keep it under %d: one or two short sentences, the most important item only.", n, maxMessage))
		}
		if err := t.checkLinks(message, args["stories"]); err != nil {
			return tools.ErrorResult(err.Error())
		}
		t.decision = &Decision{Send: true, Message: message, Reason: reason}
	default:
		return tools.ErrorResult(`action must be "skip" or "send".`)
	}
	return &tools.ToolResult{ForLLM: "Recorded.", Silent: true, EndTurn: true}
}

// checkLinks makes sure every cited story is one of this check-in's and its
// link is in the message.
func (t *decisionTool) checkLinks(message string, cited any) error {
	ids, _ := cited.([]any)
	var missing []string
	for _, raw := range ids {
		id, _ := raw.(string)
		s, ok := t.stories[id]
		if !ok {
			return fmt.Errorf("unknown story %q: cite the IDs listed in this check-in", id)
		}
		if !strings.Contains(message, s.URL) && !strings.Contains(message, s.Discussion) {
			missing = append(missing, fmt.Sprintf("[%s](%s)", s.Title, s.URL))
		}
	}
	if len(missing) > 0 {
		return fmt.Errorf("the message must link every story it mentions. Add: %s", strings.Join(missing, ", "))
	}
	return nil
}

// result returns the decision. A check-in the model ended without deciding
// stays silent.
func (t *decisionTool) result() Decision {
	if t.decision == nil {
		return Decision{Reason: "no decision made"}
	}
	return *t.decision
}

var _ tools.Tool = (*decisionTool)(nil)
