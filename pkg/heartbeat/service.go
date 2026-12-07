package heartbeat

import (
	"cmp"
	"context"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"sync"
	"time"

	"localagent/pkg/bus"
	"localagent/pkg/constants"
	"localagent/pkg/logger"
	"localagent/pkg/session"
	"localagent/pkg/state"
	"localagent/pkg/tools"
)

const (
	minIntervalMinutes     = 5
	defaultIntervalMinutes = 30
	defaultMaxDaily        = 3
	checkInTimeout         = 10 * time.Minute
)

// ActiveHours defines a time window during which check-ins are allowed.
type ActiveHours struct {
	Start    string // "HH:MM"
	End      string // "HH:MM"
	Timezone string // IANA timezone, e.g. "America/New_York"
}

// CheckInFunc runs the agent on one check-in. The agent ends the turn by
// calling decide, which records whether to send a message.
type CheckInFunc func(ctx context.Context, prompt, channel, chatID string, decide tools.Tool) error

// EventFunc runs the agent on triggered cron events and returns the reply to
// deliver. A Silent result means the agent delivered it already.
type EventFunc func(prompt, channel, chatID string) *tools.ToolResult

// HeartbeatService runs periodic check-ins and delivers triggered cron
// events. A check-in gathers the user's due tasks and the top stories,
// compares them with what earlier check-ins presented, and asks the agent
// only when something is new. The agent then sends one message or skips.
type HeartbeatService struct {
	workspace  string
	bus        *bus.MessageBus
	sessions   *session.SessionManager
	state      *state.Manager
	memory     *memoryStore
	sources    Sources
	checkIn    CheckInFunc
	onEvents   EventFunc
	eventQueue *EventQueue
	interval   time.Duration
	enabled    bool
	mu         sync.RWMutex
	stopChan   chan struct{}

	activeHours      *ActiveHours
	maxDailyMessages int
}

// NewHeartbeatService creates a new heartbeat service
func NewHeartbeatService(workspace string, intervalMinutes, maxDailyMessages int, enabled bool) *HeartbeatService {
	// Apply minimum interval
	if intervalMinutes < minIntervalMinutes && intervalMinutes != 0 {
		intervalMinutes = minIntervalMinutes
	}

	if intervalMinutes == 0 {
		intervalMinutes = defaultIntervalMinutes
	}

	if maxDailyMessages <= 0 {
		maxDailyMessages = defaultMaxDaily
	}

	return &HeartbeatService{
		workspace:        workspace,
		interval:         time.Duration(intervalMinutes) * time.Minute,
		maxDailyMessages: maxDailyMessages,
		enabled:          enabled,
		state:            state.NewManager(workspace),
		memory:           newMemoryStore(workspace),
	}
}

// SetBus sets the message bus for delivering messages.
func (hs *HeartbeatService) SetBus(msgBus *bus.MessageBus) {
	hs.mu.Lock()
	defer hs.mu.Unlock()
	hs.bus = msgBus
}

// SetSessionManager sets the session manager that keeps delivered messages
// in the target chat, so they survive a page refresh and give context to
// follow-up messages.
func (hs *HeartbeatService) SetSessionManager(sm *session.SessionManager) {
	hs.mu.Lock()
	defer hs.mu.Unlock()
	hs.sessions = sm
}

// SetCheckIn sets the function that runs the agent on a check-in.
func (hs *HeartbeatService) SetCheckIn(fn CheckInFunc) {
	hs.mu.Lock()
	defer hs.mu.Unlock()
	hs.checkIn = fn
}

// SetEventHandler sets the function that runs the agent on cron events.
func (hs *HeartbeatService) SetEventHandler(fn EventFunc) {
	hs.mu.Lock()
	defer hs.mu.Unlock()
	hs.onEvents = fn
}

// SetSources sets what check-ins look at.
func (hs *HeartbeatService) SetSources(src Sources) {
	hs.mu.Lock()
	defer hs.mu.Unlock()
	hs.sources = src
}

// SetEventQueue sets the event queue for receiving cron events.
func (hs *HeartbeatService) SetEventQueue(eq *EventQueue) {
	hs.mu.Lock()
	defer hs.mu.Unlock()
	hs.eventQueue = eq
}

// SetActiveHours configures the active hours window.
// Check-ins outside this window are skipped (cron events still go through).
func (hs *HeartbeatService) SetActiveHours(ah *ActiveHours) {
	hs.mu.Lock()
	defer hs.mu.Unlock()
	hs.activeHours = ah
}

// Start begins the heartbeat service
func (hs *HeartbeatService) Start() error {
	hs.mu.Lock()
	defer hs.mu.Unlock()

	if hs.stopChan != nil {
		logger.Info("heartbeat: service already running")
		return nil
	}

	if !hs.enabled {
		logger.Info("heartbeat: service disabled")
		return nil
	}

	hs.stopChan = make(chan struct{})
	go hs.runLoop(hs.stopChan)

	logger.Info("heartbeat: service started (interval: %.0f min)", hs.interval.Minutes())

	return nil
}

// Stop gracefully stops the heartbeat service
func (hs *HeartbeatService) Stop() {
	hs.mu.Lock()
	defer hs.mu.Unlock()

	if hs.stopChan == nil {
		return
	}

	logger.Info("heartbeat: stopping service")
	close(hs.stopChan)
	hs.stopChan = nil
}

// runLoop runs the heartbeat ticker
func (hs *HeartbeatService) runLoop(stopChan chan struct{}) {
	ticker := time.NewTicker(hs.interval)
	defer ticker.Stop()

	var wakeChan <-chan struct{}
	hs.mu.RLock()
	if hs.eventQueue != nil {
		wakeChan = hs.eventQueue.WakeChan()
	}
	hs.mu.RUnlock()

	// Run first heartbeat after initial delay
	time.AfterFunc(time.Second, func() {
		hs.executeHeartbeat()
	})

	for {
		select {
		case <-stopChan:
			return
		case <-ticker.C:
			hs.executeHeartbeat()
		case <-wakeChan:
			hs.executeHeartbeat()
		}
	}
}

// executeHeartbeat delivers pending cron events, or runs a check-in when
// there are none.
func (hs *HeartbeatService) executeHeartbeat() {
	hs.mu.RLock()
	running := hs.enabled && hs.stopChan != nil
	eq := hs.eventQueue
	hs.mu.RUnlock()
	if !running {
		return
	}

	var events []Event
	if eq != nil {
		events = eq.Drain()
	}
	if len(events) > 0 {
		hs.deliverEvents(events)
		return
	}
	hs.runCheckIn(time.Now())
}

// deliverEvents runs the agent on triggered cron events and delivers its
// reply, unless the agent sent it with the message tool.
func (hs *HeartbeatService) deliverEvents(events []Event) {
	hs.mu.RLock()
	handler := hs.onEvents
	hs.mu.RUnlock()
	if handler == nil {
		hs.logError("Event handler not configured")
		return
	}

	// All events in a batch share the origin of the first.
	channel, chatID := events[0].Channel, events[0].ChatID
	if channel == "" || chatID == "" {
		channel, chatID = hs.lastChannel()
	}

	result := handler(buildEventPrompt(events), channel, chatID)
	switch {
	case result == nil:
		return
	case result.IsError:
		hs.logError("Cron event error: %s", result.ForLLM)
	case result.Silent:
		hs.logInfo("Cron event: already delivered via message tool")
	default:
		if response := cmp.Or(result.ForUser, result.ForLLM); response != "" {
			hs.deliver(channel, chatID, session.SourceCron, response)
		}
		hs.logInfo("Cron event delivered: %s", result.ForLLM)
	}
}

// runCheckIn runs one periodic check-in.
func (hs *HeartbeatService) runCheckIn(now time.Time) {
	hs.mu.RLock()
	run, src := hs.checkIn, hs.sources
	hs.mu.RUnlock()

	if !hs.isWithinActiveHours() {
		hs.logInfo("Skipped: outside active hours")
		return
	}
	sent := hs.memory.sentToday(now)
	if len(sent) >= hs.maxDailyMessages {
		hs.logInfo("Skipped: daily budget used (%d/%d)", len(sent), hs.maxDailyMessages)
		return
	}
	if run == nil {
		hs.logError("Check-in handler not configured")
		return
	}
	channel, chatID := hs.lastChannel()
	if channel == "" {
		hs.logInfo("Skipped: no chat to deliver to")
		return
	}

	ctx, cancel := context.WithTimeout(context.Background(), checkInTimeout)
	defer cancel()

	snap := src.gather(ctx, hs.logInfo)
	d := hs.memory.diff(snap, now)
	if d.empty() {
		hs.logInfo("Skipped: nothing new since the last check-in")
		return
	}

	decide := newDecisionTool(d.stories)
	prompt := checkInPrompt(snap, d, sent, hs.maxDailyMessages, now)
	if err := run(ctx, prompt, channel, chatID, decide); err != nil {
		hs.logError("Check-in failed: %v", err)
		return
	}
	if err := hs.memory.presented(d, now); err != nil {
		hs.logError("Saving check-in memory: %v", err)
	}

	decision := decide.result()
	if !decision.Send {
		hs.logInfo("Skipped (%d tasks, %d stories new): %s", len(d.tasks), len(d.stories), decision.Reason)
		return
	}
	if slices.ContainsFunc(sent, func(m sentMessage) bool { return m.Text == decision.Message }) {
		hs.logInfo("Suppressed repeat of a message sent today: %s", decision.Message)
		return
	}
	if !hs.deliver(channel, chatID, session.SourceHeartbeat, decision.Message) {
		return
	}
	if err := hs.memory.recordSent(decision.Message, now); err != nil {
		hs.logError("Saving check-in memory: %v", err)
	}
	hs.logInfo("Sent (%d/%d today) because %s: %s", len(sent)+1, hs.maxDailyMessages, decision.Reason, decision.Message)
}

// buildEventPrompt builds a prompt for cron-triggered events.
func buildEventPrompt(events []Event) string {
	var content strings.Builder
	for i, e := range events {
		if i > 0 {
			content.WriteString("\n\n")
		}
		content.WriteString(e.Message)
	}

	now := time.Now()
	tz, _ := now.Zone()
	return fmt.Sprintf("A scheduled reminder has been triggered. The reminder content is:\n\n%s\n\nPlease relay this reminder to the user in a helpful and friendly way.\n\nCurrent time: %s (%s)",
		content.String(), now.Format("2006-01-02 15:04:05"), tz)
}

// --- Active hours ---

// isWithinActiveHours checks whether the current time falls inside the
// configured active hours window. Returns true if no window is configured.
func (hs *HeartbeatService) isWithinActiveHours() bool {
	hs.mu.RLock()
	ah := hs.activeHours
	hs.mu.RUnlock()

	if ah == nil || ah.Start == "" || ah.End == "" {
		return true
	}

	loc := time.UTC
	if ah.Timezone != "" {
		var err error
		loc, err = time.LoadLocation(ah.Timezone)
		if err != nil {
			hs.logError("Invalid active_hours timezone %q: %v", ah.Timezone, err)
			return true
		}
	}

	now := time.Now().In(loc)
	cur := now.Hour()*60 + now.Minute()

	start := parseTimeMinutes(ah.Start)
	end := parseTimeMinutes(ah.End)
	if start < 0 || end < 0 {
		hs.logError("Invalid active_hours start/end: %s-%s", ah.Start, ah.End)
		return true
	}

	if start <= end {
		return cur >= start && cur < end
	}
	// Overnight window (e.g. 22:00-06:00)
	return cur >= start || cur < end
}

// parseTimeMinutes parses "HH:MM" into minutes since midnight. Returns -1 on error.
func parseTimeMinutes(t string) int {
	parts := strings.SplitN(t, ":", 2)
	if len(parts) != 2 {
		return -1
	}
	var h, m int
	if _, err := fmt.Sscanf(parts[0], "%d", &h); err != nil {
		return -1
	}
	if _, err := fmt.Sscanf(parts[1], "%d", &m); err != nil {
		return -1
	}
	if h < 0 || h > 23 || m < 0 || m > 59 {
		return -1
	}
	return h*60 + m
}

// --- Delivery ---

// lastChannel is the chat the user used last, or empty when there is none.
func (hs *HeartbeatService) lastChannel() (channel, chatID string) {
	return hs.parseLastChannel(hs.state.GetLastChannel())
}

// deliver posts a message to channel:chatID and keeps it in that chat's
// session. It reports whether the message was delivered.
func (hs *HeartbeatService) deliver(channel, chatID string, src session.Source, text string) bool {
	hs.mu.RLock()
	msgBus := hs.bus
	sm := hs.sessions
	hs.mu.RUnlock()

	if msgBus == nil || sm == nil {
		hs.logInfo("No message bus or sessions configured, message not sent")
		return false
	}
	if channel == "" || chatID == "" {
		return false
	}
	if _, ok := sm.Deliver(msgBus, channel+":"+chatID, channel, chatID, src, text, nil); !ok {
		hs.logInfo("Message dropped (empty or repeated): %s", text)
		return false
	}
	hs.logInfo("Message sent to %s:%s", channel, chatID)
	return true
}

// parseLastChannel parses the last channel string into platform and userID.
// Returns empty strings for invalid or internal channels.
func (hs *HeartbeatService) parseLastChannel(lastChannel string) (platform, userID string) {
	if lastChannel == "" {
		return "", ""
	}

	// Parse channel format: "platform:user_id" (e.g., "telegram:123456")
	parts := strings.SplitN(lastChannel, ":", 2)
	if len(parts) != 2 || parts[0] == "" || parts[1] == "" {
		hs.logError("Invalid last channel format: %s", lastChannel)
		return "", ""
	}

	platform, userID = parts[0], parts[1]

	// Skip internal channels
	if constants.IsInternalChannel(platform) {
		hs.logInfo("Skipping internal channel: %s", platform)
		return "", ""
	}

	return platform, userID
}

// --- Logging ---

// logInfo logs an informational message to the heartbeat log
func (hs *HeartbeatService) logInfo(format string, args ...any) {
	hs.log("INFO", format, args...)
}

// logError logs an error message to the heartbeat log
func (hs *HeartbeatService) logError(format string, args ...any) {
	hs.log("ERROR", format, args...)
}

// log writes a message to the heartbeat log file
func (hs *HeartbeatService) log(level, format string, args ...any) {
	logFile := filepath.Join(hs.workspace, "heartbeat.log")
	f, err := os.OpenFile(logFile, os.O_APPEND|os.O_CREATE|os.O_WRONLY, 0644)
	if err != nil {
		return
	}
	defer f.Close()

	timestamp := time.Now().Format("2006-01-02 15:04:05")
	fmt.Fprintf(f, "[%s] [%s] %s\n", timestamp, level, fmt.Sprintf(format, args...))
}
