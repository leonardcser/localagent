package prompts

import _ "embed"

//go:embed system-identity.txt
var SystemIdentity string

//go:embed tools-section.txt
var ToolsSection string

//go:embed skills-section.txt
var SkillsSection string

//go:embed memory-flush-system.txt
var MemoryFlushSystem string

//go:embed memory-flush-user.txt
var MemoryFlushUser string

//go:embed summarize-system.txt
var SummarizeSystem string

// SummarizeUser takes the current summary and the new transcript lines.
//
//go:embed summarize-user.txt
var SummarizeUser string

// CheckIn ends the user turn of a periodic check-in.
//
//go:embed checkin.txt
var CheckIn string

// CheckInSystem holds the rules of periodic check-ins.
//
//go:embed checkin-system.txt
var CheckInSystem string

//go:embed voice-persona.txt
var VoicePersona string

//go:embed voice-triage.txt
var VoiceTriage string

//go:embed voice-system.txt
var VoiceSystem string
