package tools

import (
	"context"
	"fmt"
	"strings"

	"localagent/pkg/bus"
	"localagent/pkg/session"
)

type MessageTool struct {
	bus            *bus.MessageBus
	sessions       *session.SessionManager
	defaultChannel string
	defaultChatID  string
	called         bool
	sent           string // last content sent this turn
}

func NewMessageTool(msgBus *bus.MessageBus, sessions *session.SessionManager) *MessageTool {
	return &MessageTool{bus: msgBus, sessions: sessions}
}

func (t *MessageTool) Name() string {
	return "message"
}

func (t *MessageTool) Description() string {
	return "Send a message to the user outside a conversation, e.g. from a heartbeat or scheduled job. Never use it to answer the user: your reply is delivered already."
}

func (t *MessageTool) Parameters() map[string]any {
	return map[string]any{
		"type": "object",
		"properties": map[string]any{
			"content": map[string]any{
				"type":        "string",
				"description": "The message content to send",
			},
		},
		"required": []string{"content"},
	}
}

func (t *MessageTool) SetContext(channel, chatID string) {
	t.defaultChannel = channel
	t.defaultChatID = chatID
	t.called = false
	t.sent = ""
}

func (t *MessageTool) WasCalled() bool {
	return t.called
}

// Delivered reports whether content was already sent to the user this turn.
func (t *MessageTool) Delivered(content string) bool {
	return t.called && strings.TrimSpace(t.sent) == strings.TrimSpace(content)
}

func (t *MessageTool) Execute(ctx context.Context, args map[string]any) *ToolResult {
	content, ok := args["content"].(string)
	if !ok {
		return &ToolResult{ForLLM: "content is required", IsError: true}
	}

	channel := t.defaultChannel
	chatID := t.defaultChatID

	if channel == "" || chatID == "" {
		return &ToolResult{ForLLM: "No target channel/chat specified", IsError: true}
	}

	t.bus.PublishOutbound(bus.OutboundMessage{
		Channel: channel,
		ChatID:  chatID,
		Content: content,
	})

	if t.sessions != nil {
		sessionKey := fmt.Sprintf("%s:%s", channel, chatID)
		t.sessions.AddMessage(sessionKey, "assistant", content)
	}

	t.called = true
	t.sent = content

	return &ToolResult{
		ForLLM: content,
		Silent: true,
	}
}
