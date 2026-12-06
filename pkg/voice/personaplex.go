package voice

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"sync"
	"sync/atomic"
	"time"

	"github.com/gorilla/websocket"
)

// setupTimeout bounds connecting, a cold start of the engine (6 to 12 s
// measured, about 30 s once after a new checkpoint while it converts its
// weights) and the prompt prefill (about 2 s for a new persona).
const setupTimeout = 60 * time.Second

const writeTimeout = 5 * time.Second

// PersonaPlex speaks the duplex server protocol: JSON control messages in WS
// text frames, PCM audio in binary frames.
type PersonaPlex struct {
	URL     string // ws:// or wss:// endpoint (…/ws)
	Token   string // optional bearer token for the edge proxy
	Voice   string // voice preset, e.g. NATF2
	Persona string // role and style prompt, pinned for the conversation
}

type ppMessage struct {
	Type      string  `json:"type"`
	Loaded    *bool   `json:"loaded,omitempty"`
	Code      string  `json:"code,omitempty"`
	Message   string  `json:"message,omitempty"`
	Audio     string  `json:"audio,omitempty"`
	Voice     string  `json:"voice,omitempty"`
	Persona   string  `json:"persona,omitempty"`
	ID        string  `json:"id,omitempty"`
	Text      string  `json:"text,omitempty"`
	Interrupt bool    `json:"interrupt,omitempty"`
	Reason    string  `json:"reason,omitempty"`
	Speaking  bool    `json:"speaking,omitempty"`
	Inject    *string `json:"inject,omitempty"`
	T         float64 `json:"t,omitempty"`
}

func (p *PersonaPlex) Dial(ctx context.Context, starting func()) (Conn, error) {
	ctx, cancel := context.WithTimeout(ctx, setupTimeout)
	defer cancel()

	header := http.Header{}
	if p.Token != "" {
		header.Set("Authorization", "Bearer "+p.Token)
	}
	dialer := websocket.Dialer{
		Proxy:            http.ProxyFromEnvironment,
		HandshakeTimeout: 10 * time.Second,
	}
	ws, resp, err := dialer.DialContext(ctx, p.URL, header)
	if err != nil {
		if resp != nil {
			return nil, fmt.Errorf("connect to duplex engine: %w (status %d)", err, resp.StatusCode)
		}
		return nil, fmt.Errorf("connect to duplex engine: %w", err)
	}
	ws.SetReadLimit(1 << 20)

	// The handshake reads below must not outlive ctx.
	stop := context.AfterFunc(ctx, func() { ws.SetReadDeadline(time.Now()) })
	defer stop()

	hello, err := p.expect(ws, "hello")
	if err != nil {
		ws.Close()
		return nil, err
	}
	cold := hello.Loaded != nil && !*hello.Loaded
	if cold && starting != nil {
		starting()
	}
	config := ppMessage{Type: "config", Audio: "pcm16", Voice: p.Voice, Persona: p.Persona}
	ws.SetWriteDeadline(time.Now().Add(writeTimeout))
	if err := ws.WriteJSON(config); err != nil {
		ws.Close()
		return nil, fmt.Errorf("configure duplex engine: %w", err)
	}
	if _, err := p.expect(ws, "ready"); err != nil {
		ws.Close()
		if cold && !errors.Is(err, ErrStartFailed) {
			err = fmt.Errorf("%w: %w", ErrStartFailed, err)
		}
		return nil, err
	}
	if !stop() {
		ws.Close()
		return nil, ctx.Err()
	}
	ws.SetReadDeadline(time.Time{})

	c := &ppConn{ws: ws, events: make(chan Event, 64), done: make(chan struct{})}
	go c.read()
	return c, nil
}

// expect reads control messages until one of type want arrives.
func (p *PersonaPlex) expect(ws *websocket.Conn, want string) (ppMessage, error) {
	for {
		kind, data, err := ws.ReadMessage()
		if err != nil {
			if websocket.IsCloseError(err, websocket.CloseTryAgainLater) {
				return ppMessage{}, ErrBusy
			}
			return ppMessage{}, fmt.Errorf("duplex engine handshake: %w", err)
		}
		if kind != websocket.TextMessage {
			continue
		}
		var msg ppMessage
		if err := json.Unmarshal(data, &msg); err != nil {
			return ppMessage{}, fmt.Errorf("duplex engine handshake: %w", err)
		}
		switch msg.Type {
		case want:
			return msg, nil
		case "error":
			switch msg.Code {
			case "busy":
				return ppMessage{}, ErrBusy
			case "unavailable":
				return ppMessage{}, fmt.Errorf("%w: %s", ErrStartFailed, msg.Message)
			}
			return ppMessage{}, fmt.Errorf("duplex engine: %s: %s", msg.Code, msg.Message)
		}
	}
}

type ppConn struct {
	ws      *websocket.Conn
	writeMu sync.Mutex
	events  chan Event
	done    chan struct{} // closed by Close, so read never blocks on a gone consumer
	closed  atomic.Bool
	err     error // set before events closes
}

func (c *ppConn) Events() <-chan Event { return c.events }

func (c *ppConn) Err() error { return c.err }

func (c *ppConn) Close() error {
	if c.closed.Swap(true) {
		return nil
	}
	close(c.done)
	c.writeMu.Lock()
	c.ws.SetWriteDeadline(time.Now().Add(time.Second))
	c.ws.WriteMessage(websocket.CloseMessage, websocket.FormatCloseMessage(websocket.CloseNormalClosure, ""))
	c.writeMu.Unlock()
	return c.ws.Close()
}

func (c *ppConn) SendAudio(pcm []byte) error {
	return c.write(websocket.BinaryMessage, pcm)
}

func (c *ppConn) Inject(id, text string, interrupt bool) error {
	return c.writeJSON(ppMessage{Type: "inject", ID: id, Text: text, Interrupt: interrupt})
}

func (c *ppConn) CancelInject(id string) error {
	return c.writeJSON(ppMessage{Type: "cancel_inject", ID: id})
}

func (c *ppConn) writeJSON(msg ppMessage) error {
	data, err := json.Marshal(msg)
	if err != nil {
		return err
	}
	return c.write(websocket.TextMessage, data)
}

func (c *ppConn) write(kind int, data []byte) error {
	c.writeMu.Lock()
	defer c.writeMu.Unlock()
	c.ws.SetWriteDeadline(time.Now().Add(writeTimeout))
	return c.ws.WriteMessage(kind, data)
}

// read turns WS messages into Events until the connection fails or closes.
func (c *ppConn) read() {
	defer close(c.events)
	for {
		kind, data, err := c.ws.ReadMessage()
		if err != nil {
			if !c.closed.Load() {
				c.err = fmt.Errorf("duplex engine connection: %w", err)
			}
			return
		}
		e, ok := c.decode(kind, data)
		if !ok {
			continue
		}
		select {
		case c.events <- e:
		case <-c.done:
			return
		}
	}
}

func (c *ppConn) decode(kind int, data []byte) (Event, bool) {
	if kind == websocket.BinaryMessage {
		return Event{Type: EventAudio, Audio: data}, true
	}
	var msg ppMessage
	if err := json.Unmarshal(data, &msg); err != nil {
		return Event{}, false
	}
	switch msg.Type {
	case "transcript":
		e := Event{Type: EventTranscript, Text: msg.Text, T: msg.T}
		if msg.Inject != nil {
			e.ID = *msg.Inject
		}
		return e, true
	case "speaking":
		return Event{Type: EventSpeaking, Speaking: msg.Speaking, T: msg.T}, true
	case "inject_started":
		return Event{Type: EventInjectStarted, ID: msg.ID, Text: msg.Text, T: msg.T}, true
	case "inject_done":
		return Event{Type: EventInjectDone, ID: msg.ID, Reason: msg.Reason, T: msg.T}, true
	case "error":
		if msg.Code != "bad_request" {
			c.err = errors.New("duplex engine: " + msg.Code + ": " + msg.Message)
		}
	}
	return Event{}, false
}
