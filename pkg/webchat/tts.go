package webchat

import (
	"bytes"
	"encoding/json"
	"io"
	"net/http"
	"strings"
	"time"

	"localagent/pkg/logger"

	"github.com/labstack/echo/v5"
)

// ttsClient streams audio, so it bounds only the wait for response headers.
var ttsClient = &http.Client{
	Transport: &http.Transport{
		Proxy:                 http.ProxyFromEnvironment,
		DisableCompression:    true,
		ResponseHeaderTimeout: 30 * time.Second,
	},
}

func (s *Server) handleTTS(c *echo.Context) error {
	tts := s.channel.tts
	if tts.URL == "" {
		return httpError(http.StatusServiceUnavailable, "text-to-speech is not configured")
	}

	var input struct {
		Text string `json:"text"`
	}
	if err := bindJSON(c, &input); err != nil {
		return err
	}
	if strings.TrimSpace(input.Text) == "" {
		return httpError(http.StatusBadRequest, "text is required")
	}

	body, _ := json.Marshal(map[string]string{
		"text":     input.Text,
		"speaker":  tts.Speaker,
		"language": tts.Language,
	})
	req, err := http.NewRequestWithContext(c.Request().Context(), "POST", tts.URL+"/stream", bytes.NewReader(body))
	if err != nil {
		return err
	}
	req.Header.Set("Content-Type", "application/json")
	if key := tts.ResolveAPIKey(); key != "" {
		req.Header.Set("Authorization", "Bearer "+key)
	}

	resp, err := ttsClient.Do(req)
	if err != nil {
		return httpError(http.StatusBadGateway, "text-to-speech unreachable")
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		b, _ := io.ReadAll(io.LimitReader(resp.Body, 1024))
		logger.Error("tts returned %d: %s", resp.StatusCode, b)
		return httpError(http.StatusBadGateway, "text-to-speech failed")
	}

	w := c.Response()
	w.Header().Set("Content-Type", "audio/wav")
	w.WriteHeader(http.StatusOK)
	rc := http.NewResponseController(w)
	buf := make([]byte, 8192)
	for {
		n, readErr := resp.Body.Read(buf)
		if n > 0 {
			if _, err := w.Write(buf[:n]); err != nil {
				return nil
			}
			rc.Flush()
		}
		if readErr != nil {
			return nil
		}
	}
}
