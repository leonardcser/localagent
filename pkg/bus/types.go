package bus

import "time"

type InboundMessage struct {
	Channel    string            `json:"channel"`
	SenderID   string            `json:"sender_id"`
	ChatID     string            `json:"chat_id"`
	Content    string            `json:"content"`
	Media      []string          `json:"media,omitempty"`
	SessionKey string            `json:"session_key"`
	Metadata   map[string]string `json:"metadata,omitempty"`
	Persisted  bool              `json:"persisted,omitempty"` // true if user message was already saved to session
}

// OutboundMessage is a chat message for a channel to show. ID, Source and
// Timestamp identify the stored message it was posted as.
type OutboundMessage struct {
	Channel   string    `json:"channel"`
	ChatID    string    `json:"chat_id"`
	Content   string    `json:"content"`
	Media     []string  `json:"media,omitempty"`
	ID        int64     `json:"id,omitempty"`
	Source    string    `json:"source,omitempty"`
	Timestamp time.Time `json:"timestamp"`
	Error     bool      `json:"error,omitempty"` // Content describes a failed turn
}

type MessageHandler func(InboundMessage) error
