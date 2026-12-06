package tools

import (
	"context"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"time"

	"localagent/pkg/bus"
	"localagent/pkg/config"
	"localagent/pkg/imagegen"
	"localagent/pkg/session"
)

const imageTimeout = 10 * time.Minute

// GenerateImageTool creates an image with the image service and posts it to
// the chat. Images are saved in the web chat media directory, where the chat
// serves them from.
type GenerateImageTool struct {
	cfg        config.ImageConfig
	mediaDir   string
	bus        *bus.MessageBus
	sessions   *session.SessionManager
	channel    string
	chatID     string
	sessionKey string
	source     session.Source
}

func NewGenerateImageTool(cfg config.ImageConfig, mediaDir string, msgBus *bus.MessageBus, sessions *session.SessionManager) *GenerateImageTool {
	return &GenerateImageTool{cfg: cfg, mediaDir: mediaDir, bus: msgBus, sessions: sessions, source: session.SourceReply}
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

	resp, err := imagegen.Generate(ctx, t.cfg, imagegen.GenerateRequest{
		Model:          model,
		Prompt:         prompt,
		NegativePrompt: negative,
		Width:          width,
		Height:         height,
		Count:          1,
	})
	if err != nil {
		return ErrorResult(fmt.Sprintf("image generation failed: %v. Tell the user instead of retrying.", err))
	}
	images, err := resp.Decode()
	if err != nil || len(images) == 0 {
		return ErrorResult(fmt.Sprintf("image service returned no image: %v", err))
	}

	path, err := t.save(images[0])
	if err != nil {
		return ErrorResult(fmt.Sprintf("saving the image failed: %v", err))
	}
	if t.channel == "" || t.chatID == "" {
		return ErrorResult("no chat to show the image in")
	}
	key := t.sessionKey
	if key == "" {
		key = t.channel + ":" + t.chatID
	}
	t.sessions.Deliver(t.bus, key, t.channel, t.chatID, t.source, "", []string{path})
	return SilentResult(fmt.Sprintf("The image (%s, model %s) is now shown to the user in the chat. Do not describe how to view it.", filepath.Base(path), model))
}

// save writes a PNG to the media directory under a new unique name.
func (t *GenerateImageTool) save(data []byte) (string, error) {
	if err := os.MkdirAll(t.mediaDir, 0700); err != nil {
		return "", err
	}
	f, err := os.CreateTemp(t.mediaDir, "image-*.png")
	if err != nil {
		return "", err
	}
	_, err = f.Write(data)
	if cerr := f.Close(); err == nil {
		err = cerr
	}
	if err != nil {
		os.Remove(f.Name())
		return "", err
	}
	return f.Name(), nil
}
