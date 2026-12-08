package agent

import (
	"context"
	"encoding/json"
	"fmt"
	"maps"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"sync/atomic"
	"time"
	"unicode/utf8"

	"database/sql"

	"localagent/pkg/activity"
	"localagent/pkg/bus"
	"localagent/pkg/config"
	"localagent/pkg/constants"
	"localagent/pkg/db"
	"localagent/pkg/finance"
	"localagent/pkg/imagegen"
	"localagent/pkg/logger"
	"localagent/pkg/prompts"
	"localagent/pkg/providers"
	"localagent/pkg/session"
	"localagent/pkg/state"
	"localagent/pkg/todo"
	"localagent/pkg/tools"
	"localagent/pkg/utils"
)

type AgentLoop struct {
	bus            *bus.MessageBus
	provider       providers.LLMProvider
	workspace      string
	model          string
	contextWindow  int // Maximum context window size in tokens
	maxIterations  int
	sessions       *session.SessionManager
	state          *state.Manager
	contextBuilder *ContextBuilder
	tools          *tools.ToolRegistry
	activity       activity.Emitter
	running        atomic.Bool
	mu             sync.Mutex // Serializes runAgentLoop to prevent races on shared tool state
	summarizing    sync.Map   // Tracks which sessions are currently being summarized
	database       *sql.DB
	todoService    *todo.TodoService
	images         *imagegen.Store
}

// processOptions configures how a message is processed
type processOptions struct {
	SessionKey      string              // Session identifier for history/context
	Channel         string              // Target channel for tool execution
	ChatID          string              // Target chat ID for tool execution
	SenderID        string              // Sender identifier (for activity events)
	UserMessage     string              // User message content (may include prefix)
	Media           []string            // Media file paths attached to the message
	DefaultResponse string              // Response when LLM returns empty
	EnableSummary   bool                // Whether to trigger summarization
	Deliver         bool                // Whether to publish the reply to the channel
	NoHistory       bool                // If true, don't load session history
	ChannelPrompt   string              // Channel-specific system prompt section
	LLMOptions      map[string]any      // Extra LLM request fields for this turn
	Persisted       bool                // If true, user message was already saved to session by the channel
	Tools           *tools.ToolRegistry // Tools of this turn; nil means all tools
}

// createToolRegistry creates a tool registry with common tools.
func createToolRegistry(workspace string, cfg *config.Config, msgBus *bus.MessageBus, todoService *todo.TodoService, sessions *session.SessionManager, images *imagegen.Store) *tools.ToolRegistry {
	registry := tools.NewToolRegistry()

	// File system tools: confined to the workspace, skills are readable too
	globalSkills, builtinSkills := skillDirs()
	registry.Register(tools.NewReadFileTool(workspace, globalSkills, builtinSkills))
	registry.Register(tools.NewWriteFileTool(workspace))
	registry.Register(tools.NewListDirTool(workspace, globalSkills, builtinSkills))
	registry.Register(tools.NewEditFileTool(workspace))
	registry.Register(tools.NewAppendFileTool(workspace))

	// Shell execution
	registry.Register(tools.NewExecTool(workspace))

	// News tool
	registry.Register(tools.NewNewsTool(30))
	registry.Register(tools.NewAIPapersTool(30))

	// Yahoo Finance tools (shared client for auth)
	yf := finance.NewYahooClient()
	registry.Register(tools.NewStockTool(yf))
	registry.Register(tools.NewCurrencyTool(yf))

	// Task tools (query, add, modify cover all CRUD + batch operations)
	registry.Register(tools.NewQueryTasksTool(todoService))
	registry.Register(tools.NewAddTaskTool(todoService))
	registry.Register(tools.NewModifyTasksTool(todoService))
	registry.Register(tools.NewListTaskTagsTool(todoService))

	// Block tools
	registry.Register(tools.NewAddBlockTool(todoService))
	registry.Register(tools.NewRemoveBlockTool(todoService))

	// Link tools
	registry.Register(tools.NewAddLinkTool(todoService))
	registry.Register(tools.NewRemoveLinkTool(todoService))

	registry.Register(tools.NewMessageTool(msgBus, sessions))

	if cfg.Tools.Image.URL != "" {
		registry.Register(tools.NewGenerateImageTool(cfg.Tools.Image, images, msgBus, sessions))
	}

	if cfg.Tools.PDF.URL != "" {
		registry.Register(tools.NewPDFToTextTool(workspace, cfg.Tools.PDF.URL, cfg.Tools.PDF.ResolveAPIKey()))
	}

	if cfg.Tools.STT.URL != "" {
		registry.Register(tools.NewTranscribeAudioTool(workspace, cfg.Tools.STT.URL, cfg.Tools.STT.ResolveAPIKey()))
	}

	if cfg.Tools.HomeAssistant.URL != "" {
		registry.Register(tools.NewLocationTool(cfg.Tools.HomeAssistant.URL, cfg.Tools.HomeAssistant.ResolveAPIKey(), cfg.Tools.HomeAssistant.LocationUser))
	}

	if cfg.Tools.Calendar.URL != "" {
		registry.Register(tools.NewCalendarTool(cfg.Tools.Calendar.URL, cfg.Tools.Calendar.Username, cfg.Tools.Calendar.ResolvePassword()))
	}

	return registry
}

func NewAgentLoop(cfg *config.Config, msgBus *bus.MessageBus, provider providers.LLMProvider) *AgentLoop {
	workspace := cfg.WorkspacePath()
	os.MkdirAll(workspace, 0755)

	// Open SQLite database and migrate
	dbPath := filepath.Join(workspace, "localagent.db")
	database, err := db.Open(dbPath)
	if err != nil {
		logger.Error("failed to open database: %v", err)
		os.Exit(1)
	}
	todoService := todo.NewTodoService(database)

	sessionsManager := session.NewSessionManager(filepath.Join(workspace, "sessions"))

	// Create tool registry for main agent
	images := imagegen.NewStore(config.ImagesDir(cfg.DataDir()), cfg.Tools.Image)
	toolsRegistry := createToolRegistry(workspace, cfg, msgBus, todoService, sessionsManager, images)

	// Create state manager for atomic state persistence
	stateManager := state.NewManager(workspace)

	// Create context builder and set tools registry
	contextBuilder := NewContextBuilder(workspace)
	contextBuilder.SetToolsRegistry(toolsRegistry)
	if cfg.Tools.PDF.URL != "" {
		contextBuilder.SetPDFService(cfg.Tools.PDF.URL, cfg.Tools.PDF.ResolveAPIKey())
	}
	if cfg.Tools.STT.URL != "" {
		contextBuilder.SetSTTService(cfg.Tools.STT.URL, cfg.Tools.STT.ResolveAPIKey())
	}

	return &AgentLoop{
		bus:            msgBus,
		provider:       provider,
		workspace:      workspace,
		model:          cfg.Agents.Defaults.Model,
		contextWindow:  cfg.Agents.Defaults.MaxTokens,
		maxIterations:  cfg.Agents.Defaults.MaxToolIterations,
		sessions:       sessionsManager,
		state:          stateManager,
		contextBuilder: contextBuilder,
		tools:          toolsRegistry,
		activity:       activity.NopEmitter{},
		summarizing:    sync.Map{},
		database:       database,
		todoService:    todoService,
		images:         images,
	}
}

func (al *AgentLoop) SetActivityEmitter(e activity.Emitter) {
	al.activity = e
}

func (al *AgentLoop) GetTodoService() *todo.TodoService {
	return al.todoService
}

// GetImageStore returns the image jobs shared by the tool and the web chat.
func (al *AgentLoop) GetImageStore() *imagegen.Store {
	return al.images
}

// emitActivity broadcasts an activity event via SSE and persists it to the session.
func (al *AgentLoop) emitActivity(sessionKey string, evt activity.Event) {
	al.activity.Emit(evt)
	if sessionKey != "" {
		al.sessions.AddActivity(sessionKey, evt)
	}
}

func (al *AgentLoop) Run(ctx context.Context) error {
	al.running.Store(true)

	for al.running.Load() {
		select {
		case <-ctx.Done():
			return nil
		default:
			msg, ok := al.bus.ConsumeInbound(ctx)
			if !ok {
				continue
			}

			if _, err := al.processMessage(ctx, msg); err != nil {
				// Persist the error so it survives page reload
				al.sessions.Deliver(al.bus, msg.SessionKey, msg.Channel, msg.ChatID, session.SourceSystem,
					fmt.Sprintf("Error processing message: %v", err), nil)
			}
		}
	}

	return nil
}

func (al *AgentLoop) Stop() {
	al.running.Store(false)
	al.images.Stop()
	if al.database != nil {
		al.database.Close()
	}
}

func (al *AgentLoop) GetSessionManager() *session.SessionManager {
	return al.sessions
}

func (al *AgentLoop) RegisterTool(tool tools.Tool) {
	al.tools.Register(tool)
}

func (al *AgentLoop) WasMessageToolCalled() bool {
	if tool, ok := al.tools.Get("message"); ok {
		if mt, ok := tool.(*tools.MessageTool); ok {
			return mt.WasCalled()
		}
	}
	return false
}

func (al *AgentLoop) deliveredByMessageTool(content string) bool {
	if tool, ok := al.tools.Get("message"); ok {
		if mt, ok := tool.(*tools.MessageTool); ok {
			return mt.Delivered(content)
		}
	}
	return false
}

// GetToolDomains returns all domains declared by registered tools.
func (al *AgentLoop) GetToolDomains() []string {
	return al.tools.DeclaredDomains()
}

// RecordLastChannel records the last active channel for this workspace.
// This uses the atomic state save mechanism to prevent data loss on crash.
func (al *AgentLoop) RecordLastChannel(channel string) error {
	return al.state.SetLastChannel(channel)
}

// RecordLastChatID records the last active chat ID for this workspace.
// This uses the atomic state save mechanism to prevent data loss on crash.
func (al *AgentLoop) RecordLastChatID(chatID string) error {
	return al.state.SetLastChatID(chatID)
}

func (al *AgentLoop) ProcessDirect(ctx context.Context, content, sessionKey string) (string, error) {
	return al.ProcessDirectWithChannel(ctx, content, sessionKey, "cli", "direct")
}

func (al *AgentLoop) ProcessDirectWithChannel(ctx context.Context, content, sessionKey, channel, chatID string) (string, error) {
	msg := bus.InboundMessage{
		Channel:    channel,
		SenderID:   "cron",
		ChatID:     chatID,
		Content:    content,
		SessionKey: sessionKey,
	}

	return al.processMessage(ctx, msg)
}

// ProcessEvent relays triggered cron events with a rolling session history,
// so the agent knows what it relayed recently.
func (al *AgentLoop) ProcessEvent(ctx context.Context, content, channel, chatID string) (string, error) {
	const maxHistory = 10

	response, err := al.runAgentLoop(ctx, processOptions{
		SessionKey:      eventSession,
		Channel:         channel,
		ChatID:          chatID,
		UserMessage:     content,
		DefaultResponse: session.EmptyReply,
	})

	if history := al.sessions.GetHistory(eventSession); len(history) > maxHistory {
		al.sessions.TruncateHistory(eventSession, maxHistory)
	}

	return response, err
}

// checkInHidden are the tools a check-in goes without: the check-in prompt
// carries the news and location already, and the decision tool is its only
// way to reach the user.
var checkInHidden = []string{"message", "tech_news", "ai_papers", "get_user_location"}

// ProcessCheckIn runs one periodic check-in. The prompt holds everything the
// harness gathered; decide is the tool that ends the turn with the decision.
// A check-in starts without history and leaves none behind.
func (al *AgentLoop) ProcessCheckIn(ctx context.Context, prompt, channel, chatID string, decide tools.Tool) error {
	defer al.sessions.TruncateHistory(checkInSession, 0)
	_, err := al.runAgentLoop(ctx, processOptions{
		SessionKey:    checkInSession,
		Channel:       channel,
		ChatID:        chatID,
		UserMessage:   prompt,
		NoHistory:     true,
		ChannelPrompt: prompts.CheckInSystem,
		Tools:         al.tools.Derive(checkInHidden, decide),
	})
	return err
}

func (al *AgentLoop) processMessage(ctx context.Context, msg bus.InboundMessage) (string, error) {
	// Add message preview to log (show full content for error messages)
	var logContent string
	if strings.Contains(msg.Content, "Error:") || strings.Contains(msg.Content, "error") {
		logContent = msg.Content // Full content for errors
	} else {
		logContent = utils.Truncate(msg.Content, 80)
	}
	logger.Info("processing message from %s:%s session=%s: %s", msg.Channel, msg.SenderID, msg.SessionKey, logContent)

	var channelPrompt string
	var llmOptions map[string]any
	if msg.Channel == constants.VoiceChannel {
		// Someone is waiting on the call: answer from the tools without
		// reasoning first, which cuts seconds off every result.
		channelPrompt = fmt.Sprintf(prompts.VoiceSystem, msg.Metadata[constants.VoiceTranscriptKey])
		llmOptions = noThinking
	}

	return al.runAgentLoop(ctx, processOptions{
		SessionKey:      msg.SessionKey,
		Channel:         msg.Channel,
		ChatID:          msg.ChatID,
		SenderID:        msg.SenderID,
		UserMessage:     msg.Content,
		Media:           msg.Media,
		DefaultResponse: session.EmptyReply,
		EnableSummary:   true,
		Deliver:         true,
		Persisted:       msg.Persisted,
		ChannelPrompt:   channelPrompt,
		LLMOptions:      llmOptions,
	})
}

// runAgentLoop is the core message processing logic.
// It handles context building, LLM calls, tool execution, and response handling.
func (al *AgentLoop) runAgentLoop(ctx context.Context, opts processOptions) (string, error) {
	al.mu.Lock()
	defer al.mu.Unlock()

	// 0. Record the chat that check-ins and cron events go to
	if channel, chatID := opts.conversation(); channel != "" && chatID != "" && !constants.IsInternalChannel(channel) {
		if err := al.RecordLastChannel(channel + ":" + chatID); err != nil {
			logger.Warn("failed to record last channel: %v", err)
		}
	}

	if opts.Tools == nil {
		opts.Tools = al.tools
	}

	// 1. Update tool contexts
	al.updateToolContexts(opts)

	// 2. Build messages
	var history []providers.Message
	var summary string
	if !opts.NoHistory {
		history = al.sessions.GetHistory(opts.SessionKey)
		summary = al.sessions.GetSummary(opts.SessionKey)

		// If the message was already persisted by the channel, trim queued
		// user messages from the tail of history. These are messages that
		// were saved to session on arrival but haven't been processed yet.
		// BuildMessages will re-add the current user message with proper
		// media handling.
		if opts.Persisted {
			for len(history) > 0 && history[len(history)-1].Role == "user" {
				history = history[:len(history)-1]
			}
		}
	}
	messages := al.contextBuilder.BuildMessages(
		history,
		summary,
		opts.UserMessage,
		opts.Media,
		opts.Channel,
		opts.ChatID,
		opts.ChannelPrompt,
	)

	// 3. Save user message to session (skip if already persisted by channel)
	if !opts.Persisted {
		src := session.SourceUser
		if opts.Channel == constants.VoiceChannel {
			src = session.SourceVoice
		}
		al.sessions.Post(opts.SessionKey, src, "user", opts.UserMessage, opts.Media)
	}

	// 4. Signal processing started (for webchat processing indicator)
	al.activity.Emit(activity.Event{Type: "processing_start"})

	// 5. Run LLM iteration loop
	finalContent, iteration, tokenCount, err := al.runLLMIteration(ctx, messages, opts)
	if err != nil {
		// Emit completion activity so the processing state resets
		al.emitActivity(opts.SessionKey, activity.Event{
			Type:      activity.Complete,
			Timestamp: time.Now(),
			Message:   fmt.Sprintf("Error after %d iterations", iteration),
			Detail: map[string]any{
				"session":    opts.SessionKey,
				"iterations": iteration,
				"error":      err.Error(),
			},
		})
		return "", err
	}

	// 6. Emit completion activity (before saving message so it sorts earlier in timeline)
	al.emitActivity(opts.SessionKey, activity.Event{
		Type:      activity.Complete,
		Timestamp: time.Now(),
		Message:   fmt.Sprintf("Complete (%d iterations, %d chars)", iteration, len(finalContent)),
		Detail: map[string]any{
			"session":    opts.SessionKey,
			"iterations": iteration,
			"length":     len(finalContent),
		},
	})

	// 7. Save the reply to the session and publish it. Empty replies are
	// never stored or shown.
	// A reply the message tool already delivered is not sent twice.
	if opts.Deliver {
		if !al.deliveredByMessageTool(finalContent) {
			al.sessions.Deliver(al.bus, opts.SessionKey, opts.Channel, opts.ChatID, session.SourceReply, finalContent, nil)
		}
	} else {
		al.sessions.Post(opts.SessionKey, session.SourceReply, "assistant", finalContent, nil)
	}
	if strings.TrimSpace(finalContent) == "" {
		finalContent = opts.DefaultResponse
	}

	// 8. Optional: summarization
	if opts.EnableSummary {
		al.maybeSummarize(opts.SessionKey, tokenCount)
	}

	// 9. Log response
	responsePreview := utils.Truncate(finalContent, 120)
	logger.Info("response: %s (session=%s iterations=%d len=%d)", responsePreview, opts.SessionKey, iteration, len(finalContent))

	return finalContent, nil
}

// runLLMIteration executes the LLM call loop with tool handling.
// Returns the final content, iteration count, last known token count, and any error.
func (al *AgentLoop) runLLMIteration(ctx context.Context, messages []providers.Message, opts processOptions) (string, int, int, error) {
	iteration := 0
	var finalContent string
	var lastTokenCount int

	for iteration < al.maxIterations {
		iteration++

		logger.Debug("LLM iteration %d/%d", iteration, al.maxIterations)

		// Build tool definitions
		providerToolDefs := opts.Tools.ToProviderDefs()

		// Log LLM request details
		logger.Debug("LLM request: iteration=%d model=%s messages=%d tools=%d", iteration, al.model, len(messages), len(providerToolDefs))
		logger.Debug("full LLM request: iteration=%d messages=%s tools=%s", iteration, formatMessagesForLog(messages), formatToolsForLog(providerToolDefs))

		// Call LLM
		options := map[string]any{
			"max_tokens":  8192,
			"temperature": 0.7,
		}
		maps.Copy(options, opts.LLMOptions)
		response, err := al.provider.Chat(ctx, messages, providerToolDefs, al.model, options)

		if err != nil {
			logger.Error("LLM call failed: iteration=%d: %v", iteration, err)
			al.emitActivity(opts.SessionKey, activity.Event{
				Type:      activity.LLMError,
				Timestamp: time.Now(),
				Message:   fmt.Sprintf("LLM error on iteration #%d", iteration),
				Detail:    map[string]any{"error": err.Error()},
			})
			return "", iteration, lastTokenCount, fmt.Errorf("LLM call failed: %w", err)
		}

		if response.Usage != nil {
			lastTokenCount = response.Usage.PromptTokens + response.Usage.CompletionTokens
		}

		// Check if no tool calls - we're done
		if len(response.ToolCalls) == 0 {
			finalContent = response.Content
			logger.Info("LLM response (direct answer): iteration=%d chars=%d", iteration, len(finalContent))
			turnDetail := map[string]any{
				"iteration": iteration,
				"model":     al.model,
				"chars":     len(finalContent),
			}
			if response.ReasoningContent != "" {
				turnDetail["reasoning"] = response.ReasoningContent
			}
			if response.Usage != nil {
				turnDetail["usage"] = map[string]any{
					"prompt_tokens":     response.Usage.PromptTokens,
					"completion_tokens": response.Usage.CompletionTokens,
					"total_tokens":      response.Usage.TotalTokens,
				}
			}
			al.emitActivity(opts.SessionKey, activity.Event{
				Type:      activity.LLMTurn,
				Timestamp: time.Now(),
				Message:   fmt.Sprintf("LLM #%d: %d chars (%s)", iteration, len(finalContent), al.model),
				Detail:    turnDetail,
			})
			break
		}

		// Log tool calls
		toolNames := make([]string, 0, len(response.ToolCalls))
		for _, tc := range response.ToolCalls {
			toolNames = append(toolNames, tc.Name)
		}
		logger.Info("LLM requested tool calls: %v (count=%d iteration=%d)", toolNames, len(response.ToolCalls), iteration)

		// Emit LLM turn that produced tool calls
		callDetail := map[string]any{
			"iteration": iteration,
			"model":     al.model,
			"tools":     toolNames,
		}
		if response.ReasoningContent != "" {
			callDetail["reasoning"] = response.ReasoningContent
		}
		al.emitActivity(opts.SessionKey, activity.Event{
			Type:      activity.LLMTurn,
			Timestamp: time.Now(),
			Message:   fmt.Sprintf("LLM #%d: calling %s (%s)", iteration, strings.Join(toolNames, ", "), al.model),
			Detail:    callDetail,
		})

		// Build assistant message with tool calls
		assistantMsg := tools.BuildAssistantToolCallMessage(response.Content, response.ReasoningContent, response.ToolCalls)
		messages = append(messages, assistantMsg)

		// Save assistant message with tool calls to session
		al.sessions.AddFullMessage(opts.SessionKey, assistantMsg)

		// Execute tool calls
		endTurn := false
		for _, tc := range response.ToolCalls {
			// Log tool call with arguments preview
			argsJSON, _ := json.Marshal(tc.Arguments)
			argsPreview := utils.Truncate(string(argsJSON), 200)
			logger.Info("tool call: %s(%s) iteration=%d", tc.Name, argsPreview, iteration)

			channel, chatID := opts.conversation()
			toolResult := opts.Tools.ExecuteWithContext(ctx, tc.Name, tc.Arguments, channel, chatID)
			endTurn = endTurn || (toolResult.EndTurn && !toolResult.IsError)

			status := "success"
			if toolResult.IsError {
				status = "error"
			}
			al.emitActivity(opts.SessionKey, activity.Event{
				Type:      activity.ToolExec,
				Timestamp: time.Now(),
				Message:   fmt.Sprintf("%s: %s", tc.Name, status),
				Detail: map[string]any{
					"tool":   tc.Name,
					"params": utils.Truncate(string(argsJSON), 500),
					"status": status,
					"result": utils.Truncate(toolResult.ForLLM, 500),
				},
			})

			toolResultMsg := tools.BuildToolResultMessage(tc.ID, tc.Name, toolResult)
			messages = append(messages, toolResultMsg)

			// Save tool result message to session
			al.sessions.AddFullMessage(opts.SessionKey, toolResultMsg)
		}
		if endTurn {
			break
		}
	}

	return finalContent, iteration, lastTokenCount, nil
}

// updateToolContexts tells the tools that post to the user where to post
// and as what.
func (al *AgentLoop) updateToolContexts(opts processOptions) {
	src := turnSource(opts.SessionKey)
	// Replies go to the conversation of the turn; heartbeat and cron turns
	// run in their own sessions and post to the chat of their channel.
	chatKey := opts.SessionKey
	if src != session.SourceReply {
		chatKey = opts.Channel + ":" + opts.ChatID
	}
	channel, chatID := opts.conversation()
	for _, name := range opts.Tools.List() {
		tool, _ := opts.Tools.Get(name)
		if st, ok := tool.(tools.SourcedTool); ok {
			st.SetTurn(chatKey, src)
		}
		if ct, ok := tool.(tools.ContextualTool); ok {
			ct.SetContext(channel, chatID)
		}
	}
}

// conversation is the chat that everything of this turn except its direct
// reply goes to: messages, images, scheduled reminders and later check-ins.
// A user turn belongs to the chat of its session, so a voice turn, which
// joins the web chat, answers in the call but follows up in the web chat. A
// proactive turn runs in its own session and goes to the chat it targets.
func (opts processOptions) conversation() (channel, chatID string) {
	if turnSource(opts.SessionKey) == session.SourceReply {
		if channel, chatID, ok := strings.Cut(opts.SessionKey, ":"); ok && channel != "" && chatID != "" {
			return channel, chatID
		}
	}
	return opts.Channel, opts.ChatID
}

// Proactive turns run in their own sessions.
const (
	eventSession   = "heartbeat"
	checkInSession = "checkin"
)

// turnSource is the source of what a turn of the given session posts to the
// user: proactive turns run in their own sessions.
func turnSource(sessionKey string) session.Source {
	switch {
	case sessionKey == eventSession || sessionKey == checkInSession:
		return session.SourceHeartbeat
	case strings.HasPrefix(sessionKey, "cron-"):
		return session.SourceCron
	default:
		return session.SourceReply
	}
}

// maybeSummarize triggers summarization if the session history exceeds thresholds.
func (al *AgentLoop) maybeSummarize(sessionKey string, tokenCount int) {
	newHistory := al.sessions.GetHistory(sessionKey)
	if tokenCount == 0 {
		tokenCount = al.estimateTokens(newHistory)
	}
	threshold := al.contextWindow * 75 / 100

	if len(newHistory) > 50 || tokenCount > threshold {
		if _, loading := al.summarizing.LoadOrStore(sessionKey, true); !loading {
			go func() {
				defer al.summarizing.Delete(sessionKey)
				al.memoryFlush(sessionKey)
				al.summarizeSession(sessionKey)
			}()
		}
	}
}

// memoryFlush runs a mini agent turn to persist important conversation context
// to daily notes before summarization truncates the history.
func (al *AgentLoop) memoryFlush(sessionKey string) {
	history := al.sessions.GetHistory(sessionKey)
	if len(history) == 0 {
		return
	}

	ctx, cancel := context.WithTimeout(context.Background(), 60*time.Second)
	defer cancel()

	registry := tools.NewToolRegistry()
	registry.Register(tools.NewWriteFileTool(al.workspace))
	registry.Register(tools.NewAppendFileTool(al.workspace))
	registry.Register(tools.NewReadFileTool(al.workspace))

	todayPath := al.contextBuilder.GetMemoryStore().GetTodayFile()

	systemMsg := providers.Message{
		Role:    "system",
		Content: strings.TrimSpace(prompts.MemoryFlushSystem) + " " + todayPath,
	}

	userMsg := providers.Message{
		Role:    "user",
		Content: strings.TrimSpace(prompts.MemoryFlushUser),
	}

	messages := []providers.Message{systemMsg}
	messages = append(messages, history...)
	messages = append(messages, userMsg)

	result, err := tools.RunToolLoop(ctx, tools.ToolLoopConfig{
		Provider:      al.provider,
		Model:         al.model,
		Tools:         registry,
		MaxIterations: 3,
	}, messages, "", "")

	if err != nil {
		logger.Warn("memory flush failed for session %s: %v", sessionKey, err)
		return
	}

	logger.Info("memory flush completed for session %s: %d iterations", sessionKey, result.Iterations)
}

// GetStartupInfo returns information about loaded tools and skills for logging.
func (al *AgentLoop) GetStartupInfo() map[string]any {
	info := make(map[string]any)

	// Tools info
	tools := al.tools.List()
	info["tools"] = map[string]any{
		"count": len(tools),
		"names": tools,
	}

	// Skills info
	info["skills"] = al.contextBuilder.GetSkillsInfo()

	return info
}

// formatMessagesForLog formats messages for logging
func formatMessagesForLog(messages []providers.Message) string {
	if len(messages) == 0 {
		return "[]"
	}

	var result strings.Builder
	fmt.Fprintf(&result, "[\n")
	for i, msg := range messages {
		fmt.Fprintf(&result, "  [%d] Role: %s\n", i, msg.Role)
		if len(msg.ToolCalls) > 0 {
			fmt.Fprintf(&result, "  ToolCalls:\n")
			for _, tc := range msg.ToolCalls {
				fmt.Fprintf(&result, "    - ID: %s, Type: %s, Name: %s\n", tc.ID, tc.Type, tc.Name)
				if tc.Function != nil {
					fmt.Fprintf(&result, "      Arguments: %s\n", utils.Truncate(tc.Function.Arguments, 200))
				}
			}
		}
		if msg.Content != "" {
			content := utils.Truncate(msg.Content, 200)
			fmt.Fprintf(&result, "  Content: %s\n", content)
		}
		if msg.ToolCallID != "" {
			fmt.Fprintf(&result, "  ToolCallID: %s\n", msg.ToolCallID)
		}
		fmt.Fprintf(&result, "\n")
	}
	fmt.Fprintf(&result, "]")
	return result.String()
}

// formatToolsForLog formats tool definitions for logging
func formatToolsForLog(tools []providers.ToolDefinition) string {
	if len(tools) == 0 {
		return "[]"
	}

	var result strings.Builder
	fmt.Fprintf(&result, "[\n")
	for i, tool := range tools {
		fmt.Fprintf(&result, "  [%d] Type: %s, Name: %s\n", i, tool.Type, tool.Function.Name)
		fmt.Fprintf(&result, "      Description: %s\n", tool.Function.Description)
		if len(tool.Function.Parameters) > 0 {
			fmt.Fprintf(&result, "      Parameters: %s\n", utils.Truncate(fmt.Sprintf("%v", tool.Function.Parameters), 200))
		}
	}
	fmt.Fprintf(&result, "]")
	return result.String()
}

// summarizeSession folds the older part of the session into its summary,
// keeping the last few messages verbatim for continuity. The summary only
// replaces what the model sees; the user's timeline keeps every message.
func (al *AgentLoop) summarizeSession(sessionKey string) {
	ctx, cancel := context.WithTimeout(context.Background(), 120*time.Second)
	defer cancel()

	const keep = 4
	history, ids := al.sessions.Context(sessionKey)
	if len(history) <= keep {
		return
	}
	cut := len(history) - keep
	// Do not separate tool results from the call that produced them.
	for cut > 0 && history[cut].Role == "tool" {
		cut--
	}
	if cut == 0 {
		return
	}

	// Only the conversation itself is summarized; messages too large for
	// the summarizer are skipped.
	maxMessageChars := al.contextWindow * 3 / 2
	var lines []string
	omitted := false
	for _, m := range history[:cut] {
		if (m.Role != "user" && m.Role != "assistant") || strings.TrimSpace(m.Content) == "" {
			continue
		}
		if len(m.Content) > maxMessageChars {
			omitted = true
			continue
		}
		lines = append(lines, fmt.Sprintf("%s: %s", m.Role, strings.TrimSpace(m.Content)))
	}

	summary := al.sessions.GetSummary(sessionKey)
	for _, chunk := range chunkLines(lines, al.contextWindow) {
		next, err := al.summarizeChunk(ctx, summary, chunk)
		if err != nil {
			logger.Warn("summarization failed for session %s: %v", sessionKey, err)
			return
		}
		summary = next
	}
	if summary == "" {
		return
	}
	if omitted {
		summary += "\n[Note: Some oversized messages were omitted from this summary.]"
	}
	al.sessions.Compact(sessionKey, summary, ids[cut-1])
	logger.Info("summarized session %s up to message %d", sessionKey, ids[cut-1])
}

// chunkLines splits transcript lines into chunks that fit in half of a
// context window of the given size in tokens (about three characters each).
func chunkLines(lines []string, contextWindow int) [][]string {
	budget := contextWindow * 3 / 2
	var chunks [][]string
	var cur []string
	size := 0
	for _, l := range lines {
		if size+len(l) > budget && len(cur) > 0 {
			chunks = append(chunks, cur)
			cur, size = nil, 0
		}
		cur = append(cur, l)
		size += len(l)
	}
	if len(cur) > 0 {
		chunks = append(chunks, cur)
	}
	return chunks
}

// summarizeChunk returns the summary updated with a chunk of transcript.
func (al *AgentLoop) summarizeChunk(ctx context.Context, summary string, chunk []string) (string, error) {
	if summary == "" {
		summary = "(none yet)"
	}
	user := fmt.Sprintf(prompts.SummarizeUser, summary, strings.Join(chunk, "\n"))
	resp, err := al.provider.Chat(ctx, []providers.Message{
		{Role: "system", Content: strings.TrimSpace(prompts.SummarizeSystem)},
		{Role: "user", Content: user},
	}, nil, al.model, map[string]any{
		"max_tokens":  1024,
		"temperature": 0.3,
	})
	if err != nil {
		return "", err
	}
	out := strings.TrimSpace(resp.Content)
	if out == "" {
		return "", fmt.Errorf("empty summary")
	}
	return out, nil
}

// estimateTokens estimates the number of tokens in a message list.
// Uses rune count instead of byte length so that CJK and other multi-byte
// characters are not over-counted (a Chinese character is 3 bytes but roughly
// one token).
func (al *AgentLoop) estimateTokens(messages []providers.Message) int {
	total := 0
	for _, m := range messages {
		total += utf8.RuneCountInString(m.Content) / 3
	}
	return total
}
