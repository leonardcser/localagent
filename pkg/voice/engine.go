// Package voice runs full-duplex voice calls. The browser streams microphone
// audio to localagent over one WebSocket and plays back what the duplex engine
// says. Finished user turns go through the agent as messages on the "voice"
// channel, and the agent's results are spoken by the engine (injected).
package voice

import (
	"context"
	"errors"
)

const (
	// SampleRate is the audio rate in both directions (mono, s16le).
	SampleRate = 24000
	// FrameSamples is one engine step: 80 ms of audio.
	FrameSamples = 1920
	// frameBytes is one frame of s16le PCM.
	frameBytes = FrameSamples * 2
)

var (
	// ErrBusy means the engine already serves another call.
	ErrBusy = errors.New("voice engine is busy")
	// ErrStartFailed means the engine could not load its model.
	ErrStartFailed = errors.New("voice engine failed to start")
)

// Engine opens duplex conversations. Every Conn is a fresh conversation.
type Engine interface {
	// Dial calls starting, if not nil, when the engine has to load its model
	// before the conversation can begin (a cold start of several seconds).
	Dial(ctx context.Context, starting func()) (Conn, error)
}

// Conn is one live conversation with a duplex engine. Output is clocked by
// input: the engine only advances while frames arrive, so callers must keep
// sending audio (silence included).
type Conn interface {
	// SendAudio sends mono 24 kHz s16le PCM of any length.
	SendAudio(pcm []byte) error
	// Inject makes the engine say text verbatim in its own voice. With
	// interrupt it cuts the active inject and starts at once.
	Inject(id, text string, interrupt bool) error
	// CancelInject stops a queued or active inject; an empty id cancels all.
	CancelInject(id string) error
	// Events delivers engine output until the connection ends, then closes.
	Events() <-chan Event
	// Err reports why Events closed (nil after Close).
	Err() error
	Close() error
}

// EventType names what an engine Event carries.
type EventType string

const (
	EventAudio         EventType = "audio"          // Audio holds one output frame
	EventTranscript    EventType = "transcript"     // Text is a token of the engine's speech; a leading space starts a word
	EventSpeaking      EventType = "speaking"       // Speaking toggles
	EventInjectStarted EventType = "inject_started" // ID started being spoken
	EventInjectDone    EventType = "inject_done"    // ID ended with Reason
)

// Inject end reasons.
const (
	InjectCompleted   = "completed"
	InjectCancelled   = "cancelled"
	InjectInterrupted = "interrupted"
)

// Event is one piece of engine output.
type Event struct {
	Type     EventType
	Audio    []byte
	Text     string
	Speaking bool
	ID       string // inject id; for transcripts, set when the token was injected
	Reason   string
	T        float64 // engine stream time in seconds
}
