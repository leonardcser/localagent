package session

import (
	"bufio"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"sort"
	"strings"
	"sync"
	"time"

	"localagent/pkg/activity"
	"localagent/pkg/bus"
	"localagent/pkg/logger"
	"localagent/pkg/providers"
)

// JSONL record type discriminators
const (
	recMsg = "msg"
	recAct = "act"
	recSum = "sum"
	recDis = "dis"
)

// JSONL record types

type baseRecord struct {
	T string `json:"t"`
}

// msgRecord is a message of the conversation. Records with a source are shown
// to the user; the others (tool calls and results) only feed the model.
type msgRecord struct {
	T         string            `json:"t"`
	ID        int64             `json:"id"`
	Src       Source            `json:"src,omitempty"`
	Msg       providers.Message `json:"msg"`
	Ts        time.Time         `json:"ts"`
	Media     []string          `json:"media,omitempty"`
	Dismissed bool              `json:"dismissed,omitempty"`
}

type actRecord struct {
	T         string         `json:"t"`
	EventType string         `json:"event_type"`
	Message   string         `json:"message"`
	Detail    map[string]any `json:"detail,omitempty"`
	Ts        time.Time      `json:"ts"`
}

// sumRecord summarizes every message up to and including ID Upto.
type sumRecord struct {
	T       string    `json:"t"`
	Content string    `json:"content"`
	Upto    int64     `json:"upto"`
	Ts      time.Time `json:"ts"`
}

// disRecord marks a message as dismissed by the user.
type disRecord struct {
	T  string    `json:"t"`
	ID int64     `json:"id"`
	Ts time.Time `json:"ts"`
}

// Internal storage

type storedMessage struct {
	ID        int64
	Msg       providers.Message
	Ts        time.Time
	Media     []string
	Source    Source
	Dismissed bool
}

func (m storedMessage) visible() bool { return m.Source != "" }

func (m storedMessage) message() Message {
	return Message{
		ID:        m.ID,
		Ts:        m.Ts,
		Role:      m.Msg.Role,
		Source:    m.Source,
		Content:   m.Msg.Content,
		Media:     m.Media,
		Dismissed: m.Dismissed,
	}
}

// Session is one conversation. messages is the full log, oldest first; the
// model sees the summary plus the messages after summaryUpto.
type Session struct {
	Key         string
	messages    []storedMessage
	Activity    []activity.Event
	Summary     string
	summaryUpto int64
	lastID      int64
}

var (
	// ErrNotFound reports that a message does not exist.
	ErrNotFound = errors.New("message not found")
	// ErrNotDismissible reports a message the user asked for (their own or a reply).
	ErrNotDismissible = errors.New("only proactive messages can be dismissed")
)

type SessionManager struct {
	sessions map[string]*Session
	mu       sync.RWMutex
	storage  string
	onPost   func(key string, msg Message)
}

// OnPost registers fn to be called with every message Post keeps.
func (sm *SessionManager) OnPost(fn func(key string, msg Message)) {
	sm.mu.Lock()
	sm.onPost = fn
	sm.mu.Unlock()
}

func NewSessionManager(storage string) *SessionManager {
	sm := &SessionManager{
		sessions: make(map[string]*Session),
		storage:  storage,
	}

	if storage != "" {
		os.MkdirAll(storage, 0755)
		sm.loadSessions()
	}

	return sm
}

func (sm *SessionManager) getOrCreate(key string) *Session {
	s, ok := sm.sessions[key]
	if !ok {
		s = &Session{Key: key}
		sm.sessions[key] = s
	}
	return s
}

// add appends a message to the session and its file. Callers hold sm.mu.
func (sm *SessionManager) add(key string, msg providers.Message, src Source, media []string) storedMessage {
	s := sm.getOrCreate(key)
	s.lastID++
	m := storedMessage{ID: s.lastID, Msg: msg, Ts: time.Now(), Media: media, Source: src}
	s.messages = append(s.messages, m)
	sm.appendRecord(key, msgRecord{T: recMsg, ID: m.ID, Src: src, Msg: msg, Ts: m.Ts, Media: media})
	return m
}

// AddFullMessage stores a message the model needs but the user does not see,
// such as tool calls and their results.
func (sm *SessionManager) AddFullMessage(sessionKey string, msg providers.Message) {
	sm.mu.Lock()
	defer sm.mu.Unlock()
	sm.add(sessionKey, msg, "", nil)
}

// Post stores a message the user sees and returns it. Agent messages that
// carry nothing (see IsNoise) are dropped, and so is a proactive message that
// repeats the previous visible one; ok is false then.
func (sm *SessionManager) Post(sessionKey string, src Source, role, content string, media []string) (msg Message, ok bool) {
	if role == "assistant" && len(media) == 0 {
		if IsNoise(content) || (src.Proactive() && isSilentMonologue(content)) {
			return Message{}, false
		}
	}

	sm.mu.Lock()
	if src.Proactive() && len(media) == 0 {
		if last, found := sm.lastVisible(sessionKey); found && last.Source.Proactive() &&
			strings.TrimSpace(last.Msg.Content) == strings.TrimSpace(content) {
			sm.mu.Unlock()
			return Message{}, false
		}
	}
	msg = sm.add(sessionKey, providers.Message{Role: role, Content: content}, src, media).message()
	onPost := sm.onPost
	sm.mu.Unlock()

	if onPost != nil {
		onPost(sessionKey, msg)
	}
	return msg, true
}

// Deliver posts an agent message to a session and, when it is kept,
// publishes it to channel:chatID. System messages are marked as errors.
func (sm *SessionManager) Deliver(b *bus.MessageBus, sessionKey, channel, chatID string, src Source, content string, media []string) (Message, bool) {
	msg, ok := sm.Post(sessionKey, src, "assistant", content, media)
	if ok {
		b.PublishOutbound(bus.OutboundMessage{
			Channel:   channel,
			ChatID:    chatID,
			Content:   msg.Content,
			Media:     msg.Media,
			ID:        msg.ID,
			Source:    string(msg.Source),
			Timestamp: msg.Ts,
			Error:     src == SourceSystem,
		})
	}
	return msg, ok
}

func (sm *SessionManager) lastVisible(key string) (storedMessage, bool) {
	s, ok := sm.sessions[key]
	if !ok {
		return storedMessage{}, false
	}
	for i := len(s.messages) - 1; i >= 0; i-- {
		if s.messages[i].visible() {
			return s.messages[i], true
		}
	}
	return storedMessage{}, false
}

func (sm *SessionManager) AddActivity(sessionKey string, evt activity.Event) {
	sm.mu.Lock()
	defer sm.mu.Unlock()
	s := sm.getOrCreate(sessionKey)
	s.Activity = append(s.Activity, evt)
	sm.appendRecord(sessionKey, actRecord{
		T:         recAct,
		EventType: string(evt.Type),
		Message:   evt.Message,
		Detail:    evt.Detail,
		Ts:        evt.Timestamp,
	})
}

// GetHistory returns what the model sees of the session: the messages the
// summary does not cover.
func (sm *SessionManager) GetHistory(key string) []providers.Message {
	msgs, _ := sm.Context(key)
	return msgs
}

// Context is GetHistory with the ID of each message, for summarization.
func (sm *SessionManager) Context(key string) ([]providers.Message, []int64) {
	sm.mu.RLock()
	defer sm.mu.RUnlock()

	s, ok := sm.sessions[key]
	if !ok {
		return []providers.Message{}, nil
	}
	msgs := make([]providers.Message, 0, len(s.messages))
	ids := make([]int64, 0, len(s.messages))
	for _, m := range s.messages {
		if m.ID > s.summaryUpto {
			msgs = append(msgs, m.Msg)
			ids = append(ids, m.ID)
		}
	}
	return msgs, ids
}

// Page returns up to limit visible messages older than before (from the
// newest when before is 0), oldest first, and whether older ones exist.
// Replies carry the activity of their turn.
func (sm *SessionManager) Page(key string, before int64, limit int) ([]Message, bool) {
	sm.mu.RLock()
	defer sm.mu.RUnlock()

	s, ok := sm.sessions[key]
	if !ok {
		return []Message{}, false
	}
	end := len(s.messages)
	if before > 0 {
		end = sort.Search(len(s.messages), func(i int) bool { return s.messages[i].ID >= before })
	}

	var picked []int
	hasMore := false
	for i := end - 1; i >= 0; i-- {
		if !s.messages[i].visible() {
			continue
		}
		if len(picked) == limit {
			hasMore = true
			break
		}
		picked = append(picked, i)
	}
	slices.Reverse(picked)

	page := make([]Message, len(picked))
	for n, i := range picked {
		m := s.messages[i].message()
		if m.Source == SourceReply || m.Source == SourceSystem {
			m.Activity = s.turnActivity(i)
		}
		page[n] = m
	}
	return page, hasMore
}

// turnActivity returns the activity recorded between the visible message
// before messages[i] and messages[i] itself.
func (s *Session) turnActivity(i int) []activity.Event {
	var from time.Time
	for j := i - 1; j >= 0; j-- {
		if s.messages[j].visible() {
			from = s.messages[j].Ts
			break
		}
	}
	to := s.messages[i].Ts
	start := sort.Search(len(s.Activity), func(k int) bool { return s.Activity[k].Timestamp.After(from) })
	var events []activity.Event
	for _, evt := range s.Activity[start:] {
		if evt.Timestamp.After(to) {
			break
		}
		events = append(events, evt)
	}
	return events
}

// Dismiss hides a proactive message from the user's timeline.
func (sm *SessionManager) Dismiss(key string, id int64) error {
	sm.mu.Lock()
	defer sm.mu.Unlock()

	s, ok := sm.sessions[key]
	if !ok {
		return ErrNotFound
	}
	i, found := slices.BinarySearchFunc(s.messages, id, func(m storedMessage, id int64) int {
		return cmpID(m.ID, id)
	})
	if !found || !s.messages[i].visible() {
		return ErrNotFound
	}
	m := &s.messages[i]
	if !m.Source.Proactive() {
		return ErrNotDismissible
	}
	if !m.Dismissed {
		m.Dismissed = true
		sm.appendRecord(key, disRecord{T: recDis, ID: id, Ts: time.Now()})
	}
	return nil
}

func cmpID(a, b int64) int {
	switch {
	case a < b:
		return -1
	case a > b:
		return 1
	}
	return 0
}

func (sm *SessionManager) GetSummary(key string) string {
	sm.mu.RLock()
	defer sm.mu.RUnlock()

	s, ok := sm.sessions[key]
	if !ok {
		return ""
	}
	return s.Summary
}

// Compact replaces the messages up to and including ID upto with summary in
// what the model sees. Messages the user sees stay in the log; tool calls and
// results that the summary covers are dropped.
func (sm *SessionManager) Compact(key, summary string, upto int64) {
	sm.mu.Lock()
	defer sm.mu.Unlock()

	s, ok := sm.sessions[key]
	if !ok {
		return
	}
	s.Summary = summary
	s.summaryUpto = upto
	s.messages = slices.DeleteFunc(s.messages, func(m storedMessage) bool {
		return m.ID <= upto && !m.visible()
	})
	sm.rewriteFile(key, s)
}

// TruncateHistory keeps only the last keepLast messages.
func (sm *SessionManager) TruncateHistory(key string, keepLast int) {
	sm.mu.Lock()
	defer sm.mu.Unlock()

	s, ok := sm.sessions[key]
	if !ok {
		return
	}

	if keepLast <= 0 {
		s.messages = nil
		s.Activity = nil
	} else if len(s.messages) > keepLast {
		kept := make([]storedMessage, keepLast)
		copy(kept, s.messages[len(s.messages)-keepLast:])
		s.messages = kept

		cutoff := kept[0].Ts
		s.Activity = slices.DeleteFunc(s.Activity, func(a activity.Event) bool {
			return a.Timestamp.Before(cutoff)
		})
	}

	sm.rewriteFile(key, s)
}

// LastID returns the ID of the newest message of the session, 0 if none.
func (sm *SessionManager) LastID(key string) int64 {
	sm.mu.RLock()
	defer sm.mu.RUnlock()
	if s, ok := sm.sessions[key]; ok {
		return s.lastID
	}
	return 0
}

// Rewind drops the messages newer than ID after (see LastID) and the activity
// recorded since, undoing the turns that added them.
func (sm *SessionManager) Rewind(key string, after int64) {
	sm.mu.Lock()
	defer sm.mu.Unlock()

	s, ok := sm.sessions[key]
	if !ok {
		return
	}
	i := sort.Search(len(s.messages), func(i int) bool { return s.messages[i].ID > after })
	if i == len(s.messages) {
		return
	}
	cutoff := s.messages[i].Ts
	s.messages = s.messages[:i]
	s.Activity = slices.DeleteFunc(s.Activity, func(a activity.Event) bool {
		return !a.Timestamp.Before(cutoff)
	})
	sm.rewriteFile(key, s)
}

// File I/O

func sanitizeFilename(key string) string {
	return strings.ReplaceAll(key, ":", "_")
}

func validateFilename(filename string) bool {
	return filename != "." && filepath.IsLocal(filename) && !strings.ContainsAny(filename, `/\`)
}

func (sm *SessionManager) path(key string) (string, bool) {
	if sm.storage == "" {
		return "", false
	}
	filename := sanitizeFilename(key)
	if !validateFilename(filename) {
		return "", false
	}
	return filepath.Join(sm.storage, filename+".jsonl"), true
}

// appendRecord appends one record to the session file. Callers hold sm.mu,
// which orders appends and keeps them from racing a rewriteFile.
func (sm *SessionManager) appendRecord(key string, record any) {
	path, ok := sm.path(key)
	if !ok {
		return
	}

	data, err := json.Marshal(record)
	if err != nil {
		logger.Warn("session: failed to marshal record for %s: %v", key, err)
		return
	}
	data = append(data, '\n')

	f, err := os.OpenFile(path, os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0644)
	if err != nil {
		logger.Warn("session: failed to open %s for append: %v", path, err)
		return
	}
	defer f.Close()

	if _, err := f.Write(data); err != nil {
		logger.Warn("session: failed to append to %s: %v", path, err)
	}
}

func (sm *SessionManager) rewriteFile(key string, s *Session) {
	path, ok := sm.path(key)
	if !ok {
		return
	}
	if err := writeSession(path, s); err != nil {
		logger.Warn("session: failed to rewrite %s: %v", path, err)
	}
}

// writeSession atomically replaces the file at path with the session.
func writeSession(path string, s *Session) error {
	tmpPath := path + ".tmp"
	f, err := os.Create(tmpPath)
	if err != nil {
		return err
	}

	w := bufio.NewWriter(f)
	enc := json.NewEncoder(w)

	if s.Summary != "" {
		enc.Encode(sumRecord{T: recSum, Content: s.Summary, Upto: s.summaryUpto, Ts: time.Now()})
	}

	// Interleave messages and activity by timestamp
	mi, ai := 0, 0
	for mi < len(s.messages) || ai < len(s.Activity) {
		writeMsg := false
		if mi < len(s.messages) && ai < len(s.Activity) {
			writeMsg = !s.messages[mi].Ts.After(s.Activity[ai].Timestamp)
		} else {
			writeMsg = mi < len(s.messages)
		}

		if writeMsg {
			m := s.messages[mi]
			enc.Encode(msgRecord{T: recMsg, ID: m.ID, Src: m.Source, Msg: m.Msg, Ts: m.Ts, Media: m.Media, Dismissed: m.Dismissed})
			mi++
		} else {
			a := s.Activity[ai]
			enc.Encode(actRecord{
				T:         recAct,
				EventType: string(a.Type),
				Message:   a.Message,
				Detail:    a.Detail,
				Ts:        a.Timestamp,
			})
			ai++
		}
	}

	err = w.Flush()
	if cerr := f.Close(); err == nil {
		err = cerr
	}
	if err == nil {
		err = os.Rename(tmpPath, path)
	}
	if err != nil {
		os.Remove(tmpPath)
	}
	return err
}

// Loading

func (sm *SessionManager) loadSessions() {
	files, err := os.ReadDir(sm.storage)
	if err != nil {
		return
	}

	for _, file := range files {
		if file.IsDir() || filepath.Ext(file.Name()) != ".jsonl" {
			continue
		}
		path := filepath.Join(sm.storage, file.Name())
		if err := sm.loadJSONL(path); err != nil {
			logger.Warn("session: failed to load %s: %v", path, err)
		}
	}
}

func (sm *SessionManager) loadJSONL(path string) error {
	f, err := os.Open(path)
	if err != nil {
		return err
	}
	defer f.Close()

	name := strings.TrimSuffix(filepath.Base(path), ".jsonl")
	key := strings.ReplaceAll(name, "_", ":")

	s := &Session{Key: key}
	legacy := false
	dismissed := map[int64]bool{}

	scanner := bufio.NewScanner(f)
	scanner.Buffer(make([]byte, 0, 4096), 10*1024*1024) // 10MB max line

	for scanner.Scan() {
		line := scanner.Bytes()
		if len(line) == 0 {
			continue
		}

		var base baseRecord
		if err := json.Unmarshal(line, &base); err != nil {
			continue
		}

		switch base.T {
		case recMsg:
			var rec msgRecord
			if err := json.Unmarshal(line, &rec); err != nil {
				continue
			}
			if rec.ID == 0 {
				legacy = true
			}
			s.messages = append(s.messages, storedMessage{
				ID: rec.ID, Msg: rec.Msg, Ts: rec.Ts, Media: rec.Media, Source: rec.Src, Dismissed: rec.Dismissed,
			})

		case recAct:
			var rec actRecord
			if err := json.Unmarshal(line, &rec); err != nil {
				continue
			}
			s.Activity = append(s.Activity, activity.Event{
				Type:      activity.EventType(rec.EventType),
				Timestamp: rec.Ts,
				Message:   rec.Message,
				Detail:    rec.Detail,
			})

		case recSum:
			var rec sumRecord
			if err := json.Unmarshal(line, &rec); err != nil {
				continue
			}
			s.Summary, s.summaryUpto = rec.Content, rec.Upto // last summary wins

		case recDis:
			var rec disRecord
			if err := json.Unmarshal(line, &rec); err == nil {
				dismissed[rec.ID] = true
			}
		}
	}
	if err := scanner.Err(); err != nil {
		return err
	}
	f.Close()

	sort.SliceStable(s.Activity, func(i, j int) bool {
		return s.Activity[i].Timestamp.Before(s.Activity[j].Timestamp)
	})
	if legacy {
		if err := upgradeLegacy(path, s); err != nil {
			return fmt.Errorf("upgrade: %w", err)
		}
	}
	for i := range s.messages {
		if dismissed[s.messages[i].ID] {
			s.messages[i].Dismissed = true
		}
		s.lastID = max(s.lastID, s.messages[i].ID)
	}

	sm.sessions[key] = s
	return nil
}
