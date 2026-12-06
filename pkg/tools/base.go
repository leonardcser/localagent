package tools

import (
	"context"

	"localagent/pkg/session"
)

// Tool is the interface that all tools must implement.
type Tool interface {
	Name() string
	Description() string
	Parameters() map[string]any
	Execute(ctx context.Context, args map[string]any) *ToolResult
}

// ContextualTool is an optional interface that tools can implement
// to receive the current message context (channel, chatID)
type ContextualTool interface {
	Tool
	SetContext(channel, chatID string)
}

// SourcedTool is an optional interface for tools that post messages to the
// user. The agent tells them the chat session to post to and what kind of
// turn they run in (a reply, a heartbeat, a cron job), which becomes the
// source of what they post.
type SourcedTool interface {
	Tool
	SetTurn(sessionKey string, src session.Source)
}

// DomainDeclarer is an optional interface that tools can implement
// to declare the external domains they need access to.
type DomainDeclarer interface {
	DeclaredDomains() []string
}

func ToolToSchema(tool Tool) map[string]any {
	return map[string]any{
		"type": "function",
		"function": map[string]any{
			"name":        tool.Name(),
			"description": tool.Description(),
			"parameters":  tool.Parameters(),
		},
	}
}
