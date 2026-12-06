package tools

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"testing"

	"localagent/pkg/bus"
	"localagent/pkg/config"
	"localagent/pkg/session"
)

func TestGenerateImagePostsToChat(t *testing.T) {
	png := []byte("\x89PNG fake")
	var got map[string]any
	srv := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Header.Get("Authorization") != "Bearer secret" {
			http.Error(w, "unauthorized", http.StatusUnauthorized)
			return
		}
		switch r.URL.Path {
		case "/health":
			json.NewEncoder(w).Encode(map[string]any{"generate_models": []string{"flux", "sdxl"}, "loaded_model": "sdxl"})
		case "/generate":
			json.NewDecoder(r.Body).Decode(&got)
			json.NewEncoder(w).Encode(map[string]any{"images": []string{base64.StdEncoding.EncodeToString(png)}})
		default:
			http.NotFound(w, r)
		}
	}))
	defer srv.Close()
	t.Setenv("TEST_IMAGE_KEY", "secret")

	mediaDir := t.TempDir()
	msgBus := bus.NewMessageBus()
	sessions := session.NewSessionManager("")
	tool := NewGenerateImageTool(config.ImageConfig{URL: srv.URL, APIKeyEnv: "TEST_IMAGE_KEY"}, mediaDir, msgBus, sessions)
	tool.SetContext("web", "default")

	res := tool.Execute(context.Background(), map[string]any{"prompt": "a lighthouse at dusk", "orientation": "landscape"})
	if res.IsError {
		t.Fatalf("Execute: %s", res.ForLLM)
	}
	if got["model"] != "sdxl" || got["prompt"] != "a lighthouse at dusk" || got["width"] != 1344.0 {
		t.Fatalf("generate request = %v", got)
	}

	out, _ := msgBus.SubscribeOutbound(context.Background())
	if out.Source != "reply" || len(out.Media) != 1 || filepath.Dir(out.Media[0]) != mediaDir {
		t.Fatalf("outbound = %+v", out)
	}
	if data, _ := os.ReadFile(out.Media[0]); string(data) != string(png) {
		t.Fatalf("saved image = %q", data)
	}
	page, _ := sessions.Page("web:default", 0, 10)
	if len(page) != 1 || page[0].Media[0] != out.Media[0] {
		t.Fatalf("chat = %+v", page)
	}

	if res := tool.Execute(context.Background(), map[string]any{}); !res.IsError {
		t.Fatal("missing prompt accepted")
	}
}
