package session

import (
	"regexp"
	"strings"
	"time"

	"localagent/pkg/activity"
)

// Source says where a chat message came from.
type Source string

const (
	SourceUser      Source = "user"      // typed by the user
	SourceVoice     Source = "voice"     // said by the user in a voice call
	SourceReply     Source = "reply"     // the agent answering the user
	SourceReminder  Source = "reminder"  // a task reminder firing
	SourceHeartbeat Source = "heartbeat" // the agent checking in on its own
	SourceCron      Source = "cron"      // a scheduled job's output
	SourceSystem    Source = "system"    // errors and other notices from the gateway
)

// Proactive reports whether the message was not asked for by the user.
func (s Source) Proactive() bool {
	switch s {
	case SourceReminder, SourceHeartbeat, SourceCron, SourceSystem:
		return true
	}
	return false
}

// Message is one entry of the chat the user sees. IDs increase with time and
// never change, so they can be used as paging cursors.
type Message struct {
	ID        int64
	Ts        time.Time
	Role      string
	Source    Source
	Content   string
	Media     []string
	Dismissed bool
	// Activity is the tool trace of the turn that produced a reply.
	Activity []activity.Event
}

// EmptyReply is what the agent answers when the model produced no text.
// It tells callers (cron, CLI) that nothing was said; it is never shown.
const EmptyReply = "I've completed processing but have no response to give."

var (
	heartbeatOK = regexp.MustCompile(`(?i)^[\s*_` + "`" + `"'.:-]*HEARTBEAT_OK[\s*_` + "`" + `"'.!]*$`)
	cronPrefix  = regexp.MustCompile(`^\[cron: [^\]]*\]\s*`)
)

// IsNoise reports whether an agent message carries nothing for the user:
// empty text, a bare HEARTBEAT_OK, or the empty-reply placeholder.
func IsNoise(content string) bool {
	text := strings.TrimSpace(cronPrefix.ReplaceAllString(strings.TrimSpace(content), ""))
	return text == "" || heartbeatOK.MatchString(text) || text == EmptyReply
}

// isSilentMonologue matches proactive output where the model explains why it
// is not messaging the user instead of staying silent: HEARTBEAT_OK wrapped in
// its reasoning, or "No message sent ...".
func isSilentMonologue(content string) bool {
	return strings.Contains(content, "HEARTBEAT_OK") || strings.HasPrefix(strings.TrimSpace(content), "No message sent")
}
