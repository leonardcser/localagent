package voice

import (
	"context"
	"encoding/binary"
	"encoding/json"
	"errors"
	"math"
	"net/http"
	"net/http/httptest"
	"strings"
	"sync"
	"testing"
	"time"

	"localagent/pkg/bus"
	"localagent/pkg/constants"

	"github.com/gorilla/websocket"
	"go.uber.org/goleak"
)

func TestMain(m *testing.M) {
	goleak.VerifyTestMain(m)
}

// fakeDuplex speaks the duplex server protocol: one session at a time, one
// output frame per input frame, injects spoken as transcript tokens.
type fakeDuplex struct {
	t      *testing.T
	srv    *httptest.Server
	busy   bool
	frames chan int       // input frames received, per message
	ctrl   chan ppMessage // inject and cancel_inject messages
	hold   bool           // keep injects active until cancelled
	drop   chan struct{}  // closing it drops the connection
	config chan ppMessage
	// cold makes the engine load its model first: hello says not loaded
	// and ready follows after this long.
	cold time.Duration
	// startErr fails the cold start with an unavailable error.
	startErr bool
}

func newFakeDuplex(t *testing.T) *fakeDuplex {
	f := &fakeDuplex{
		t:      t,
		frames: make(chan int, 1024),
		ctrl:   make(chan ppMessage, 16),
		drop:   make(chan struct{}),
		config: make(chan ppMessage, 1),
	}
	var up websocket.Upgrader
	f.srv = httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		ws, err := up.Upgrade(w, r, nil)
		if err != nil {
			return
		}
		defer ws.Close()
		if f.busy {
			ws.WriteJSON(ppMessage{Type: "error", Code: "busy", Message: "another session is active"})
			ws.WriteMessage(websocket.CloseMessage, websocket.FormatCloseMessage(websocket.CloseTryAgainLater, "busy"))
			return
		}
		f.serve(ws)
	}))
	t.Cleanup(f.srv.Close)
	return f
}

func (f *fakeDuplex) url() string { return "ws" + strings.TrimPrefix(f.srv.URL, "http") }

func (f *fakeDuplex) serve(ws *websocket.Conn) {
	var mu sync.Mutex
	write := func(v any) {
		mu.Lock()
		defer mu.Unlock()
		if data, ok := v.([]byte); ok {
			ws.WriteMessage(websocket.BinaryMessage, data)
			return
		}
		ws.WriteJSON(v)
	}
	loaded := f.cold == 0 && !f.startErr
	write(ppMessage{Type: "hello", Loaded: &loaded})
	var cfg ppMessage
	if err := ws.ReadJSON(&cfg); err != nil {
		return
	}
	select {
	case f.config <- cfg:
	default:
	}
	time.Sleep(f.cold)
	if f.startErr {
		write(ppMessage{Type: "error", Code: "unavailable", Message: "engine failed to start: CUDA out of memory"})
		return
	}
	write(ppMessage{Type: "ready"})

	ended := make(chan struct{})
	defer close(ended)
	go func() {
		select {
		case <-f.drop:
			ws.Close()
		case <-ended:
		}
	}()
	tone := sine(FrameSamples, 0.3)
	var buffered int
	for {
		kind, data, err := ws.ReadMessage()
		if err != nil {
			return
		}
		if kind == websocket.BinaryMessage {
			buffered += len(data)
			n := buffered / frameBytes
			buffered %= frameBytes
			for range n {
				write(tone)
			}
			f.frames <- n
			continue
		}
		var msg ppMessage
		json.Unmarshal(data, &msg)
		f.ctrl <- msg
		switch msg.Type {
		case "inject":
			write(ppMessage{Type: "inject_started", ID: msg.ID, Text: msg.Text})
			id := msg.ID
			for _, w := range strings.Fields(msg.Text) {
				write(ppMessage{Type: "transcript", Text: " " + w, Inject: &id})
			}
			if !f.hold {
				write(ppMessage{Type: "inject_done", ID: msg.ID, Reason: InjectCompleted})
			}
		case "cancel_inject":
			write(ppMessage{Type: "inject_done", ID: msg.ID, Reason: InjectCancelled})
		}
	}
}

// harness runs a voice Channel behind an httptest server, like webchat does.
type harness struct {
	ch     *Channel
	bus    *bus.MessageBus
	srv    *httptest.Server
	served sync.WaitGroup
}

func newHarness(t *testing.T, engine Engine, triage func(context.Context, string) (bool, error)) *harness {
	h := &harness{bus: bus.NewMessageBus()}
	if triage == nil {
		triage = func(context.Context, string) (bool, error) { return true, nil }
	}
	h.ch = NewChannel(h.bus, Options{
		Engine:     engine,
		SessionKey: "web:default",
		Transcribe: func(ctx context.Context, wav []byte) (string, error) {
			if len(wav) <= 44 {
				return "", errors.New("empty audio")
			}
			return "What tasks do I have today?", nil
		},
		Triage: triage,
	})
	var up websocket.Upgrader
	h.srv = httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		conn, err := up.Upgrade(w, r, nil)
		if err != nil {
			return
		}
		h.served.Add(1)
		defer h.served.Done()
		h.ch.Serve(r.Context(), conn)
	}))
	t.Cleanup(func() {
		h.srv.Close()
		h.served.Wait()
	})
	return h
}

// browser is a test client of the voice WebSocket.
type browser struct {
	t      *testing.T
	ws     *websocket.Conn
	events chan clientEvent
	audio  chan int
	closed chan struct{}
}

func (h *harness) dial(t *testing.T) *browser {
	ws, _, err := websocket.DefaultDialer.Dial("ws"+strings.TrimPrefix(h.srv.URL, "http"), nil)
	if err != nil {
		t.Fatal(err)
	}
	b := &browser{t: t, ws: ws, events: make(chan clientEvent, 256), audio: make(chan int, 1024), closed: make(chan struct{})}
	go func() {
		defer close(b.closed)
		for {
			kind, data, err := ws.ReadMessage()
			if err != nil {
				return
			}
			if kind == websocket.BinaryMessage {
				select {
				case b.audio <- len(data):
				default:
				}
				continue
			}
			var e clientEvent
			json.Unmarshal(data, &e)
			b.events <- e
		}
	}()
	t.Cleanup(func() {
		ws.Close()
		<-b.closed
	})
	return b
}

// expect waits for an event matching ok.
func (b *browser) expect(what string, ok func(clientEvent) bool) clientEvent {
	b.t.Helper()
	timeout := time.After(5 * time.Second)
	for {
		select {
		case e := <-b.events:
			if ok(e) {
				return e
			}
		case <-b.closed:
			b.t.Fatalf("connection closed waiting for %s", what)
		case <-timeout:
			b.t.Fatalf("timed out waiting for %s", what)
		}
	}
}

func isType(kind string) func(clientEvent) bool {
	return func(e clientEvent) bool { return e.Type == kind }
}

// speak sends a second of loud tone then silence, in frames.
func (b *browser) speak() {
	for range 12 {
		b.ws.WriteMessage(websocket.BinaryMessage, sine(FrameSamples, 0.3))
	}
	for range 15 {
		b.ws.WriteMessage(websocket.BinaryMessage, make([]byte, frameBytes))
	}
}

func sine(n int, amp float64) []byte {
	pcm := make([]byte, n*2)
	for i := range n {
		v := amp * math.Sin(2*math.Pi*220*float64(i)/SampleRate)
		binary.LittleEndian.PutUint16(pcm[i*2:], uint16(int16(v*32767)))
	}
	return pcm
}

func expectCtrl(t *testing.T, f *fakeDuplex, kind string) ppMessage {
	t.Helper()
	timeout := time.After(5 * time.Second)
	for {
		select {
		case m := <-f.ctrl:
			if m.Type == kind {
				return m
			}
		case <-timeout:
			t.Fatalf("timed out waiting for %s at the engine", kind)
		}
	}
}

// waitFor polls until cond holds, so tests wait on state instead of a fixed sleep.
func waitFor(t *testing.T, cond func() bool) {
	t.Helper()
	deadline := time.Now().Add(5 * time.Second)
	for !cond() {
		if time.Now().After(deadline) {
			t.Fatal("condition not met within 5s")
		}
		time.Sleep(5 * time.Millisecond)
	}
}

func consumeInbound(t *testing.T, mb *bus.MessageBus) bus.InboundMessage {
	t.Helper()
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	msg, ok := mb.ConsumeInbound(ctx)
	if !ok {
		t.Fatal("no inbound message")
	}
	return msg
}

func TestCallRoundTrip(t *testing.T) {
	f := newFakeDuplex(t)
	h := newHarness(t, &PersonaPlex{URL: f.url(), Voice: "NATF2", Persona: "Be brief."}, nil)
	b := h.dial(t)

	b.expect("ready", isType("ready"))
	cfg := <-f.config
	if cfg.Voice != "NATF2" || cfg.Persona != "Be brief." || cfg.Audio != "pcm16" {
		t.Fatalf("config = %+v", cfg)
	}

	b.speak()
	b.expect("user speaking", func(e clientEvent) bool { return e.Type == "speaking" && e.Role == "user" && *e.Speaking })
	b.expect("user caption", func(e clientEvent) bool { return e.Type == "caption" && e.Role == "user" })
	b.expect("agent working", func(e clientEvent) bool { return e.Type == "agent" && *e.Working })
	select {
	case <-b.audio:
	case <-time.After(time.Second):
		t.Fatal("no engine audio reached the browser")
	}

	msg := consumeInbound(t, h.bus)
	if msg.Channel != constants.VoiceChannel || msg.SessionKey != "web:default" || msg.Content != "What tasks do I have today?" {
		t.Fatalf("inbound = %+v", msg)
	}
	if !strings.Contains(msg.Metadata[constants.VoiceTranscriptKey], "User: What tasks do I have today?") {
		t.Fatalf("transcript = %q", msg.Metadata[constants.VoiceTranscriptKey])
	}

	h.ch.Send(context.Background(), bus.OutboundMessage{Channel: "voice", Content: "You have **two** tasks: [groceries](https://x.y) and laundry."})
	inject := expectCtrl(t, f, "inject")
	if inject.Text != "You have two tasks: groceries and laundry." || inject.Interrupt {
		t.Fatalf("inject = %+v", inject)
	}
	b.expect("agent idle", func(e clientEvent) bool { return e.Type == "agent" && !*e.Working })
	b.expect("injected caption", func(e clientEvent) bool { return e.Type == "caption" && e.Inject })
}

func TestTriageNoActionStaysSilent(t *testing.T) {
	f := newFakeDuplex(t)
	triaged := make(chan string, 1)
	h := newHarness(t, &PersonaPlex{URL: f.url()}, func(_ context.Context, transcript string) (bool, error) {
		triaged <- transcript
		return false, nil
	})
	b := h.dial(t)
	b.expect("ready", isType("ready"))
	b.speak()
	select {
	case <-triaged:
	case <-time.After(5 * time.Second):
		t.Fatal("turn never reached triage")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 300*time.Millisecond)
	defer cancel()
	if msg, ok := h.bus.ConsumeInbound(ctx); ok {
		t.Fatalf("unexpected inbound %+v", msg)
	}
}

func TestTriageFailureWarnsOnce(t *testing.T) {
	f := newFakeDuplex(t)
	h := newHarness(t, &PersonaPlex{URL: f.url()}, func(context.Context, string) (bool, error) {
		return false, errors.New("llm down")
	})
	b := h.dial(t)
	b.expect("ready", isType("ready"))
	b.speak()
	if inject := expectCtrl(t, f, "inject"); inject.Text != unreachableSpoken {
		t.Fatalf("inject = %q", inject.Text)
	}
	b.speak()
	time.Sleep(500 * time.Millisecond)
	for len(f.ctrl) > 0 {
		if m := <-f.ctrl; m.Type == "inject" {
			t.Fatalf("warned twice: %q", m.Text)
		}
	}
}

func TestSilenceKeepsEngineFed(t *testing.T) {
	f := newFakeDuplex(t)
	h := newHarness(t, &PersonaPlex{URL: f.url()}, nil)
	b := h.dial(t)
	b.expect("ready", isType("ready"))
	time.Sleep(700 * time.Millisecond)
	n := 0
	for len(f.frames) > 0 {
		n += <-f.frames
	}
	// 200 ms gap, then one frame per 80 ms.
	if n < 4 {
		t.Fatalf("engine got %d frames of silence in 700 ms", n)
	}
}

func TestBargeInCancelsInject(t *testing.T) {
	f := newFakeDuplex(t)
	f.hold = true
	h := newHarness(t, &PersonaPlex{URL: f.url()}, nil)
	b := h.dial(t)
	b.expect("ready", isType("ready"))

	h.ch.Send(context.Background(), bus.OutboundMessage{Content: "Your train leaves at eight."})
	inject := expectCtrl(t, f, "inject")
	b.speak()
	cancel := expectCtrl(t, f, "cancel_inject")
	if cancel.ID != inject.ID {
		t.Fatalf("cancelled %q, want %q", cancel.ID, inject.ID)
	}
}

func TestAgentErrorIsSpokenBriefly(t *testing.T) {
	f := newFakeDuplex(t)
	h := newHarness(t, &PersonaPlex{URL: f.url()}, nil)
	b := h.dial(t)
	b.expect("ready", isType("ready"))
	h.ch.Send(context.Background(), bus.OutboundMessage{Content: "Error processing message: LLM call failed", Error: true})
	if inject := expectCtrl(t, f, "inject"); inject.Text != errorSpoken {
		t.Fatalf("inject = %q", inject.Text)
	}
}

func TestBatchesTurnsWhileAgentWorks(t *testing.T) {
	f := newFakeDuplex(t)
	h := newHarness(t, &PersonaPlex{URL: f.url()}, nil)
	b := h.dial(t)
	b.expect("ready", isType("ready"))
	b.speak()
	consumeInbound(t, h.bus)
	b.speak()
	b.speak()
	waitFor(t, func() bool {
		h.ch.mu.Lock()
		defer h.ch.mu.Unlock()
		return len(h.ch.queued) == 2
	})
	h.ch.Send(context.Background(), bus.OutboundMessage{Content: "Done."})
	msg := consumeInbound(t, h.bus)
	if msg.Content != "What tasks do I have today? What tasks do I have today?" {
		t.Fatalf("batched inbound = %q", msg.Content)
	}
}

func TestEngineBusy(t *testing.T) {
	f := newFakeDuplex(t)
	f.busy = true
	h := newHarness(t, &PersonaPlex{URL: f.url()}, nil)
	b := h.dial(t)
	e := b.expect("error", isType("error"))
	if e.Code != "busy" {
		t.Fatalf("error = %+v", e)
	}
	<-b.closed
}

func TestColdStartReportsStarting(t *testing.T) {
	f := newFakeDuplex(t)
	f.cold = 300 * time.Millisecond
	h := newHarness(t, &PersonaPlex{URL: f.url()}, nil)
	b := h.dial(t)
	b.expect("starting", isType("starting"))
	started := time.Now()
	b.expect("ready", isType("ready"))
	if waited := time.Since(started); waited < 200*time.Millisecond {
		t.Fatalf("ready %s after starting, want after the cold start", waited)
	}
}

func TestLeavingDuringColdStartFreesTheCall(t *testing.T) {
	f := newFakeDuplex(t)
	f.cold = time.Second
	h := newHarness(t, &PersonaPlex{URL: f.url()}, nil)
	first := h.dial(t)
	first.expect("starting", isType("starting"))
	left := time.Now()
	first.ws.Close()
	waitFor(t, func() bool {
		h.ch.mu.Lock()
		defer h.ch.mu.Unlock()
		return h.ch.active == nil
	})
	if freed := time.Since(left); freed > 500*time.Millisecond {
		t.Fatalf("call slot freed %s after the browser left, want before the cold start ends", freed)
	}
	second := h.dial(t)
	if e := second.expect("starting", func(e clientEvent) bool { return e.Type == "starting" || e.Type == "error" }); e.Type != "starting" {
		t.Fatalf("retry got %+v, want starting", e)
	}
	second.expect("ready", isType("ready"))
}

func TestWarmStartSkipsStarting(t *testing.T) {
	f := newFakeDuplex(t)
	h := newHarness(t, &PersonaPlex{URL: f.url()}, nil)
	b := h.dial(t)
	if e := <-b.events; e.Type != "ready" {
		t.Fatalf("first event = %+v, want ready", e)
	}
}

func TestColdStartFailure(t *testing.T) {
	f := newFakeDuplex(t)
	f.startErr = true
	h := newHarness(t, &PersonaPlex{URL: f.url()}, nil)
	b := h.dial(t)
	b.expect("starting", isType("starting"))
	e := b.expect("error", isType("error"))
	if e.Code != "unavailable" || !strings.Contains(e.Message, "could not start") {
		t.Fatalf("error = %+v", e)
	}
	<-b.closed
}

func TestEngineDown(t *testing.T) {
	srv := httptest.NewServer(http.NotFoundHandler())
	url := "ws" + strings.TrimPrefix(srv.URL, "http")
	srv.Close()
	h := newHarness(t, &PersonaPlex{URL: url}, nil)
	b := h.dial(t)
	if e := b.expect("error", isType("error")); e.Code != "unavailable" {
		t.Fatalf("error = %+v", e)
	}
	<-b.closed
}

func TestEngineDropsMidCall(t *testing.T) {
	f := newFakeDuplex(t)
	h := newHarness(t, &PersonaPlex{URL: f.url()}, nil)
	b := h.dial(t)
	b.expect("ready", isType("ready"))
	close(f.drop)
	if e := b.expect("error", isType("error")); e.Code != "unavailable" {
		t.Fatalf("error = %+v", e)
	}
	<-b.closed
}

func TestSecondCallIsRejected(t *testing.T) {
	f := newFakeDuplex(t)
	h := newHarness(t, &PersonaPlex{URL: f.url()}, nil)
	first := h.dial(t)
	first.expect("ready", isType("ready"))
	second := h.dial(t)
	if e := second.expect("error", isType("error")); e.Code != "busy" {
		t.Fatalf("error = %+v", e)
	}
}

func TestBrowserHangupReleasesCall(t *testing.T) {
	f := newFakeDuplex(t)
	h := newHarness(t, &PersonaPlex{URL: f.url()}, nil)
	b := h.dial(t)
	b.expect("ready", isType("ready"))
	b.ws.Close()
	deadline := time.Now().Add(2 * time.Second)
	for {
		h.ch.mu.Lock()
		active := h.ch.active
		h.ch.mu.Unlock()
		if active == nil {
			break
		}
		if time.Now().After(deadline) {
			t.Fatal("call still active after the browser hung up")
		}
		time.Sleep(10 * time.Millisecond)
	}
	// A new call works right away.
	next := h.dial(t)
	next.expect("ready", isType("ready"))
}

func TestResultAfterHangupClearsTurn(t *testing.T) {
	f := newFakeDuplex(t)
	h := newHarness(t, &PersonaPlex{URL: f.url()}, nil)
	b := h.dial(t)
	b.expect("ready", isType("ready"))
	b.speak()
	consumeInbound(t, h.bus)
	b.ws.Close()
	<-b.closed
	time.Sleep(200 * time.Millisecond)
	if err := h.ch.Send(context.Background(), bus.OutboundMessage{Content: "Two tasks."}); err != nil {
		t.Fatal(err)
	}
	// The next call starts with no turn in flight.
	h.ch.mu.Lock()
	inFlight := !h.ch.inFlight.IsZero()
	h.ch.mu.Unlock()
	if inFlight {
		t.Fatal("turn still in flight after its result arrived")
	}
}

func TestStopEndsCall(t *testing.T) {
	f := newFakeDuplex(t)
	h := newHarness(t, &PersonaPlex{URL: f.url()}, nil)
	b := h.dial(t)
	b.expect("ready", isType("ready"))
	ctx, cancel := context.WithTimeout(context.Background(), 2*time.Second)
	defer cancel()
	if err := h.ch.Stop(ctx); err != nil {
		t.Fatal(err)
	}
	<-b.closed
}

func TestEndpointer(t *testing.T) {
	e := newEndpointer()
	var events []vadEvent
	var turn []byte
	feed := func(frame []byte, n int) {
		for range n {
			ev, pcm, _ := e.push(frame, 0)
			if ev != vadNone {
				events = append(events, ev)
			}
			if ev == vadEnd {
				turn = pcm
			}
		}
	}
	feed(sine(FrameSamples, 0.001), 10) // quiet room
	feed(sine(FrameSamples, 0.3), 10)   // 800 ms of speech
	feed(make([]byte, frameBytes), 12)  // pause
	if len(events) != 2 || events[0] != vadStart || events[1] != vadEnd {
		t.Fatalf("events = %v", events)
	}
	// Speech plus pre-roll plus a short tail, not the whole pause.
	if ms := len(turn) / 2 * 1000 / SampleRate; ms < 800 || ms > 1500 {
		t.Fatalf("turn is %d ms", ms)
	}

	// The echo boost keeps moderate output leakage from starting a turn.
	events = nil
	feed(sine(FrameSamples, 0.01), 20)
	e2 := newEndpointer()
	for range 20 {
		if ev, _, _ := e2.push(sine(FrameSamples, 0.005), echoBoostDB); ev != vadNone {
			t.Fatal("boosted threshold still detected speech")
		}
	}
}

func TestSpeakable(t *testing.T) {
	cases := map[string]string{
		"**Two** tasks:\n- groceries\n- laundry":         "Two tasks: groceries laundry",
		"See [the page](https://a.b) or https://c.d now": "See the page or now",
		"# Title\n`code` here":                           "Title code here",
		"Nothing due \u2014 relax":                       "Nothing due, relax",
	}
	for in, want := range cases {
		if got := speakable(in); got != want {
			t.Errorf("speakable(%q) = %q, want %q", in, got, want)
		}
	}
	long := strings.Repeat("This is one sentence. ", 40)
	if got := speakable(long); len(got) > maxSpoken || !strings.HasSuffix(got, ".") {
		t.Errorf("long result cut badly: %d chars %q", len(got), got[len(got)-10:])
	}
}

func TestCleanTranscript(t *testing.T) {
	for in, want := range map[string]string{
		" Thank you. ":         "",
		"...":                  "",
		"What's on today?":     "What's on today?",
		"Thanks for watching!": "",
	} {
		if got := cleanTranscript(in); got != want {
			t.Errorf("cleanTranscript(%q) = %q, want %q", in, got, want)
		}
	}
}
