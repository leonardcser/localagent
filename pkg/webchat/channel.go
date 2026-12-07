package webchat

import (
	"context"
	"fmt"
	"net"
	"net/url"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"localagent/pkg/activity"
	"localagent/pkg/bus"
	"localagent/pkg/channels"
	"localagent/pkg/config"
	"localagent/pkg/imagegen"
	"localagent/pkg/logger"
	"localagent/pkg/session"
	"localagent/pkg/todo"
	"localagent/pkg/utils"
	"localagent/pkg/voice"
)

// WebSessionKey is the single conversation the web UI shows. Voice calls
// join it too.
const WebSessionKey = "web:default"

// OutgoingEvent is one server-sent event. Message events ("message") carry
// the fields of a ChatMessage, the same shape GET /api/history returns;
// "dismissed" events carry its id.
type OutgoingEvent struct {
	Type string `json:"type"`
	*ChatMessage
	Event      *ActivityData `json:"event,omitempty"`
	Processing *bool         `json:"processing,omitempty"`
	ClientID   string        `json:"client_id,omitempty"`
	Action     string        `json:"action,omitempty"`
	TaskData   *todo.Task    `json:"task,omitempty"`
	BlockData  *todo.Block   `json:"block,omitempty"`
	LinkData   *todo.Link    `json:"link,omitempty"`
	Areas      []todo.Area   `json:"areas,omitempty"`
}

// ChatMessage is a message of the chat timeline as the API sends it.
type ChatMessage struct {
	ID        int64          `json:"id"`
	Ts        time.Time      `json:"ts"`
	Role      string         `json:"role,omitempty"`
	Source    string         `json:"source,omitempty"`
	Content   string         `json:"content,omitempty"`
	Media     []string       `json:"media,omitempty"`
	Dismissed bool           `json:"dismissed"`
	Activity  []ActivityData `json:"activity,omitempty"`
}

func chatMessage(m session.Message) *ChatMessage {
	cm := &ChatMessage{
		ID:        m.ID,
		Ts:        m.Ts,
		Role:      m.Role,
		Source:    string(m.Source),
		Content:   m.Content,
		Media:     mediaNames(m.Media),
		Dismissed: m.Dismissed,
	}
	for _, evt := range m.Activity {
		cm.Activity = append(cm.Activity, activityData(evt))
	}
	return cm
}

func activityData(evt activity.Event) ActivityData {
	return ActivityData{
		EventType: string(evt.Type),
		Timestamp: evt.Timestamp.Format(time.RFC3339Nano),
		Message:   evt.Message,
		Detail:    evt.Detail,
	}
}

// mediaNames strips stored upload paths down to the names the API uses.
// Generated images are stored as their result URL and pass through.
func mediaNames(paths []string) []string {
	if len(paths) == 0 {
		return nil
	}
	names := make([]string, len(paths))
	for i, p := range paths {
		if strings.HasPrefix(p, "/api/") {
			names[i] = p
		} else {
			names[i] = filepath.Base(p)
		}
	}
	return names
}

type ActivityData struct {
	EventType string         `json:"event_type"`
	Timestamp string         `json:"timestamp"`
	Message   string         `json:"message"`
	Detail    map[string]any `json:"detail,omitempty"`
}

type sseClient struct {
	id     string
	events chan OutgoingEvent
	active bool
}

type WebChatChannel struct {
	*channels.BaseChannel
	config      *config.WebChatConfig
	server      *Server
	sessions    *session.SessionManager
	todoService *todo.TodoService
	dataDir     string
	stt         config.STTConfig
	tts         config.TTSConfig
	image       config.ImageConfig
	images      *imagegen.Store
	clients     map[string]*sseClient
	mu          sync.RWMutex
	processing  atomic.Bool
	voice       *voice.Channel
}

func NewWebChatChannel(cfg *config.WebChatConfig, msgBus *bus.MessageBus, dataDir string, stt config.STTConfig, tts config.TTSConfig, image config.ImageConfig, images *imagegen.Store) *WebChatChannel {
	base := channels.NewBaseChannel("web", msgBus)
	ch := &WebChatChannel{
		BaseChannel: base,
		config:      cfg,
		dataDir:     dataDir,
		stt:         stt,
		tts:         tts,
		image:       image,
		images:      images,
		clients:     make(map[string]*sseClient),
	}
	return ch
}

func (ch *WebChatChannel) GetPushManager() *PushManager {
	if ch.server != nil {
		return ch.server.pushManager
	}
	return nil
}

// SetSessionManager connects the chat to its session. Every message posted
// to the web session (the user's from any device or call, replies, check-ins,
// reminders) reaches the clients as a "message" event.
func (ch *WebChatChannel) SetSessionManager(sm *session.SessionManager) {
	ch.sessions = sm
	sm.OnPost(func(key string, msg session.Message) {
		if key == WebSessionKey {
			ch.broadcast(OutgoingEvent{Type: "message", ChatMessage: chatMessage(msg)})
		}
	})
}

func (ch *WebChatChannel) SetTodoService(ts *todo.TodoService) {
	ch.todoService = ts
}

func (ch *WebChatChannel) Start(ctx context.Context) error {
	addr := net.JoinHostPort(ch.config.Host, strconv.Itoa(ch.config.Port))
	server := NewServer(ch)
	if err := server.Start(addr); err != nil {
		server.Stop(ctx)
		return fmt.Errorf("webchat listen on %s: %w", addr, err)
	}
	ch.server = server
	logger.Info("webchat server listening on %s", addr)
	ch.SetRunning(true)
	return nil
}

func (ch *WebChatChannel) Stop(ctx context.Context) error {
	ch.SetRunning(false)
	if ch.server != nil {
		return ch.server.Stop(ctx)
	}
	return nil
}

// Send notifies about an agent message for the web chat. Clients already got
// it when it was posted to the session; Send adds a push notification when no
// client is looking.
func (ch *WebChatChannel) Send(ctx context.Context, msg bus.OutboundMessage) error {
	if pm := ch.GetPushManager(); pm != nil && !ch.hasActiveClient() {
		body := msg.Content
		if body == "" && len(msg.Media) > 0 {
			body = "Sent an image"
		}
		go pm.SendPush(PushMessage{
			Type:  "chat",
			Title: "localagent",
			Body:  utils.Truncate(body, 200),
			URL:   "/",
		})
	}

	return nil
}

// SetVoice enables voice calls on /api/voice.
func (ch *WebChatChannel) SetVoice(v *voice.Channel) {
	ch.voice = v
}

func (ch *WebChatChannel) Emit(evt activity.Event) {
	// processing_start is an internal signal, not a persisted activity event
	if evt.Type == "processing_start" {
		ch.setProcessing(true)
		return
	}
	data := activityData(evt)
	ch.broadcast(OutgoingEvent{Type: "activity", Event: &data})
	if evt.Type == activity.Complete {
		ch.setProcessing(false)
	}
}

// setProcessing records whether the agent is working on a turn and tells
// every client, so their indicators also stop when a turn ends without a
// visible reply.
func (ch *WebChatChannel) setProcessing(on bool) {
	ch.processing.Store(on)
	ch.broadcast(OutgoingEvent{Type: "status", Processing: &on})
}

func (ch *WebChatChannel) BroadcastTaskEvent(evt todo.TaskEvent) {
	ch.broadcast(OutgoingEvent{
		Type:     "task",
		Action:   evt.Action,
		TaskData: &evt.Task,
	})
}

func (ch *WebChatChannel) BroadcastBlockEvent(evt todo.BlockEvent) {
	ch.broadcast(OutgoingEvent{
		Type:      "block",
		Action:    evt.Action,
		BlockData: &evt.Block,
	})
}

func (ch *WebChatChannel) BroadcastLinkEvent(evt todo.LinkEvent) {
	ch.broadcast(OutgoingEvent{
		Type:     "link",
		Action:   evt.Action,
		LinkData: &evt.Link,
	})
}

func (ch *WebChatChannel) BroadcastAreas(areas []todo.Area) {
	if areas == nil {
		areas = []todo.Area{}
	}
	ch.broadcast(OutgoingEvent{Type: "areas", Areas: areas})
}

// Remind posts a task reminder to the chat and sends it as a push
// notification that opens the task. when is how soon it is due ("now",
// "in 1 hour", "tomorrow").
func (ch *WebChatChannel) Remind(taskID, title, when string) {
	if ch.sessions != nil {
		content := fmt.Sprintf("Reminder: **%s** is due %s.", title, when)
		ch.sessions.Post(WebSessionKey, session.SourceReminder, "assistant", content, nil)
	}
	if pm := ch.GetPushManager(); pm != nil {
		pm.SendPush(PushMessage{
			Type:   "reminder",
			Title:  title,
			Body:   "Due " + when,
			URL:    "/anytime?select=" + url.QueryEscape(taskID),
			TaskID: taskID,
		})
	}
}

// Dismiss hides a proactive message and tells every client.
func (ch *WebChatChannel) Dismiss(id int64) error {
	if ch.sessions == nil {
		return session.ErrNotFound
	}
	if err := ch.sessions.Dismiss(WebSessionKey, id); err != nil {
		return err
	}
	ch.broadcast(OutgoingEvent{Type: "dismissed", ChatMessage: &ChatMessage{ID: id, Dismissed: true}})
	return nil
}

// HandleIncoming stores a message from the user and queues it for the agent.
// It returns the stored message.
func (ch *WebChatChannel) HandleIncoming(content string, media []string, metadata map[string]string) session.Message {
	sessionKey := WebSessionKey

	// Persist user message to session immediately so it survives page refresh
	// even if the agent hasn't picked it up from the bus yet.
	msg := session.Message{Ts: time.Now(), Role: "user", Source: session.SourceUser, Content: content, Media: media}
	if ch.sessions != nil {
		msg, _ = ch.sessions.Post(sessionKey, session.SourceUser, "user", content, media)
	}

	ch.Bus().PublishInbound(bus.InboundMessage{
		Channel:    ch.Name(),
		SenderID:   "web-user",
		ChatID:     "default",
		Content:    content,
		Media:      media,
		SessionKey: sessionKey,
		Metadata:   metadata,
		Persisted:  ch.sessions != nil,
	})
	return msg
}

func (ch *WebChatChannel) registerClient(id string) *sseClient {
	client := &sseClient{
		id:     id,
		events: make(chan OutgoingEvent, 64),
	}
	ch.mu.Lock()
	ch.clients[id] = client
	ch.mu.Unlock()
	logger.Info("webchat SSE client connected: %s", id)
	return client
}

func (ch *WebChatChannel) unregisterClient(id string) {
	ch.mu.Lock()
	delete(ch.clients, id)
	ch.mu.Unlock()
	logger.Info("webchat SSE client disconnected: %s", id)
}

func (ch *WebChatChannel) setClientActive(id string, active bool) bool {
	ch.mu.Lock()
	defer ch.mu.Unlock()
	client, ok := ch.clients[id]
	if !ok {
		return false
	}
	client.active = active
	return true
}

func (ch *WebChatChannel) hasActiveClient() bool {
	ch.mu.RLock()
	defer ch.mu.RUnlock()
	for _, client := range ch.clients {
		if client.active {
			return true
		}
	}
	return false
}

func (ch *WebChatChannel) broadcast(event OutgoingEvent) {
	ch.mu.RLock()
	defer ch.mu.RUnlock()
	for _, client := range ch.clients {
		select {
		case client.events <- event:
		default:
			logger.Warn("webchat SSE client %s buffer full, dropping message", client.id)
		}
	}
}
