package voice

import (
	"bytes"
	"encoding/binary"
	"regexp"
	"strings"
	"unicode"
)

// fmtChunk is the body of a WAV "fmt " chunk.
type fmtChunk struct {
	Size             uint32
	Format, Channels uint16
	Rate, ByteRate   uint32
	Align, Bits      uint16
}

// wav wraps mono 24 kHz s16le PCM in a WAV header.
func wav(pcm []byte) []byte {
	var b bytes.Buffer
	b.Grow(44 + len(pcm))
	b.WriteString("RIFF")
	binary.Write(&b, binary.LittleEndian, uint32(36+len(pcm)))
	b.WriteString("WAVEfmt ")
	binary.Write(&b, binary.LittleEndian, fmtChunk{16, 1, 1, SampleRate, SampleRate * 2, 2, 16})
	b.WriteString("data")
	binary.Write(&b, binary.LittleEndian, uint32(len(pcm)))
	b.Write(pcm)
	return b.Bytes()
}

// whisperNoise are phrases Whisper produces for noise or near silence.
var whisperNoise = map[string]bool{
	"you": true, "thank you": true, "thanks": true, "thanks for watching": true,
	"thank you for watching": true, "bye": true, "okay": true, "so": true,
}

// cleanTranscript trims a transcription and drops ones that carry no words
// or are a known noise hallucination.
func cleanTranscript(text string) string {
	text = strings.TrimSpace(text)
	key := strings.ToLower(strings.TrimFunc(text, func(r rune) bool {
		return !unicode.IsLetter(r) && !unicode.IsNumber(r)
	}))
	if key == "" || whisperNoise[key] {
		return ""
	}
	return text
}

var (
	mdLink    = regexp.MustCompile(`\[([^\]]*)\]\([^)]*\)`)
	bareURL   = regexp.MustCompile(`https?://\S+`)
	listMark  = regexp.MustCompile(`(?m)^\s*(?:[-*+]|\d+[.)])\s+`)
	heading   = regexp.MustCompile(`(?m)^\s*#+\s*`)
	emphasis  = regexp.MustCompile("[*_`~]+")
	dashes    = regexp.MustCompile(`\s*[\x{2013}\x{2014}]\s*`) // en and em dashes read as pauses
	spaces    = regexp.MustCompile(`\s+`)
	sentences = regexp.MustCompile(`[.!?](?:\s|$)`)
)

// maxSpoken bounds what one inject says; longer results are cut at a
// sentence end (the full text is in the chat).
const maxSpoken = 300

// speakable turns an agent reply into plain text for the engine to say.
func speakable(text string) string {
	text = mdLink.ReplaceAllString(text, "$1")
	text = bareURL.ReplaceAllString(text, "")
	text = heading.ReplaceAllString(text, "")
	text = listMark.ReplaceAllString(text, "")
	text = emphasis.ReplaceAllString(text, "")
	text = dashes.ReplaceAllString(text, ", ")
	text = strings.TrimSpace(spaces.ReplaceAllString(text, " "))
	if len(text) <= maxSpoken {
		return text
	}
	cut := 0
	for _, m := range sentences.FindAllStringIndex(text, -1) {
		if m[0]+1 > maxSpoken {
			break
		}
		cut = m[0] + 1
	}
	if cut == 0 {
		cut = strings.LastIndex(text[:maxSpoken], " ")
		if cut <= 0 {
			cut = maxSpoken
		}
	}
	return strings.TrimSpace(text[:cut])
}
