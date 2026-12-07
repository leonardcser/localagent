package session

import (
	"errors"
	"io/fs"
	"os"
	"strings"

	"localagent/pkg/logger"
)

// upgradeLegacy converts a session file written before messages had IDs and
// sources. It keeps a copy of the original next to it, then:
//   - numbers the messages in file order,
//   - infers the source of each visible message: the user's own messages, the
//     agent message that answers one (reply), "[cron: ...]" announcements,
//     error notices, and heartbeat check-ins for the remaining agent messages,
//   - drops the noise that used to reach the user (empty text, HEARTBEAT_OK,
//     the empty-reply placeholder, "No message sent" monologues) and
//     proactive messages repeating the previous one,
//   - drops the summary left by a failed merge that asked for the summaries.
//
// The summary of a legacy file covers messages that were already removed, so
// it keeps covering nothing that is still in the file.
func upgradeLegacy(path string, s *Session) error {
	if err := backup(path, path+".v1.bak"); err != nil {
		return err
	}

	kept := s.messages[:0]
	var lastVisible *storedMessage
	var id int64
	dropped := 0
	for _, m := range s.messages {
		m.Source = legacySource(m, lastVisible)
		if m.Source != "" && m.Source != SourceUser {
			repeat := lastVisible != nil && lastVisible.Source.Proactive() && m.Source.Proactive() &&
				strings.TrimSpace(lastVisible.Msg.Content) == strings.TrimSpace(m.Msg.Content)
			if IsNoise(m.Msg.Content) || (m.Source.Proactive() && legacySilence(m.Msg.Content)) || repeat {
				dropped++
				continue
			}
		}
		id++
		m.ID = id
		kept = append(kept, m)
		if m.Source != "" {
			lastVisible = &kept[len(kept)-1]
		}
	}
	s.messages = kept
	s.summaryUpto = 0
	if strings.Contains(s.Summary, "forgot to paste") {
		s.Summary = ""
	}

	logger.Info("session: upgraded %s (%d messages kept, %d dropped)", path, len(kept), dropped)
	return writeSession(path, s)
}

// legacySource infers where an old message came from. Tool calls and tool
// results stay without a source: the user never saw them.
func legacySource(m storedMessage, lastVisible *storedMessage) Source {
	switch {
	case m.Msg.Role == "user":
		return SourceUser
	case m.Msg.Role != "assistant" || len(m.Msg.ToolCalls) > 0:
		return ""
	case strings.HasPrefix(strings.TrimSpace(m.Msg.Content), "Error processing message:"):
		return SourceSystem
	case lastVisible != nil && lastVisible.Source == SourceUser:
		return SourceReply
	case strings.HasPrefix(strings.TrimSpace(m.Msg.Content), "[cron:"):
		return SourceCron
	default:
		return SourceHeartbeat
	}
}

// backup copies src to dst unless dst already exists.
func backup(src, dst string) error {
	if _, err := os.Stat(dst); err == nil {
		return nil
	} else if !errors.Is(err, fs.ErrNotExist) {
		return err
	}
	data, err := os.ReadFile(src)
	if err != nil {
		return err
	}
	return os.WriteFile(dst, data, 0644)
}

// legacySilence matches what old check-ins posted instead of staying silent:
// the HEARTBEAT_OK token, bare or wrapped in reasoning, and "No message sent"
// monologues.
func legacySilence(content string) bool {
	return strings.Contains(content, "HEARTBEAT_OK") || strings.HasPrefix(strings.TrimSpace(content), "No message sent")
}
