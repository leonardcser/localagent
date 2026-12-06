package voice

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"strings"
	"sync"
	"sync/atomic"
	"time"

	"localagent/pkg/logger"

	"github.com/gorilla/websocket"
)

const (
	frameDuration = 80 * time.Millisecond
	// micGap is how long the browser may stay quiet before silence keeps the
	// engine clock running (it only advances while frames arrive).
	micGap = 200 * time.Millisecond
	// maxMicBacklog caps buffered microphone audio so latency stays bounded.
	maxMicBacklog = 4 * frameBytes

	// The assistant's voice can leak from the speakers into the microphone.
	// While it was loud recently, user speech must be this much louder.
	loudOutputDB = -45.0
	echoHold     = 400 * time.Millisecond
	echoBoostDB  = 10.0

	// minSpeech drops clicks and coughs before transcription.
	minSpeech = 300 // ms

	// A result waits for a pause in the assistant's speech, at most this long.
	maxInjectWait = 2 * time.Second
	// An inject the engine never reports done is forgotten after this.
	injectTimeout = 60 * time.Second

	maxLines = 40
)

// Messages from localagent to the browser (WS text frames). Audio goes in
// binary frames.
type clientEvent struct {
	Type     string `json:"type"`               // starting, ready, caption, speaking, agent, error
	Role     string `json:"role,omitempty"`     // user or assistant
	Text     string `json:"text,omitempty"`     // caption text (assistant: a delta)
	Inject   bool   `json:"inject,omitempty"`   // caption spoken from an agent result
	Speaking *bool  `json:"speaking,omitempty"` // speaking state of Role
	Working  *bool  `json:"working,omitempty"`  // background agent busy
	Code     string `json:"code,omitempty"`     // error code: busy, unavailable, internal
	Message  string `json:"message,omitempty"`
}

type line struct {
	role string // "user" or "assistant"
	text string
}

type pendingResult struct {
	text string
	at   time.Time
}

// session bridges one browser call to one engine conversation.
type session struct {
	ch      *Channel
	browser *websocket.Conn
	engine  Conn
	ctx     context.Context
	cancel  context.CancelFunc
	wg      sync.WaitGroup
	writeMu sync.Mutex
	mic     chan []byte

	lastLoud atomic.Int64 // UnixNano of the last loud output frame

	mu            sync.Mutex
	modelSpeaking bool
	userSpeaking  bool
	results       []pendingResult
	active        string // inject id at the engine
	activeSince   time.Time
	injects       int
	warned        bool // a warning was spoken this call
	lines         []line
	assistant     strings.Builder // assistant speech since its last pause
}

// newSession prepares a call; engine is set once the conversation is up.
func newSession(ctx context.Context, ch *Channel, browser *websocket.Conn) *session {
	ctx, cancel := context.WithCancel(ctx)
	return &session{
		ch:      ch,
		browser: browser,
		ctx:     ctx,
		cancel:  cancel,
		mic:     make(chan []byte, 32),
	}
}

// run serves the call until either side ends it, then releases everything.
// readBrowser is already running; audio sent while the engine started is
// stale and dropped.
func (s *session) run() {
	s.send(clientEvent{Type: "ready"})
	for len(s.mic) > 0 {
		<-s.mic
	}
	s.wg.Go(s.pump)
	s.wg.Go(s.readEngine)
	s.wg.Go(s.injector)
	<-s.ctx.Done()
	s.engine.Close()
	s.browser.Close()
	s.wg.Wait()
}

// readBrowser takes microphone audio. Text frames carry nothing yet; ending
// the call is closing the socket.
func (s *session) readBrowser() {
	defer s.cancel()
	for {
		kind, data, err := s.browser.ReadMessage()
		if err != nil {
			return
		}
		if kind != websocket.BinaryMessage || len(data) < 2 {
			continue
		}
		select {
		case s.mic <- data[:len(data)&^1]:
		default:
		}
	}
}

// pump frames microphone audio for the engine and fills gaps with silence.
// It also runs endpointing on exactly what the engine hears.
func (s *session) pump() {
	vad := newEndpointer()
	silence := make([]byte, frameBytes)
	var pending []byte
	idle := time.NewTimer(micGap)
	defer idle.Stop()

	var stats micStats
	defer func() { logger.Info("voice: %s", stats.summary(vad.floor)) }()

	send := func(frame []byte) bool {
		if err := s.engine.SendAudio(frame); err != nil {
			logger.Warn("voice: send audio: %v", err)
			s.cancel()
			return false
		}
		boost := 0.0
		if time.Since(time.Unix(0, s.lastLoud.Load())) < echoHold {
			boost = echoBoostDB
		}
		ev, turn, ms := vad.push(frame, boost)
		stats.add(levelDB(frame), boost > 0, vad.speaking || ev == vadEnd)
		switch ev {
		case vadStart:
			s.userSpeech(true)
		case vadEnd:
			s.userSpeech(false)
			if ms >= minSpeech {
				s.wg.Go(func() { s.userTurn(turn) })
			}
		}
		return true
	}

	for {
		select {
		case <-s.ctx.Done():
			return
		case chunk := <-s.mic:
			pending = append(pending, chunk...)
			if len(pending) > maxMicBacklog {
				pending = pending[len(pending)-maxMicBacklog:]
			}
			for len(pending) >= frameBytes {
				if !send(bytes.Clone(pending[:frameBytes])) {
					return
				}
				pending = pending[frameBytes:]
			}
			idle.Reset(micGap)
		case <-idle.C:
			if !send(silence) {
				return
			}
			idle.Reset(frameDuration)
		}
	}
}

// readEngine forwards the engine's audio and captions to the browser and
// tracks its speaking and inject state.
func (s *session) readEngine() {
	defer s.cancel()
	for e := range s.engine.Events() {
		switch e.Type {
		case EventAudio:
			if levelDB(e.Audio) > loudOutputDB {
				s.lastLoud.Store(time.Now().UnixNano())
			}
			if err := s.write(websocket.BinaryMessage, e.Audio); err != nil {
				return
			}
		case EventTranscript:
			s.mu.Lock()
			s.assistant.WriteString(e.Text)
			s.mu.Unlock()
			s.send(clientEvent{Type: "caption", Role: "assistant", Text: e.Text, Inject: e.ID != ""})
		case EventSpeaking:
			s.mu.Lock()
			s.modelSpeaking = e.Speaking
			if !e.Speaking {
				s.endAssistantLine()
			}
			s.mu.Unlock()
			s.send(clientEvent{Type: "speaking", Role: "assistant", Speaking: &e.Speaking})
		case EventInjectStarted:
			logger.Info("voice: inject %s started at t=%.2f", e.ID, e.T)
		case EventInjectDone:
			logger.Info("voice: inject %s %s at t=%.2f", e.ID, e.Reason, e.T)
			s.mu.Lock()
			if s.active == e.ID {
				s.active = ""
			}
			s.mu.Unlock()
		}
	}
	if err := s.engine.Err(); err != nil && s.ctx.Err() == nil {
		logger.Warn("voice: %v", err)
		s.send(clientEvent{Type: "error", Code: "unavailable", Message: "The voice engine disconnected."})
	}
}

// injector speaks queued agent results when the conversation allows it.
func (s *session) injector() {
	tick := time.NewTicker(100 * time.Millisecond)
	defer tick.Stop()
	for {
		select {
		case <-s.ctx.Done():
			return
		case <-tick.C:
			s.maybeInject()
		}
	}
}

// maybeInject starts the next result once the user is quiet and the
// assistant has paused (or has talked over it for too long).
func (s *session) maybeInject() {
	s.mu.Lock()
	if s.active != "" && time.Since(s.activeSince) > injectTimeout {
		s.active = ""
	}
	if s.active != "" || len(s.results) == 0 || s.userSpeaking {
		s.mu.Unlock()
		return
	}
	r := s.results[0]
	if s.modelSpeaking && time.Since(r.at) < maxInjectWait {
		s.mu.Unlock()
		return
	}
	s.results = s.results[1:]
	s.injects++
	id := fmt.Sprintf("result-%d", s.injects)
	s.active, s.activeSince = id, time.Now()
	s.mu.Unlock()

	logger.Info("voice: injecting %s after %s: %q", id, time.Since(r.at).Round(time.Millisecond), r.text)
	if err := s.engine.Inject(id, r.text, false); err != nil {
		logger.Warn("voice: inject: %v", err)
		s.cancel()
	}
}

// addResult queues an agent result to be spoken.
func (s *session) addResult(text string) {
	if text == "" {
		return
	}
	s.mu.Lock()
	s.results = append(s.results, pendingResult{text: text, at: time.Now()})
	s.mu.Unlock()
}

// warnOnce speaks text unless a warning was already spoken in this call.
func (s *session) warnOnce(text string) {
	s.mu.Lock()
	warned := s.warned
	s.warned = true
	s.mu.Unlock()
	if !warned {
		s.addResult(text)
	}
}

// userSpeech tracks the user's speaking state. Speech during an inject
// cancels it: forced text would otherwise keep talking over the user.
func (s *session) userSpeech(on bool) {
	s.mu.Lock()
	s.userSpeaking = on
	id := s.active
	s.mu.Unlock()
	s.send(clientEvent{Type: "speaking", Role: "user", Speaking: &on})
	if on && id != "" {
		logger.Info("voice: user barged in, cancelling %s", id)
		if err := s.engine.CancelInject(id); err != nil {
			logger.Warn("voice: cancel inject: %v", err)
		}
	}
}

// userTurn transcribes a finished turn and hands it to the channel.
func (s *session) userTurn(pcm []byte) {
	started := time.Now()
	text, err := s.ch.opts.Transcribe(s.ctx, wav(pcm))
	if err != nil {
		if s.ctx.Err() == nil {
			logger.Warn("voice: transcribe: %v", err)
		}
		return
	}
	text = cleanTranscript(text)
	if text == "" {
		return
	}
	logger.Info("voice: user said %q (transcribed in %s)", text, time.Since(started).Round(time.Millisecond))
	s.mu.Lock()
	s.endAssistantLine()
	s.addLine("user", text)
	s.mu.Unlock()
	s.send(clientEvent{Type: "caption", Role: "user", Text: text})
	s.ch.userTurn(s, text)
}

// endAssistantLine closes the assistant's current utterance. Callers hold mu.
func (s *session) endAssistantLine() {
	text := strings.TrimSpace(s.assistant.String())
	s.assistant.Reset()
	if text != "" {
		s.addLine("assistant", text)
	}
}

func (s *session) addLine(role, text string) {
	s.lines = append(s.lines, line{role, text})
	if len(s.lines) > maxLines {
		s.lines = s.lines[len(s.lines)-maxLines:]
	}
}

// transcript renders the last n lines of the call, the assistant's
// unfinished utterance included.
func (s *session) transcript(n int) string {
	s.mu.Lock()
	defer s.mu.Unlock()
	lines := s.lines
	if partial := strings.TrimSpace(s.assistant.String()); partial != "" {
		lines = append(lines[:len(lines):len(lines)], line{"assistant", partial})
	}
	if len(lines) > n {
		lines = lines[len(lines)-n:]
	}
	var b strings.Builder
	for _, l := range lines {
		who := "User"
		if l.role == "assistant" {
			who = "Assistant"
		}
		fmt.Fprintf(&b, "%s: %s\n", who, l.text)
	}
	return strings.TrimSpace(b.String())
}

func (s *session) setWorking(on bool) {
	s.send(clientEvent{Type: "agent", Working: &on})
}

func (s *session) send(e clientEvent) {
	data, err := json.Marshal(e)
	if err != nil {
		return
	}
	s.write(websocket.TextMessage, data)
}

func (s *session) write(kind int, data []byte) error {
	s.writeMu.Lock()
	defer s.writeMu.Unlock()
	s.browser.SetWriteDeadline(time.Now().Add(writeTimeout))
	err := s.browser.WriteMessage(kind, data)
	if err != nil {
		s.cancel()
	}
	return err
}
