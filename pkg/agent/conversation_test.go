package agent

import (
	"context"
	"testing"
	"time"

	"localagent/pkg/bus"
	"localagent/pkg/constants"
	"localagent/pkg/providers"
)

func TestVoiceTurnFollowsUpInWebChat(t *testing.T) {
	p := &scriptedProvider{responses: []*providers.LLMResponse{
		{ToolCalls: []providers.ToolCall{{ID: "1", Name: "message", Arguments: map[string]any{"content": "Here is the link."}}}},
		{Content: "Sent it to your chat."},
	}}
	al := newTestLoop(t, p)

	_, err := al.processMessage(context.Background(), bus.InboundMessage{
		Channel:    constants.VoiceChannel,
		ChatID:     "default",
		SessionKey: "web:default",
		Content:    "send me the link",
	})
	if err != nil {
		t.Fatal(err)
	}

	if got := al.state.GetLastChannel(); got != "web:default" {
		t.Errorf("last channel = %q, want web:default: check-ins must not go to a call", got)
	}
	ctx, cancel := context.WithTimeout(context.Background(), time.Second)
	defer cancel()
	for _, want := range []string{"web: Here is the link.", "voice: Sent it to your chat."} {
		msg, ok := al.bus.SubscribeOutbound(ctx)
		if got := msg.Channel + ": " + msg.Content; !ok || got != want {
			t.Errorf("outbound = %q, want %q", got, want)
		}
	}
}
