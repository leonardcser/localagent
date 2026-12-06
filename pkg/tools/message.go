package tools

import (
	"context"
	"strings"

	"localagent/pkg/bus"
	"localagent/pkg/session"
)

type MessageTool struct {
	bus            *bus.MessageBus
	sessions       *session.SessionManager
	defaultChannel string
	defaultChatID  string
	sessionKey     string
	source         session.Source
	called         bool
	sent           string // last content sent this turn
}

func NewMessageTool(msgBus *bus.MessageBus, sessions *session.SessionManager) *MessageTool {
	return &MessageTool{bus: msgBus, sessions: sessions, source: session.SourceReply}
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

func (t *MessageTool) SetTurn(sessionKey string, src session.Source) {
	t.sessionKey, t.source = sessionKey, src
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

	key := t.sessionKey
	if key == "" {
		key = channel + ":" + chatID
	}
	t.sessions.Deliver(t.bus, key, channel, chatID, t.source, content, nil)

	t.called = true
	t.sent = content

	return &ToolResult{
		ForLLM: content,
		Silent: true,
	}
}
