package voice

import (
	"encoding/binary"
	"fmt"
	"math"
	"slices"
)

// Endpointing on 20 ms blocks of the microphone signal. The browser applies
// echo cancellation and noise suppression, so an energy detector over an
// adaptive noise floor finds speech well enough to cut user turns.
const (
	blockSamples  = 480 // 20 ms
	blockMillis   = 20
	startWindow   = 10   // blocks looked at to detect speech start (200 ms)
	startVoiced   = 5    // voiced blocks in the window that start speech (100 ms)
	endSilence    = 35   // silent blocks that end a turn (700 ms)
	preRollBlocks = 20   // audio kept from before the start (400 ms)
	tailBlocks    = 10   // silence kept after the last voiced block (200 ms)
	maxTurnBlocks = 1500 // a turn is cut after 30 s
	minFloorDB    = -90.0
	maxFloorDB    = -40.0
	floorRiseDB   = 0.05 // per block, about 2.5 dB/s
	marginDB      = 12.0 // above the floor counts as voice
	minVoiceDB    = -50.0
)

type vadEvent int

const (
	vadNone vadEvent = iota
	vadStart
	vadEnd
)

// endpointer splits a stream of PCM frames into user turns.
type endpointer struct {
	floor      float64
	speaking   bool
	window     []bool   // recent voiced flags, newest last
	preRoll    [][]byte // recent blocks while idle
	turn       []byte   // audio of the current turn
	voiced     int      // voiced blocks in the current turn
	silent     int      // consecutive silent blocks
	blocks     int      // blocks in the current turn
	lastVoiced int      // turn length in bytes at the last voiced block
}

func newEndpointer() *endpointer {
	return &endpointer{floor: -60}
}

// push feeds one frame. boost raises the voice threshold, which keeps the
// assistant's own voice leaking through the speakers from counting as user
// speech. On vadEnd it returns the turn audio and how long speech lasted.
func (e *endpointer) push(frame []byte, boost float64) (vadEvent, []byte, int) {
	ev := vadNone
	for off := 0; off+blockSamples*2 <= len(frame); off += blockSamples * 2 {
		block := frame[off : off+blockSamples*2]
		switch e.block(block, boost) {
		case vadStart:
			ev = vadStart
		case vadEnd:
			turn, ms := e.turn[:e.lastVoiced], e.voiced*blockMillis
			e.reset()
			return vadEnd, turn, ms
		}
	}
	return ev, nil, 0
}

func (e *endpointer) block(block []byte, boost float64) vadEvent {
	level := levelDB(block)
	voiced := level > max(e.floor+marginDB, minVoiceDB)+boost
	if !voiced {
		// The floor follows quiet levels down at once and rises slowly, so
		// speech does not raise it.
		if level < e.floor {
			e.floor = level
		} else {
			e.floor += floorRiseDB
		}
		e.floor = min(max(e.floor, minFloorDB), maxFloorDB)
	}

	if !e.speaking {
		e.window = append(e.window, voiced)
		if len(e.window) > startWindow {
			e.window = e.window[1:]
		}
		e.preRoll = append(e.preRoll, block)
		if len(e.preRoll) > preRollBlocks {
			e.preRoll = e.preRoll[1:]
		}
		n := 0
		for _, v := range e.window {
			if v {
				n++
			}
		}
		if n < startVoiced {
			return vadNone
		}
		e.speaking = true
		for _, b := range e.preRoll {
			e.turn = append(e.turn, b...)
		}
		e.voiced, e.blocks = n, len(e.preRoll)
		e.lastVoiced = len(e.turn)
		e.preRoll, e.window = nil, nil
		return vadStart
	}

	e.turn = append(e.turn, block...)
	e.blocks++
	if voiced {
		e.voiced++
		e.silent = 0
		e.lastVoiced = len(e.turn)
	} else {
		e.silent++
		if e.silent <= tailBlocks {
			e.lastVoiced = len(e.turn)
		}
	}
	if e.silent >= endSilence || e.blocks >= maxTurnBlocks {
		return vadEnd
	}
	return vadNone
}

func (e *endpointer) reset() {
	e.speaking = false
	e.turn, e.window, e.preRoll = nil, nil, nil
	e.voiced, e.silent, e.blocks, e.lastVoiced = 0, 0, 0, 0
}

// levelDB is the RMS level of s16le PCM in dBFS.
func levelDB(pcm []byte) float64 {
	n := len(pcm) / 2
	if n == 0 {
		return minFloorDB
	}
	var sum float64
	for i := range n {
		s := float64(int16(binary.LittleEndian.Uint16(pcm[i*2:]))) / 32768
		sum += s * s
	}
	rms := math.Sqrt(sum / float64(n))
	if rms < 1e-6 {
		return -120
	}
	return 20 * math.Log10(rms)
}

// micStats summarizes what the endpointer heard during a call, so a call
// that never detected the user can be told apart from one that heard nothing.
type micStats struct {
	levels  []float64 // per frame, dBFS
	guarded int       // frames with the echo guard raising the threshold
	speech  int       // frames inside a detected user turn
}

func (m *micStats) add(level float64, guarded, speech bool) {
	m.levels = append(m.levels, level)
	if guarded {
		m.guarded++
	}
	if speech {
		m.speech++
	}
}

func (m *micStats) summary(floor float64) string {
	n := len(m.levels)
	if n == 0 {
		return "mic: no audio"
	}
	sorted := slices.Sorted(slices.Values(m.levels))
	pct := func(p float64) float64 { return sorted[min(n-1, int(p*float64(n)))] }
	share := func(k int) int { return 100 * k / n }
	return fmt.Sprintf("mic: level p50 %.0f dB, p90 %.0f dB, max %.0f dB; floor %.0f dB; echo guard %d%%, speech %d%% of %d frames",
		pct(0.5), pct(0.9), sorted[n-1], floor, share(m.guarded), share(m.speech), n)
}
