// Package imagegen talks to the image generation service configured under
// tools.image (generate, edit and upscale endpoints plus /health).
package imagegen

import (
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"net/http"

	"localagent/pkg/config"
)

type GenerateRequest struct {
	Model          string   `json:"model"`
	Prompt         string   `json:"prompt"`
	NegativePrompt string   `json:"negative_prompt,omitempty"`
	Width          int      `json:"width,omitempty"`
	Height         int      `json:"height,omitempty"`
	Seed           *int     `json:"seed,omitempty"`
	Steps          *int     `json:"steps,omitempty"`
	GuidanceScale  *float64 `json:"guidance_scale,omitempty"`
	Count          int      `json:"count,omitempty"`
}

// Response is what generate, edit and upscale return: base64 PNGs.
type Response struct {
	Images []string `json:"images"`
	Width  int      `json:"width"`
	Height int      `json:"height"`
}

// Decode returns the images of the response as bytes.
func (r Response) Decode() ([][]byte, error) {
	out := make([][]byte, 0, len(r.Images))
	for i, b64 := range r.Images {
		data, err := base64.StdEncoding.DecodeString(b64)
		if err != nil {
			return nil, fmt.Errorf("image %d: %w", i, err)
		}
		out = append(out, data)
	}
	return out, nil
}

type Health struct {
	LoadedModel    *string  `json:"loaded_model"`
	GenerateModels []string `json:"generate_models"`
	EditModels     []string `json:"edit_models"`
	UpscaleModels  []string `json:"upscale_models"`
}

// Do sends a request to the service, authenticated with its API key.
func Do(ctx context.Context, cfg config.ImageConfig, method, path, contentType string, body io.Reader) (*http.Response, error) {
	req, err := http.NewRequestWithContext(ctx, method, cfg.URL+path, body)
	if err != nil {
		return nil, err
	}
	if contentType != "" {
		req.Header.Set("Content-Type", contentType)
	}
	if apiKey := cfg.ResolveAPIKey(); apiKey != "" {
		req.Header.Set("Authorization", "Bearer "+apiKey)
	}
	return http.DefaultClient.Do(req)
}

// GetJSON calls the service and decodes its JSON reply into v.
func GetJSON(ctx context.Context, cfg config.ImageConfig, method, path string, v any) error {
	resp, err := Do(ctx, cfg, method, path, "", nil)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	return decode(resp, v)
}

// Generate runs a text-to-image request.
func Generate(ctx context.Context, cfg config.ImageConfig, req GenerateRequest) (Response, error) {
	var out Response
	body, err := json.Marshal(req)
	if err != nil {
		return out, err
	}
	resp, err := Do(ctx, cfg, "POST", "/generate", "application/json", bytes.NewReader(body))
	if err != nil {
		return out, err
	}
	defer resp.Body.Close()
	return out, decode(resp, &out)
}

func decode(resp *http.Response, v any) error {
	if resp.StatusCode != http.StatusOK {
		body, _ := io.ReadAll(io.LimitReader(resp.Body, 4096))
		return fmt.Errorf("image service returned %d: %s", resp.StatusCode, bytes.TrimSpace(body))
	}
	if err := json.NewDecoder(resp.Body).Decode(v); err != nil {
		return fmt.Errorf("invalid response from image service: %w", err)
	}
	return nil
}
