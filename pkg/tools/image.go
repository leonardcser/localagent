package tools

import (
	"context"
	"fmt"
	"strings"
	"time"

	"localagent/pkg/bus"
	"localagent/pkg/config"
	"localagent/pkg/imagegen"
	"localagent/pkg/session"
)

// imageTimeout covers the queue wait and the generation itself.
const imageTimeout = 15 * time.Minute

// GenerateImageTool queues an image job in the same store as the Images
// page, so the result is kept in the gallery, and posts it to the chat.
type GenerateImageTool struct {
	cfg        config.ImageConfig
	images     *imagegen.Store
	bus        *bus.MessageBus
	sessions   *session.SessionManager
	channel    string
	chatID     string
	sessionKey string
	source     session.Source
}

func NewGenerateImageTool(cfg config.ImageConfig, images *imagegen.Store, msgBus *bus.MessageBus, sessions *session.SessionManager) *GenerateImageTool {
	return &GenerateImageTool{cfg: cfg, images: images, bus: msgBus, sessions: sessions, source: session.SourceReply}
}

func (t *GenerateImageTool) Name() string { return "generate_image" }

func (t *GenerateImageTool) Description() string {
	return "Generate an image from a text prompt and show it to the user in the chat. Write a detailed English prompt (subject, style, composition, lighting). Takes up to a few minutes."
}

func (t *GenerateImageTool) Parameters() map[string]any {
	return map[string]any{
		"type": "object",
		"properties": map[string]any{
			"prompt": map[string]any{
				"type":        "string",
				"description": "What the image shows, in detail.",
			},
			"negative_prompt": map[string]any{
				"type":        "string",
				"description": "What the image must not show.",
			},
			"orientation": map[string]any{
				"type":        "string",
				"enum":        []string{"square", "landscape", "portrait"},
				"description": "Image shape (default square).",
			},
		},
		"required": []string{"prompt"},
	}
}

func (t *GenerateImageTool) SetContext(channel, chatID string) {
	t.channel, t.chatID = channel, chatID
}

func (t *GenerateImageTool) SetTurn(sessionKey string, src session.Source) {
	t.sessionKey, t.source = sessionKey, src
}

func (t *GenerateImageTool) Execute(ctx context.Context, args map[string]any) *ToolResult {
	prompt, _ := args["prompt"].(string)
	if strings.TrimSpace(prompt) == "" {
		return ErrorResult("'prompt' is required")
	}
	negative, _ := args["negative_prompt"].(string)
	width, height := 1024, 1024
	switch args["orientation"] {
	case "landscape":
		width, height = 1344, 768
	case "portrait":
		width, height = 768, 1344
	}

	ctx, cancel := context.WithTimeout(ctx, imageTimeout)
	defer cancel()

	var health imagegen.Health
	if err := imagegen.GetJSON(ctx, t.cfg, "GET", "/health", &health); err != nil {
		return ErrorResult(fmt.Sprintf("image service unavailable: %v", err))
	}
	if len(health.GenerateModels) == 0 {
		return ErrorResult("the image service offers no generation model")
	}
	model := health.GenerateModels[0]
	if health.LoadedModel != nil {
		for _, m := range health.GenerateModels {
			if m == *health.LoadedModel {
				model = m
			}
		}
	}

	job := &imagegen.Job{
		Type:           "generate",
		Model:          model,
		Prompt:         prompt,
		NegativePrompt: negative,
		Width:          width,
		Height:         height,
		Count:          1,
	}
	if err := t.images.Submit(job, nil); err != nil {
		return ErrorResult(fmt.Sprintf("image generation failed: %v. Tell the user instead of retrying.", err))
	}
	done, err := t.images.Wait(ctx, job.ID)
	if err != nil {
		return ErrorResult(fmt.Sprintf("image generation failed: %v. It may still appear on the Images page.", err))
	}
	if done.Status != "done" || done.ImageCount == 0 {
		return ErrorResult(fmt.Sprintf("image generation failed: %s. Tell the user instead of retrying.", done.Error))
	}
	if t.channel == "" || t.chatID == "" {
		return ErrorResult("no chat to show the image in")
	}
	key := t.sessionKey
	if key == "" {
		key = t.channel + ":" + t.chatID
	}
	t.sessions.Deliver(t.bus, key, t.channel, t.chatID, t.source, "", []string{imagegen.ResultURL(job.ID, 0)})
	return SilentResult(fmt.Sprintf("The image (model %s) is now shown to the user in the chat and kept on the Images page. Do not describe how to view it.", model))
}
