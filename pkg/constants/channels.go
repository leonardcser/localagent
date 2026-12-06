// Package constants provides shared constants across the codebase.
package constants

// InternalChannels defines channels that are used for internal communication
// and should not be exposed to external users or recorded as last active channel.
var InternalChannels = map[string]bool{
	"cli": true,
}

// IsInternalChannel returns true if the channel is an internal channel.
func IsInternalChannel(channel string) bool {
	return InternalChannels[channel]
}

// VoiceChannel is the channel of full-duplex voice calls.
const VoiceChannel = "voice"

// VoiceTranscriptKey is the inbound metadata key holding the recent call
// transcript of a voice turn.
const VoiceTranscriptKey = "transcript"
