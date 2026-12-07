package main

import (
	"bufio"
	"bytes"
	"context"
	"errors"
	"fmt"
	"net/http"
	"os"
	"os/signal"
	"path/filepath"
	"slices"
	"strings"
	"syscall"
	"time"

	"localagent/pkg/agent"
	"localagent/pkg/bus"
	"localagent/pkg/channels"
	"localagent/pkg/config"
	"localagent/pkg/constants"
	"localagent/pkg/cron"
	"localagent/pkg/health"
	"localagent/pkg/heartbeat"
	"localagent/pkg/logger"
	"localagent/pkg/prompts"
	"localagent/pkg/providers"
	"localagent/pkg/proxy"
	"localagent/pkg/reminder"
	"localagent/pkg/todo"
	"localagent/pkg/tools"
	"localagent/pkg/voice"
	"localagent/pkg/webchat"
)

func main() {
	if len(os.Args) < 2 {
		printHelp()
		os.Exit(1)
	}

	switch os.Args[1] {
	case "onboard":
		onboardCmd()
	case "agent":
		agentCmd()
	case "gateway":
		gatewayCmd()
	case "status":
		statusCmd()
	case "version", "--version", "-v":
		fmt.Printf("localagent %s\n", version)
	default:
		fmt.Printf("Unknown command: %s\n", os.Args[1])
		printHelp()
		os.Exit(1)
	}
}

var version = "dev"

func printHelp() {
	fmt.Printf("localagent - Personal AI Agent v%s\n\n", version)
	fmt.Println("Usage: localagent <command>")
	fmt.Println()
	fmt.Println("Commands:")
	fmt.Println("  onboard     Initialize configuration and workspace")
	fmt.Println("  agent       Interact with the agent directly")
	fmt.Println("  gateway     Start localagent gateway (channels, heartbeat, health)")
	fmt.Println("  status      Show localagent status")
	fmt.Println("  version     Show version information")
}

func getConfigPath() string {
	home, _ := os.UserHomeDir()
	return filepath.Join(home, ".localagent", "config.json")
}

func loadConfig() (*config.Config, error) {
	return config.LoadConfig(getConfigPath())
}

func onboardCmd() {
	configPath := getConfigPath()

	if _, err := os.Stat(configPath); err == nil {
		fmt.Printf("Config already exists at %s\n", configPath)
		fmt.Print("Overwrite? (y/n): ")
		var response string
		fmt.Scanln(&response)
		if response != "y" {
			fmt.Println("Aborted.")
			return
		}
	}

	cfg := config.DefaultConfig()
	if err := config.SaveConfig(configPath, cfg); err != nil {
		fmt.Printf("Error saving config: %v\n", err)
		os.Exit(1)
	}

	workspace := cfg.WorkspacePath()
	os.MkdirAll(workspace, 0755)

	fmt.Println("localagent is ready!")
	fmt.Println("\nNext steps:")
	fmt.Println("  1. Edit config:", configPath)
	fmt.Println("  2. Chat: localagent agent -m \"Hello!\"")
}

func agentCmd() {
	message := ""
	sessionKey := "cli:default"

	args := os.Args[2:]
	for i := 0; i < len(args); i++ {
		switch args[i] {
		case "--debug", "-d":
			logger.Init(logger.LevelDebug)
		case "-m", "--message":
			if i+1 < len(args) {
				message = args[i+1]
				i++
			}
		case "-s", "--session":
			if i+1 < len(args) {
				sessionKey = args[i+1]
				i++
			}
		}
	}

	cfg, err := loadConfig()
	if err != nil {
		fmt.Printf("Error loading config: %v\n", err)
		os.Exit(1)
	}

	p := startProxy(cfg)
	defer p.Stop(context.Background())

	provider := providers.NewHTTPProvider(
		cfg.Provider.ResolveAPIKey(),
		cfg.Provider.APIBase,
		cfg.Provider.Proxy,
	)

	msgBus := bus.NewMessageBus()
	agentLoop := agent.NewAgentLoop(cfg, msgBus, provider)

	// Add tool-declared domains to proxy whitelist
	p.Whitelist().Add(agentLoop.GetToolDomains()...)

	startupInfo := agentLoop.GetStartupInfo()
	logger.Info("agent initialized: tools=%d", startupInfo["tools"].(map[string]any)["count"])

	if message != "" {
		ctx := context.Background()
		response, err := agentLoop.ProcessDirect(ctx, message, sessionKey)
		if err != nil {
			fmt.Printf("Error: %v\n", err)
			os.Exit(1)
		}
		fmt.Println(response)
	} else {
		fmt.Println("localagent interactive mode (type 'exit' to quit)")
		interactiveMode(agentLoop, sessionKey)
	}
}

func interactiveMode(agentLoop *agent.AgentLoop, sessionKey string) {
	reader := bufio.NewReader(os.Stdin)
	for {
		fmt.Print("> ")
		line, err := reader.ReadString('\n')
		if err != nil {
			fmt.Println("\nGoodbye!")
			return
		}

		input := strings.TrimSpace(line)
		if input == "" {
			continue
		}
		if input == "exit" || input == "quit" {
			fmt.Println("Goodbye!")
			return
		}

		ctx := context.Background()
		response, err := agentLoop.ProcessDirect(ctx, input, sessionKey)
		if err != nil {
			fmt.Fprintf(os.Stderr, "Error: %v\n", err)
			continue
		}
		fmt.Println(response)
	}
}

func gatewayCmd() {
	args := os.Args[2:]
	for _, arg := range args {
		if arg == "--debug" || arg == "-d" {
			logger.Init(logger.LevelDebug)
			break
		}
	}

	cfg, err := loadConfig()
	if err != nil {
		fmt.Printf("Error loading config: %v\n", err)
		os.Exit(1)
	}

	p := startProxy(cfg)

	provider := providers.NewHTTPProvider(
		cfg.Provider.ResolveAPIKey(),
		cfg.Provider.APIBase,
		cfg.Provider.Proxy,
	)

	msgBus := bus.NewMessageBus()
	agentLoop := agent.NewAgentLoop(cfg, msgBus, provider)

	// Add tool-declared domains to proxy whitelist
	p.Whitelist().Add(agentLoop.GetToolDomains()...)

	startupInfo := agentLoop.GetStartupInfo()
	toolsInfo := startupInfo["tools"].(map[string]any)
	skillsInfo := startupInfo["skills"].(map[string]any)
	fmt.Printf("Agent: tools=%d skills=%d/%d\n", toolsInfo["count"], skillsInfo["available"], skillsInfo["total"])

	eventQueue := heartbeat.NewEventQueue()
	cronService := setupCronTool(agentLoop, msgBus, cfg.WorkspacePath(), eventQueue)

	heartbeatService := heartbeat.NewHeartbeatService(
		cfg.WorkspacePath(),
		cfg.Heartbeat.Interval,
		cfg.Heartbeat.MaxDailyMessages,
		cfg.Heartbeat.Enabled,
	)
	heartbeatService.SetBus(msgBus)
	heartbeatService.SetEventQueue(eventQueue)
	if ah := cfg.Heartbeat.ActiveHours; ah != nil {
		heartbeatService.SetActiveHours(&heartbeat.ActiveHours{
			Start:    ah.Start,
			End:      ah.End,
			Timezone: ah.Timezone,
		})
	}
	sessions := agentLoop.GetSessionManager()
	heartbeatService.SetSessionManager(sessions)
	heartbeatService.SetCheckIn(agentLoop.ProcessCheckIn)
	heartbeatService.SetSources(checkInSources(cfg, agentLoop.GetTodoService()))
	heartbeatService.SetEventHandler(func(prompt, channel, chatID string) *tools.ToolResult {
		if channel == "" || chatID == "" {
			channel, chatID = "cli", "direct"
		}
		lastID := sessions.LastID("heartbeat")
		response, err := agentLoop.ProcessEvent(context.Background(), prompt, channel, chatID)
		if err != nil {
			return tools.ErrorResult(fmt.Sprintf("Cron event error: %v", err))
		}
		// The message tool already delivered the reminder and kept it in the
		// target session: only the delivered message stays in history.
		if agentLoop.WasMessageToolCalled() {
			sessions.Rewind("heartbeat", lastID)
			return tools.SilentResult("Delivered via message tool")
		}
		return tools.NewToolResult(strings.TrimSpace(response))
	})

	channelManager := channels.NewManager(msgBus)

	webCh := webchat.NewWebChatChannel(&cfg.WebChat, msgBus, cfg.DataDir(), cfg.Tools.STT, cfg.Tools.TTS, cfg.Tools.Image, agentLoop.GetImageStore())
	webCh.SetSessionManager(agentLoop.GetSessionManager())
	webCh.SetTodoService(agentLoop.GetTodoService())
	agentLoop.GetTodoService().SetListener(webCh.BroadcastTaskEvent)
	agentLoop.GetTodoService().SetBlockListener(webCh.BroadcastBlockEvent)
	agentLoop.GetTodoService().SetLinkListener(webCh.BroadcastLinkEvent)
	agentLoop.GetTodoService().SetAreaListener(webCh.BroadcastAreas)
	channelManager.RegisterChannel("web", webCh)
	agentLoop.SetActivityEmitter(webCh)

	if cfg.Voice.URL != "" && cfg.Tools.STT.URL != "" {
		voiceCh := newVoiceChannel(cfg, msgBus, agentLoop)
		webCh.SetVoice(voiceCh)
		channelManager.RegisterChannel(constants.VoiceChannel, voiceCh)
	}

	enabledChannels := channelManager.GetEnabledChannels()
	if len(enabledChannels) > 0 {
		fmt.Printf("Channels enabled: %s\n", enabledChannels)
	}

	// The first SIGINT/SIGTERM starts a graceful shutdown; a second one kills.
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	defer stop()

	healthServer := health.NewServer(cfg.Gateway.Host, cfg.Gateway.Port)
	healthServer.RegisterCheck("llm", func() (bool, string) {
		req, err := http.NewRequestWithContext(ctx, http.MethodGet, strings.TrimRight(cfg.Provider.APIBase, "/")+"/models", nil)
		if err != nil {
			return false, err.Error()
		}
		resp, err := http.DefaultClient.Do(req)
		if err != nil {
			return false, err.Error()
		}
		resp.Body.Close()
		return resp.StatusCode < 500, fmt.Sprintf("status %d", resp.StatusCode)
	})
	go func() {
		if err := healthServer.StartContext(ctx); err != nil && err != http.ErrServerClosed {
			logger.Error("health server error: %v", err)
		}
	}()

	if err := cronService.Start(); err != nil {
		fmt.Printf("Error starting cron service: %v\n", err)
	}

	if err := heartbeatService.Start(); err != nil {
		fmt.Printf("Error starting heartbeat service: %v\n", err)
	}

	if err := channelManager.StartAll(ctx); err != nil {
		fmt.Printf("Error starting channels: %v\n", err)
		os.Exit(1)
	}

	reminderService := reminder.NewService(agentLoop.GetTodoService().DB(), webCh)
	reminderService.Start()

	agentDone := make(chan struct{})
	go func() {
		agentLoop.Run(ctx)
		close(agentDone)
	}()

	healthServer.SetReady(true)
	fmt.Printf("Gateway started on %s:%d\n", cfg.Gateway.Host, cfg.Gateway.Port)
	fmt.Println("Press Ctrl+C to stop")

	<-ctx.Done()
	stop()

	fmt.Println("\nShutting down...")
	healthServer.SetReady(false)
	shutdownCtx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()

	// Stop taking requests and producing work, let the agent finish its
	// current turn, then close the database it uses.
	channelManager.StopAll(shutdownCtx)
	reminderService.Stop()
	heartbeatService.Stop()
	cronService.Stop()
	select {
	case <-agentDone:
	case <-shutdownCtx.Done():
		logger.Warn("agent did not finish its turn before shutdown")
	}
	agentLoop.Stop()
	healthServer.Stop(shutdownCtx)
	p.Stop(shutdownCtx)
	fmt.Println("Gateway stopped")
}

// newVoiceChannel wires voice calls: the duplex engine talks with the user,
// Whisper transcribes the user's turns, and turns that need the agent join
// the web session.
func newVoiceChannel(cfg *config.Config, msgBus *bus.MessageBus, agentLoop *agent.AgentLoop) *voice.Channel {
	persona := cfg.Voice.Persona
	if persona == "" {
		persona = strings.TrimSpace(prompts.VoicePersona)
	}
	stt := cfg.Tools.STT
	return voice.NewChannel(msgBus, voice.Options{
		Engine: &voice.PersonaPlex{
			URL:     cfg.Voice.URL,
			Token:   cfg.Voice.ResolveAPIKey(),
			Voice:   cfg.Voice.Voice,
			Persona: persona,
		},
		SessionKey: webchat.WebSessionKey,
		Transcribe: func(ctx context.Context, wav []byte) (string, error) {
			return tools.Transcribe(ctx, bytes.NewReader(wav), "turn.wav", stt.URL, stt.ResolveAPIKey())
		},
		Triage: agentLoop.VoiceTriage,
	})
}

// checkInSources reads the open tasks due by today, the top stories and,
// with Home Assistant configured, the user's location.
func checkInSources(cfg *config.Config, todos *todo.TodoService) heartbeat.Sources {
	src := heartbeat.Sources{
		Tasks: func() []todo.Task {
			due := todos.QueryTasks(todo.TaskQuery{DueBefore: time.Now().Format(time.DateOnly)})
			return slices.DeleteFunc(due, func(t todo.Task) bool { return t.Status == "done" })
		},
		Stories: heartbeat.TopStories,
	}
	if ha := cfg.Tools.HomeAssistant; ha.URL != "" {
		location := tools.NewLocationTool(ha.URL, ha.ResolveAPIKey(), ha.LocationUser)
		src.Location = func(ctx context.Context) (string, error) {
			res := location.Execute(ctx, nil)
			if res.IsError {
				return "", errors.New(res.ForLLM)
			}
			return res.ForLLM, nil
		}
	}
	return src
}

func statusCmd() {
	cfg, err := loadConfig()
	if err != nil {
		fmt.Printf("Error loading config: %v\n", err)
		return
	}

	configPath := getConfigPath()

	fmt.Printf("localagent v%s\n\n", version)

	if _, err := os.Stat(configPath); err == nil {
		fmt.Println("Config:", configPath)
	} else {
		fmt.Println("Config: not found")
	}

	workspace := cfg.WorkspacePath()
	if _, err := os.Stat(workspace); err == nil {
		fmt.Println("Workspace:", workspace)
	} else {
		fmt.Println("Workspace: not found")
	}

	fmt.Printf("Model: %s\n", cfg.Agents.Defaults.Model)
	fmt.Printf("API Base: %s\n", cfg.Provider.APIBase)

	hasKey := cfg.Provider.ResolveAPIKey() != ""
	if hasKey {
		fmt.Println("API Key: configured")
	} else {
		fmt.Println("API Key: not set")
	}
}

func startProxy(cfg *config.Config) *proxy.Proxy {
	wl := proxy.NewWhitelist()
	wl.Add(cfg.ServiceDomains()...)
	wl.Add(cfg.AllowedDomains...)
	wl.Add("*.push.apple.com", "fcm.googleapis.com", "updates.push.services.mozilla.com")
	p := proxy.New(wl)
	if err := p.Start(); err != nil {
		fmt.Printf("Error starting proxy: %v\n", err)
		os.Exit(1)
	}
	addr := p.Addr()
	os.Setenv("HTTP_PROXY", addr)
	os.Setenv("HTTPS_PROXY", addr)
	os.Setenv("http_proxy", addr)
	os.Setenv("https_proxy", addr)
	return p
}

func setupCronTool(agentLoop *agent.AgentLoop, msgBus *bus.MessageBus, workspace string, eventQueue *heartbeat.EventQueue) *cron.CronService {
	cronStorePath := filepath.Join(workspace, "cron", "jobs.json")

	cronService := cron.NewCronService(cronStorePath, nil)

	cronTool := tools.NewCronTool(cronService, agentLoop, msgBus)
	cronTool.SetSessionManager(agentLoop.GetSessionManager())
	cronTool.SetEventEnqueuer(func(source, message, channel, chatID string, wake bool) {
		e := heartbeat.Event{
			Source:  source,
			Message: message,
			Channel: channel,
			ChatID:  chatID,
		}
		if wake {
			eventQueue.EnqueueAndWake(e)
		} else {
			eventQueue.Enqueue(e)
		}
	})
	agentLoop.RegisterTool(cronTool)

	cronService.SetOnJob(func(job *cron.CronJob) (string, error) {
		return cronTool.ExecuteJob(context.Background(), job)
	})

	return cronService
}
