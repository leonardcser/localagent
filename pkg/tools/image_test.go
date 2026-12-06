package tools

import (
	"context"
	"encoding/base64"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"os"
	"testing"

	"localagent/pkg/bus"
	"localagent/pkg/config"
	"localagent/pkg/imagegen"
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

	cfg := config.ImageConfig{URL: srv.URL, APIKeyEnv: "TEST_IMAGE_KEY"}
	images := imagegen.NewStore(t.TempDir(), cfg)
	defer images.Stop()
	msgBus := bus.NewMessageBus()
	sessions := session.NewSessionManager("")
	tool := NewGenerateImageTool(cfg, images, msgBus, sessions)
	tool.SetContext("web", "default")

	res := tool.Execute(context.Background(), map[string]any{"prompt": "a lighthouse at dusk", "orientation": "landscape"})
	if res.IsError {
		t.Fatalf("Execute: %s", res.ForLLM)
	}
	if got["model"] != "sdxl" || got["prompt"] != "a lighthouse at dusk" || got["width"] != 1344.0 {
		t.Fatalf("generate request = %v", got)
	}

	jobs := images.All()
	if len(jobs) != 1 || jobs[0].Status != "done" || jobs[0].ImageCount != 1 {
		t.Fatalf("gallery = %+v", jobs)
	}
	if data, _ := os.ReadFile(images.ImagePath(jobs[0].ID, 0)); string(data) != string(png) {
		t.Fatalf("saved image = %q", data)
	}
	out, _ := msgBus.SubscribeOutbound(context.Background())
	if out.Source != "reply" || len(out.Media) != 1 || out.Media[0] != imagegen.ResultURL(jobs[0].ID, 0) {
		t.Fatalf("outbound = %+v", out)
	}
	page, _ := sessions.Page("web:default", 0, 10)
	if len(page) != 1 || page[0].Media[0] != out.Media[0] {
		t.Fatalf("chat = %+v", page)
	}

	if res := tool.Execute(context.Background(), map[string]any{}); !res.IsError {
		t.Fatal("missing prompt accepted")
	}
}
