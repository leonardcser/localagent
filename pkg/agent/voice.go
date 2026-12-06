package agent

import (
	"context"
	"fmt"
	"maps"
	"slices"
	"strings"
	"time"

	"localagent/pkg/prompts"
	"localagent/pkg/providers"
)

const triageTimeout = 10 * time.Second

// noThinking turns off reasoning on models whose chat template supports it.
var noThinking = map[string]any{"chat_template_kwargs": map[string]any{"enable_thinking": false}}

// VoiceTriage decides whether the latest user turn of a voice call needs the
// agent. It is one small LLM call without tools, history or reasoning, so a
// turn the voice engine handles on its own costs a fraction of a second and
// leaves no trace in the session.
func (al *AgentLoop) VoiceTriage(ctx context.Context, transcript string) (bool, error) {
	ctx, cancel := context.WithTimeout(ctx, triageTimeout)
	defer cancel()

	names := al.tools.List()
	slices.Sort(names)
	system := fmt.Sprintf(strings.TrimSpace(prompts.VoiceTriage),
		time.Now().Format("2006-01-02 15:04 (Monday)"), strings.Join(names, ", "))
	options := map[string]any{"max_tokens": 4, "temperature": 0.0}
	maps.Copy(options, noThinking)
	resp, err := al.provider.Chat(ctx, []providers.Message{
		{Role: "system", Content: system},
		{Role: "user", Content: transcript},
	}, nil, al.model, options)
	if err != nil {
		return false, err
	}
	return strings.Contains(strings.ToUpper(resp.Content), "AGENT"), nil
}
