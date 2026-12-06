package config

import (
	"encoding/json"
	"fmt"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"sync"
)

type WebChatConfig struct {
	Host string `json:"host"`
	Port int    `json:"port"`
}

type Config struct {
	Agents         AgentsConfig    `json:"agents"`
	Provider       ProviderConfig  `json:"provider"`
	Gateway        GatewayConfig   `json:"gateway"`
	Tools          ToolsConfig     `json:"tools"`
	Heartbeat      HeartbeatConfig `json:"heartbeat"`
	WebChat        WebChatConfig   `json:"webchat"`
	Voice          VoiceConfig     `json:"voice"`
	AllowedDomains []string        `json:"allowed_domains"`
	mu             sync.RWMutex
}

type AgentsConfig struct {
	Defaults AgentDefaults `json:"defaults"`
}

type AgentDefaults struct {
	Workspace         string  `json:"workspace"`
	Model             string  `json:"model"`
	MaxTokens         int     `json:"max_tokens"`
	Temperature       float64 `json:"temperature"`
	MaxToolIterations int     `json:"max_tool_iterations"`
}

type ProviderConfig struct {
	APIKeyEnv string `json:"api_key_env"`
	APIBase   string `json:"api_base"`
	Proxy     string `json:"proxy,omitempty"`
}

func (p ProviderConfig) ResolveAPIKey() string {
	if p.APIKeyEnv == "" {
		return ""
	}
	return os.Getenv(p.APIKeyEnv)
}

type HeartbeatConfig struct {
	Enabled          bool               `json:"enabled"`
	Interval         int                `json:"interval"`           // minutes, min 5
	MaxDailyMessages int                `json:"max_daily_messages"` // 0 = use default (3)
	ActiveHours      *ActiveHoursConfig `json:"active_hours,omitempty"`
}

type ActiveHoursConfig struct {
	Start    string `json:"start"`    // "HH:MM" e.g. "08:00"
	End      string `json:"end"`      // "HH:MM" e.g. "22:00"
	Timezone string `json:"timezone"` // e.g. "America/New_York"
}

type GatewayConfig struct {
	Host string `json:"host"`
	Port int    `json:"port"`
}

type PDFConfig struct {
	URL       string `json:"url"`
	APIKeyEnv string `json:"api_key_env"`
}

func (p PDFConfig) ResolveAPIKey() string {
	if p.APIKeyEnv == "" {
		return ""
	}
	return os.Getenv(p.APIKeyEnv)
}

type STTConfig struct {
	URL       string `json:"url"`
	APIKeyEnv string `json:"api_key_env"`
}

func (s STTConfig) ResolveAPIKey() string {
	if s.APIKeyEnv == "" {
		return ""
	}
	return os.Getenv(s.APIKeyEnv)
}

type ImageConfig struct {
	URL       string `json:"url"`
	APIKeyEnv string `json:"api_key_env"`
}

func (i ImageConfig) ResolveAPIKey() string {
	if i.APIKeyEnv == "" {
		return ""
	}
	return os.Getenv(i.APIKeyEnv)
}

type HomeAssistantConfig struct {
	URL          string `json:"url"`
	APIKeyEnv    string `json:"api_key_env"`
	LocationUser string `json:"location_user"`
}

func (h HomeAssistantConfig) ResolveAPIKey() string {
	if h.APIKeyEnv == "" {
		return ""
	}
	return os.Getenv(h.APIKeyEnv)
}

type CronToolsConfig struct {
	ExecTimeoutMinutes int `json:"exec_timeout_minutes"`
}

type CalendarConfig struct {
	URL         string `json:"url"`
	Username    string `json:"username"`
	PasswordEnv string `json:"password_env"`
}

func (c CalendarConfig) ResolvePassword() string {
	if c.PasswordEnv == "" {
		return ""
	}
	return os.Getenv(c.PasswordEnv)
}

type TTSConfig struct {
	URL       string `json:"url"`
	APIKeyEnv string `json:"api_key_env"`
	Speaker   string `json:"speaker"`
	Language  string `json:"language"`
}

func (t TTSConfig) ResolveAPIKey() string {
	if t.APIKeyEnv == "" {
		return ""
	}
	return os.Getenv(t.APIKeyEnv)
}

// VoiceConfig sets up full-duplex voice calls. They need a duplex engine
// URL and speech-to-text (tools.stt) for the user's side.
type VoiceConfig struct {
	URL       string `json:"url"`         // duplex engine WebSocket, e.g. wss://host/duplex/ws
	APIKeyEnv string `json:"api_key_env"` // env var with the bearer token
	Voice     string `json:"voice"`       // engine voice preset, e.g. NATF2
	Persona   string `json:"persona"`     // engine persona; empty uses the built-in one
}

func (v VoiceConfig) ResolveAPIKey() string {
	if v.APIKeyEnv == "" {
		return ""
	}
	return os.Getenv(v.APIKeyEnv)
}

type ToolsConfig struct {
	PDF           PDFConfig           `json:"pdf"`
	STT           STTConfig           `json:"stt"`
	TTS           TTSConfig           `json:"tts"`
	Image         ImageConfig         `json:"image"`
	Cron          CronToolsConfig     `json:"cron"`
	HomeAssistant HomeAssistantConfig `json:"home_assistant"`
	Calendar      CalendarConfig      `json:"calendar"`
}

func DefaultConfig() *Config {
	return &Config{
		Agents: AgentsConfig{
			Defaults: AgentDefaults{
				Workspace:         "~/.localagent/workspace",
				Model:             "llama3.2:latest",
				MaxTokens:         8192,
				Temperature:       0.7,
				MaxToolIterations: 20,
			},
		},
		Provider: ProviderConfig{
			APIBase: "http://localhost:11434/v1",
		},
		Gateway: GatewayConfig{
			Host: "0.0.0.0",
			Port: 18790,
		},
		Heartbeat: HeartbeatConfig{
			Enabled:  true,
			Interval: 30,
		},
		WebChat: WebChatConfig{
			Host: "0.0.0.0",
			Port: 18791,
		},
	}
}

func LoadConfig(path string) (*Config, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return nil, fmt.Errorf("config file required: %w", err)
	}

	cfg := &Config{}
	if err := json.Unmarshal(data, cfg); err != nil {
		return nil, err
	}

	applyEnvOverrides(cfg)

	base := strings.TrimRight(cfg.Provider.APIBase, "/")
	if u, err := url.Parse(base); err == nil && u.Host != "" && u.Path == "" {
		base += "/v1"
	}
	cfg.Provider.APIBase = base

	return cfg, nil
}

func SaveConfig(path string, cfg *Config) error {
	cfg.mu.RLock()
	defer cfg.mu.RUnlock()

	data, err := json.MarshalIndent(cfg, "", "  ")
	if err != nil {
		return err
	}

	dir := filepath.Dir(path)
	if err := os.MkdirAll(dir, 0755); err != nil {
		return err
	}

	return os.WriteFile(path, data, 0644)
}

func (c *Config) WorkspacePath() string {
	c.mu.RLock()
	defer c.mu.RUnlock()
	return expandHome(c.Agents.Defaults.Workspace)
}

func (c *Config) DataDir() string {
	home, _ := os.UserHomeDir()
	return filepath.Join(home, ".localagent")
}

// MediaDir is where the web chat keeps uploads, which chat messages
// reference by file name.
func MediaDir(dataDir string) string {
	return filepath.Join(dataDir, "webchat", "media")
}

// ImagesDir is where image jobs (from the Images page and the
// generate_image tool) keep their prompts and results.
func ImagesDir(dataDir string) string {
	return filepath.Join(dataDir, "webchat", "images")
}

// ServiceDomains extracts host from configured service URLs
// (provider API base, tools, voice engine).
func (c *Config) ServiceDomains() []string {
	var domains []string
	for _, rawURL := range []string{
		c.Provider.APIBase,
		c.Tools.PDF.URL,
		c.Tools.STT.URL,
		c.Tools.TTS.URL,
		c.Tools.Image.URL,
		c.Tools.HomeAssistant.URL,
		c.Tools.Calendar.URL,
		c.Voice.URL,
	} {
		if rawURL == "" {
			continue
		}
		u, err := url.Parse(rawURL)
		if err != nil || u.Host == "" {
			continue
		}
		domains = append(domains, u.Host)
	}
	return domains
}

func expandHome(path string) string {
	if path == "" {
		return path
	}
	if path[0] == '~' {
		home, _ := os.UserHomeDir()
		if len(path) > 1 && path[1] == '/' {
			return home + path[1:]
		}
		return home
	}
	return path
}

func applyEnvOverrides(cfg *Config) {
	if v := os.Getenv("LOCALAGENT_WORKSPACE"); v != "" {
		cfg.Agents.Defaults.Workspace = v
	}
	if v := os.Getenv("LOCALAGENT_MODEL"); v != "" {
		cfg.Agents.Defaults.Model = v
	}
	if v := os.Getenv("LOCALAGENT_API_BASE"); v != "" {
		cfg.Provider.APIBase = v
	}
	if v := os.Getenv("LOCALAGENT_HEARTBEAT_ENABLED"); v == "false" || v == "0" {
		cfg.Heartbeat.Enabled = false
	}
	if v := os.Getenv("LOCALAGENT_HEALTH_PORT"); v != "" {
		var port int
		if _, err := fmt.Sscanf(v, "%d", &port); err == nil {
			cfg.Gateway.Port = port
		}
	}
}
