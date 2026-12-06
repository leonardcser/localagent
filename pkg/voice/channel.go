package voice

import (
	"context"
	"errors"
	"strings"
	"sync"
	"time"

	"localagent/pkg/bus"
	"localagent/pkg/channels"
	"localagent/pkg/constants"
	"localagent/pkg/logger"

	"github.com/gorilla/websocket"
)

const (
	// triageLines and contextLines bound how much of the call the triage and
	// the agent see.
	triageLines  = 6
	contextLines = 16
	// turnTimeout forgets a voice turn the agent never answered.
	turnTimeout = 5 * time.Minute
)

// errorSpoken is said instead of an agent error; the details are in the chat.
const errorSpoken = "Sorry, that didn't work. The details are in the chat."

// unreachableSpoken is said once per call when turns cannot be triaged, so
// the user knows nothing is being looked up.
const unreachableSpoken = "Sorry, I can't reach the agent right now, so I can't look anything up."

// Options wires a Channel to the rest of localagent.
type Options struct {
	Engine Engine
	// SessionKey is the agent session voice turns join (shared with web chat).
	SessionKey string
	// Transcribe turns a WAV of one user turn into text.
	Transcribe func(ctx context.Context, wav []byte) (string, error)
	// Triage decides from the recent call transcript whether the latest user
	// turn needs the agent. It is the cheap, silent "no action" path.
	Triage func(ctx context.Context, transcript string) (bool, error)
}

// Channel is the voice channel on the bus. It serves one call at a time,
// sends user turns that need the agent as inbound messages and speaks the
// agent's outbound results.
type Channel struct {
	*channels.BaseChannel
	opts Options

	mu       sync.Mutex
	active   *session
	live     bool          // active has an engine conversation
	done     chan struct{} // closed when the active call has ended
	inFlight time.Time     // when the voice turn now with the agent was sent
	queued   []string      // requests waiting for that turn to finish
}

func NewChannel(msgBus *bus.MessageBus, opts Options) *Channel {
	return &Channel{
		BaseChannel: channels.NewBaseChannel(constants.VoiceChannel, msgBus),
		opts:        opts,
	}
}

func (c *Channel) Start(context.Context) error {
	c.SetRunning(true)
	return nil
}

// Stop ends the active call and waits for it to release its connections.
func (c *Channel) Stop(ctx context.Context) error {
	c.SetRunning(false)
	c.mu.Lock()
	s, done := c.active, c.done
	c.mu.Unlock()
	if s == nil {
		return nil
	}
	s.cancel()
	select {
	case <-done:
		return nil
	case <-ctx.Done():
		return ctx.Err()
	}
}

// Serve runs one call over an upgraded browser WebSocket and closes it when
// the call ends.
func (c *Channel) Serve(ctx context.Context, browser *websocket.Conn) {
	browser.SetReadLimit(1 << 20)
	s := newSession(ctx, c, browser)
	defer s.wg.Wait()
	defer browser.Close()
	defer s.cancel()
	c.mu.Lock()
	if c.active != nil {
		c.mu.Unlock()
		reject(browser, "busy", "A voice call is already active.")
		return
	}
	done := make(chan struct{})
	defer close(done)
	c.active, c.done, c.live = s, done, false
	c.mu.Unlock()
	defer func() {
		c.mu.Lock()
		c.active, c.done, c.live = nil, nil, false
		c.mu.Unlock()
	}()

	// Read the browser from the start: if it leaves during a cold start, the
	// dial is cancelled and the call slot frees at once.
	s.wg.Go(s.readBrowser)
	conn, err := c.opts.Engine.Dial(s.ctx, func() {
		logger.Info("voice: engine is starting")
		s.send(clientEvent{Type: "starting"})
	})
	if err != nil {
		switch {
		case errors.Is(err, ErrBusy):
			logger.Info("voice: engine busy")
			reject(browser, "busy", "The voice engine is in another call.")
		case s.ctx.Err() != nil:
		case errors.Is(err, ErrStartFailed):
			logger.Warn("voice: %v", err)
			reject(browser, "unavailable", "The voice engine could not start. Try again in a moment.")
		default:
			logger.Warn("voice: %v", err)
			reject(browser, "unavailable", "The voice engine is unreachable.")
		}
		return
	}
	s.engine = conn
	c.mu.Lock()
	c.live = true
	c.mu.Unlock()

	logger.Info("voice: call started")
	started := time.Now()
	s.run()
	logger.Info("voice: call ended after %s", time.Since(started).Round(time.Second))
}

// userTurn is called for every transcribed user turn. Turns the triage
// passes go to the agent; at most one voice turn is with the agent at a time
// and later requests are batched behind it.
func (c *Channel) userTurn(s *session, text string) {
	started := time.Now()
	need, err := c.opts.Triage(s.ctx, s.transcript(triageLines))
	if err != nil {
		if s.ctx.Err() == nil {
			logger.Warn("voice: triage: %v", err)
			s.warnOnce(unreachableSpoken)
		}
		return
	}
	logger.Info("voice: triage %v in %s", need, time.Since(started).Round(time.Millisecond))
	if !need {
		return
	}
	c.mu.Lock()
	if !c.inFlight.IsZero() && time.Since(c.inFlight) < turnTimeout {
		c.queued = append(c.queued, text)
		c.mu.Unlock()
		return
	}
	c.inFlight = time.Now()
	c.mu.Unlock()
	c.publish(s, text)
}

func (c *Channel) publish(s *session, request string) {
	s.setWorking(true)
	c.Bus().PublishInbound(bus.InboundMessage{
		Channel:    c.Name(),
		SenderID:   "voice-user",
		ChatID:     "default",
		Content:    request,
		SessionKey: c.opts.SessionKey,
		Metadata:   map[string]string{constants.VoiceTranscriptKey: s.transcript(contextLines)},
	})
}

// Send receives the agent's reply to a voice turn and speaks it in the call,
// if one is still active.
func (c *Channel) Send(_ context.Context, msg bus.OutboundMessage) error {
	c.mu.Lock()
	s := c.active
	if !c.live {
		s = nil
	}
	next := c.queued
	c.queued = nil
	c.inFlight = time.Time{}
	if s != nil && len(next) > 0 {
		c.inFlight = time.Now()
	}
	c.mu.Unlock()

	if s == nil {
		return nil
	}
	spoken := errorSpoken
	if !msg.Error {
		spoken = speakable(msg.Content)
	}
	s.addResult(spoken)
	if len(next) > 0 {
		c.publish(s, strings.Join(next, " "))
	} else {
		s.setWorking(false)
	}
	return nil
}

// reject tells the browser why the call cannot start.
func reject(browser *websocket.Conn, code, message string) {
	browser.SetWriteDeadline(time.Now().Add(writeTimeout))
	browser.WriteJSON(clientEvent{Type: "error", Code: code, Message: message})
	browser.WriteMessage(websocket.CloseMessage, websocket.FormatCloseMessage(websocket.CloseNormalClosure, code))
}
