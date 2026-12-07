package webchat

import (
	"bytes"
	"context"
	"encoding/json"
	"mime/multipart"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"localagent/pkg/bus"
	"localagent/pkg/config"
	"localagent/pkg/db"
	"localagent/pkg/imagegen"
	"localagent/pkg/session"
	"localagent/pkg/todo"
)

type testEnv struct {
	t      *testing.T
	server *Server
	bus    *bus.MessageBus
}

func newTestEnv(t *testing.T) *testEnv {
	t.Helper()
	database, err := db.Open(":memory:")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { database.Close() })

	dataDir := t.TempDir()
	msgBus := bus.NewMessageBus()
	images := imagegen.NewStore(filepath.Join(dataDir, "images"), config.ImageConfig{})
	t.Cleanup(images.Stop)
	ch := NewWebChatChannel(&config.WebChatConfig{}, msgBus, dataDir, config.STTConfig{}, config.TTSConfig{}, config.ImageConfig{}, images)
	ch.SetSessionManager(session.NewSessionManager(filepath.Join(dataDir, "sessions")))
	ch.SetTodoService(todo.NewTodoService(database))

	s := NewServer(ch)
	ch.server = s
	t.Cleanup(func() { s.Stop(context.Background()) })
	return &testEnv{t: t, server: s, bus: msgBus}
}

func (e *testEnv) do(req *http.Request) *httptest.ResponseRecorder {
	e.t.Helper()
	req.Header.Set("Sec-Fetch-Site", "same-origin")
	rec := httptest.NewRecorder()
	e.server.echo.ServeHTTP(rec, req)
	return rec
}

func (e *testEnv) json(method, path string, body any) *httptest.ResponseRecorder {
	e.t.Helper()
	var buf bytes.Buffer
	if body != nil {
		json.NewEncoder(&buf).Encode(body)
	}
	req := httptest.NewRequest(method, path, &buf)
	req.Header.Set("Content-Type", "application/json")
	return e.do(req)
}

func (e *testEnv) upload(filename, content string) *httptest.ResponseRecorder {
	e.t.Helper()
	var buf bytes.Buffer
	w := multipart.NewWriter(&buf)
	part, _ := w.CreateFormFile("file", filename)
	part.Write([]byte(content))
	w.Close()
	req := httptest.NewRequest("POST", "/api/upload", &buf)
	req.Header.Set("Content-Type", w.FormDataContentType())
	return e.do(req)
}

func expect(t *testing.T, rec *httptest.ResponseRecorder, code int) {
	t.Helper()
	if rec.Code != code {
		t.Fatalf("status = %d, want %d; body: %s", rec.Code, code, rec.Body)
	}
}

func decode[T any](t *testing.T, rec *httptest.ResponseRecorder) T {
	t.Helper()
	var v T
	if err := json.Unmarshal(rec.Body.Bytes(), &v); err != nil {
		t.Fatalf("decode %s: %v", rec.Body, err)
	}
	return v
}

func expectError(t *testing.T, rec *httptest.ResponseRecorder, code int) {
	t.Helper()
	expect(t, rec, code)
	if body := decode[map[string]string](t, rec); body["error"] == "" {
		t.Fatalf("error body = %s, want {\"error\": ...}", rec.Body)
	}
}

func TestMediaNamesKeepResultURLs(t *testing.T) {
	got := mediaNames([]string{"/data/webchat/media/photo.png", "/api/image/result/ab12/0"})
	if got[0] != "photo.png" || got[1] != "/api/image/result/ab12/0" {
		t.Fatalf("mediaNames = %v", got)
	}
}

func TestSafeFilename(t *testing.T) {
	cases := map[string]string{
		"photo.png":                        "photo.png",
		`..\..\..\..\..\..\..\..\....??`:   "file",
		"../../etc/passwd":                 "passwd",
		`C:\Users\leo\report final.pdf`:    "report final.pdf",
		".hidden":                          "hidden",
		"a<b>c|d?.txt":                     "a_b_c_d_.txt",
		"..":                               "file",
		"":                                 "file",
		"résumé 2026.pdf":                  "résumé 2026.pdf",
		"tab\tnew\nline.txt":               "tab_new_line.txt",
		strings.Repeat("x", 300) + ".jpeg": strings.Repeat("x", 95) + ".jpeg",
	}
	for in, want := range cases {
		if got := safeFilename(in); got != want {
			t.Errorf("safeFilename(%q) = %q, want %q", in, got, want)
		}
	}
}

func TestUploadStoresSafeNamesInMediaDir(t *testing.T) {
	e := newTestEnv(t)

	rec := e.upload(`..\..\..\..\..\..\..\..\....??`, "OK?")
	expect(t, rec, http.StatusCreated)
	up := decode[uploadResponse](t, rec)
	if up.Name != "file" || up.URL != "/api/media/file" {
		t.Fatalf("upload = %+v", up)
	}

	second := decode[uploadResponse](t, e.upload("../file", "again"))
	if second.Name != "file_1" {
		t.Fatalf("duplicate name = %q, want file_1", second.Name)
	}

	entries, _ := os.ReadDir(e.server.mediaDir)
	if len(entries) != 2 {
		t.Fatalf("media dir has %d entries, want 2", len(entries))
	}
	if entries, _ := os.ReadDir(filepath.Dir(filepath.Dir(e.server.mediaDir))); len(entries) != 2 {
		t.Fatalf("upload escaped the media dir: %v", entries)
	}

	rec = e.do(httptest.NewRequest("GET", up.URL, nil))
	expect(t, rec, http.StatusOK)
	if rec.Body.String() != "OK?" {
		t.Fatalf("media body = %q", rec.Body)
	}
	if csp := rec.Header().Get("Content-Security-Policy"); !strings.Contains(csp, "sandbox") {
		t.Fatalf("media served without sandbox CSP: %q", csp)
	}
}

func TestMediaRejectsTraversal(t *testing.T) {
	e := newTestEnv(t)
	os.WriteFile(filepath.Join(filepath.Dir(e.server.mediaDir), "secret"), []byte("secret"), 0644)

	for _, p := range []string{
		"/api/media/..%2Fsecret",
		"/api/media/%2E%2E",
		"/api/media/..%5Csecret",
		"/api/media/missing.png",
	} {
		rec := e.do(httptest.NewRequest("GET", p, nil))
		expectError(t, rec, http.StatusNotFound)
	}
}

func TestSendMessageOnlyAcceptsUploads(t *testing.T) {
	e := newTestEnv(t)

	for _, media := range []string{"/etc/passwd", "../webchat/push/vapid.json", "missing.png"} {
		rec := e.json("POST", "/api/messages", map[string]any{"content": "hi", "media": []string{media}})
		expectError(t, rec, http.StatusBadRequest)
	}

	up := decode[uploadResponse](t, e.upload("notes.txt", "hello"))
	rec := e.json("POST", "/api/messages", map[string]any{"content": "see file", "media": []string{up.Name}})
	expect(t, rec, http.StatusAccepted)
	if sent := decode[ChatMessage](t, rec); sent.ID == 0 || sent.Source != "user" || sent.Media[0] != up.Name {
		t.Fatalf("sent message = %+v", sent)
	}

	msg, ok := e.bus.ConsumeInbound(context.Background())
	if !ok || len(msg.Media) != 1 || msg.Media[0] != filepath.Join(e.server.mediaDir, up.Name) {
		t.Fatalf("inbound media = %v", msg.Media)
	}

	history := decode[historyResponse](t, e.do(httptest.NewRequest("GET", "/api/history", nil)))
	if len(history.Messages) != 1 || len(history.Messages[0].Media) != 1 || history.Messages[0].Media[0] != up.Name {
		t.Fatalf("history must expose upload names, not paths: %+v", history.Messages)
	}

	expectError(t, e.json("POST", "/api/messages", map[string]any{"content": "  "}), http.StatusBadRequest)
}

func TestRejectsCrossOriginRequests(t *testing.T) {
	e := newTestEnv(t)

	form := httptest.NewRequest("POST", "/api/messages", strings.NewReader("content=rm+-rf"))
	form.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	form.Header.Set("Sec-Fetch-Site", "cross-site")
	rec := httptest.NewRecorder()
	e.server.echo.ServeHTTP(rec, form)
	expectError(t, rec, http.StatusForbidden)

	legacy := httptest.NewRequest("DELETE", "/api/tasks/x", nil)
	legacy.Header.Set("Origin", "https://evil.example")
	rec = httptest.NewRecorder()
	e.server.echo.ServeHTTP(rec, legacy)
	expectError(t, rec, http.StatusForbidden)

	ws := httptest.NewRequest("GET", "/api/voice", nil)
	ws.Header.Set("Sec-Fetch-Site", "cross-site")
	if sameOrigin(ws) {
		t.Fatal("cross-site WebSocket handshake must be rejected")
	}
	ws.Header.Set("Sec-Fetch-Site", "same-origin")
	if !sameOrigin(ws) {
		t.Fatal("same-origin WebSocket handshake must be accepted")
	}

	// Same-origin requests still need a JSON body.
	form = httptest.NewRequest("POST", "/api/messages", strings.NewReader("content=hi"))
	form.Header.Set("Content-Type", "application/x-www-form-urlencoded")
	expectError(t, e.do(form), http.StatusBadRequest)
}

func TestTaskAPI(t *testing.T) {
	e := newTestEnv(t)

	expectError(t, e.json("POST", "/api/tasks", map[string]any{"title": " "}), http.StatusBadRequest)
	expectError(t, e.json("POST", "/api/tasks", map[string]any{"title": "x", "status": "later"}), http.StatusBadRequest)
	expectError(t, e.json("POST", "/api/tasks", map[string]any{"title": "x", "due": "tomorrow"}), http.StatusBadRequest)
	expectError(t, e.json("POST", "/api/tasks", map[string]any{"title": "x", "parentId": "nope"}), http.StatusBadRequest)

	rec := e.json("POST", "/api/tasks", map[string]any{"title": " Write report ", "due": "2026-12-24", "tags": []string{"work", " work", ""}, "reminders": []string{"1d"}})
	expect(t, rec, http.StatusCreated)
	task := decode[todo.Task](t, rec)
	if task.Title != "Write report" || len(task.Tags) != 1 || task.Status != "todo" {
		t.Fatalf("created task = %+v", task)
	}

	expect(t, e.json("GET", "/api/tasks/"+task.ID, nil), http.StatusOK)
	expectError(t, e.json("GET", "/api/tasks/missing", nil), http.StatusNotFound)

	rec = e.json("PUT", "/api/tasks/"+task.ID, map[string]any{"due": nil, "tags": nil, "flagged": true})
	expect(t, rec, http.StatusOK)
	updated := decode[todo.Task](t, rec)
	if updated.Due != "" || updated.Tags != nil || !updated.Flagged || updated.Title != "Write report" {
		t.Fatalf("null must clear fields and others stay: %+v", updated)
	}

	expectError(t, e.json("PUT", "/api/tasks/"+task.ID, map[string]any{"title": 42}), http.StatusBadRequest)
	expectError(t, e.json("PUT", "/api/tasks/"+task.ID, map[string]any{"bogus": 1}), http.StatusBadRequest)
	expectError(t, e.json("PUT", "/api/tasks/missing", map[string]any{"title": "x"}), http.StatusNotFound)

	rec = e.json("PUT", "/api/tasks/"+task.ID, map[string]any{"status": "done"})
	if done := decode[todo.Task](t, rec); done.DoneAtMS == nil {
		t.Fatalf("status done must set doneAtMs: %+v", done)
	}
	rec = e.json("PUT", "/api/tasks/"+task.ID, map[string]any{"status": "todo"})
	if reopened := decode[todo.Task](t, rec); reopened.DoneAtMS != nil {
		t.Fatalf("reopening must clear doneAtMs: %+v", reopened)
	}

	rec = e.json("POST", "/api/tasks/batch/update", map[string]any{"ids": []string{task.ID, "missing"}, "patch": map[string]any{"flagged": false}})
	expect(t, rec, http.StatusOK)
	batch := decode[struct {
		Updated []todo.Task `json:"updated"`
		Errors  []string    `json:"errors"`
	}](t, rec)
	if len(batch.Updated) != 1 || len(batch.Errors) != 1 {
		t.Fatalf("batch = %+v", batch)
	}
	expectError(t, e.json("POST", "/api/tasks/batch/delete", map[string]any{"ids": []string{}}), http.StatusBadRequest)

	expect(t, e.json("DELETE", "/api/tasks/"+task.ID, nil), http.StatusNoContent)
	expectError(t, e.json("DELETE", "/api/tasks/"+task.ID, nil), http.StatusNotFound)
}

func TestAreaAPI(t *testing.T) {
	e := newTestEnv(t)
	e.json("POST", "/api/tasks", map[string]any{"title": "t", "tags": []string{"side projects::web"}})

	expect(t, e.json("PUT", "/api/areas/side%20projects", map[string]any{"hue": 195}), http.StatusNoContent)
	expectError(t, e.json("PUT", "/api/areas/side%20projects", map[string]any{"hue": 400}), http.StatusBadRequest)
	expect(t, e.json("POST", "/api/tags/rename", map[string]any{"from": "side projects", "to": "code"}), http.StatusNoContent)
	expectError(t, e.json("POST", "/api/tags/rename", map[string]any{"from": "nope", "to": "x"}), http.StatusNotFound)

	expectError(t, e.json("POST", "/api/tags/delete", map[string]any{"tag": "nope"}), http.StatusNotFound)

	areas := decode[struct {
		Areas []todo.Area `json:"areas"`
	}](t, e.json("GET", "/api/areas", nil))
	if len(areas.Areas) != 1 || areas.Areas[0] != (todo.Area{Name: "code", Hue: 195}) {
		t.Fatalf("areas = %+v", areas)
	}
}

func TestBlockAndLinkValidation(t *testing.T) {
	e := newTestEnv(t)

	expectError(t, e.json("POST", "/api/blocks", map[string]any{"taskId": "missing", "startAtMs": 1000, "endAtMs": 2000}), http.StatusBadRequest)
	task := decode[todo.Task](t, e.json("POST", "/api/tasks", map[string]any{"title": "t"}))
	expectError(t, e.json("POST", "/api/blocks", map[string]any{"taskId": task.ID, "startAtMs": 2000, "endAtMs": 1000}), http.StatusBadRequest)
	block := decode[todo.Block](t, e.json("POST", "/api/blocks", map[string]any{"taskId": task.ID, "startAtMs": 1000, "endAtMs": 2000}))
	expectError(t, e.json("PUT", "/api/blocks/"+block.ID, map[string]any{"endAtMs": 500}), http.StatusBadRequest)
	expect(t, e.json("PUT", "/api/blocks/"+block.ID, map[string]any{"endAtMs": 3000}), http.StatusOK)
	expectError(t, e.json("GET", "/api/blocks?start=abc", nil), http.StatusBadRequest)

	expectError(t, e.json("POST", "/api/links", map[string]any{"url": "not a url"}), http.StatusBadRequest)
	link := decode[todo.Link](t, e.json("POST", "/api/links", map[string]any{"url": "https://go.dev", "title": "Go"}))
	expect(t, e.json("PUT", "/api/links/"+link.ID, map[string]any{"title": "Go site"}), http.StatusOK)
	expect(t, e.json("DELETE", "/api/links/"+link.ID, nil), http.StatusNoContent)

	fetched := make(chan string, 1)
	e.server.fetchTitle = func(_ context.Context, url string) (string, error) {
		fetched <- url
		return "The Go Blog", nil
	}
	events := make(chan todo.LinkEvent, 4)
	e.server.todoService.SetLinkListener(func(evt todo.LinkEvent) { events <- evt })
	untitled := decode[todo.Link](t, e.json("POST", "/api/links", map[string]any{"url": "https://go.dev/blog"}))
	if url := <-fetched; url != "https://go.dev/blog" {
		t.Fatalf("fetched %q", url)
	}
	for evt := range events {
		if evt.Action == "updated" {
			if evt.Link.ID != untitled.ID || evt.Link.Title != "The Go Blog" {
				t.Fatalf("update event = %+v", evt)
			}
			break
		}
	}
}

func TestUnknownRoutesAndSPA(t *testing.T) {
	e := newTestEnv(t)
	expectError(t, e.json("GET", "/api/nope", nil), http.StatusNotFound)
	expectError(t, e.json("POST", "/api/nope", nil), http.StatusNotFound)
	expectError(t, e.json("DELETE", "/api/image/jobs/..", nil), http.StatusNotFound)
	expectError(t, e.json("GET", "/api/image/result/x/0", nil), http.StatusNotFound)

	for _, p := range []string{"/", "/tasks", "/../../etc/passwd"} {
		rec := e.do(httptest.NewRequest("GET", p, nil))
		expect(t, rec, http.StatusOK)
		if !strings.Contains(rec.Body.String(), "<html") {
			t.Fatalf("%s did not serve the app shell", p)
		}
	}
}

func TestStopEndsEventStreams(t *testing.T) {
	e := newTestEnv(t)

	req := httptest.NewRequest("GET", "/api/events", nil).WithContext(e.server.ctx)
	done := make(chan struct{})
	go func() {
		e.server.echo.ServeHTTP(httptest.NewRecorder(), req)
		close(done)
	}()

	deadline := time.Now().Add(time.Second)
	for e.server.channel.clientCount() == 0 && time.Now().Before(deadline) {
		time.Sleep(5 * time.Millisecond)
	}
	e.server.Stop(context.Background())

	select {
	case <-done:
	case <-time.After(2 * time.Second):
		t.Fatal("SSE handler kept running after Stop")
	}
	if n := e.server.channel.clientCount(); n != 0 {
		t.Fatalf("%d SSE clients still registered", n)
	}
}

func (ch *WebChatChannel) clientCount() int {
	ch.mu.RLock()
	defer ch.mu.RUnlock()
	return len(ch.clients)
}

func TestHistoryPagingAndDismiss(t *testing.T) {
	e := newTestEnv(t)
	sessions := e.server.channel.sessions
	client := e.server.channel.registerClient("test")

	sessions.Post(WebSessionKey, session.SourceUser, "user", "hi", nil)
	sessions.Post(WebSessionKey, session.SourceReply, "assistant", "hello", nil)
	for _, c := range []string{"", "Pay the insurance", "Pay the insurance"} {
		sessions.Deliver(e.bus, WebSessionKey, "web", "default", session.SourceHeartbeat, c, nil)
	}
	if out, _ := e.bus.SubscribeOutbound(context.Background()); out.ID != 3 || out.Source != "heartbeat" {
		t.Fatalf("outbound = %+v", out)
	}
	for _, want := range []string{"user", "reply"} {
		if evt := <-client.events; evt.Source != want {
			t.Fatalf("SSE event = %+v, want %s", evt, want)
		}
	}
	evt := <-client.events
	data, _ := json.Marshal(evt)
	var wire map[string]any
	json.Unmarshal(data, &wire)
	if wire["type"] != "message" || wire["id"] != 3.0 || wire["source"] != "heartbeat" || wire["role"] != "assistant" || wire["ts"] == nil || wire["content"] != "Pay the insurance" {
		t.Fatalf("SSE message = %s", data)
	}

	page := decode[historyResponse](t, e.do(httptest.NewRequest("GET", "/api/history?limit=2", nil)))
	if len(page.Messages) != 2 || !page.HasMore || page.Messages[0].Content != "hello" || page.Messages[1].Source != "heartbeat" {
		t.Fatalf("first page = %+v", page)
	}
	page = decode[historyResponse](t, e.do(httptest.NewRequest("GET", "/api/history?limit=2&before=2", nil)))
	if len(page.Messages) != 1 || page.HasMore || page.Messages[0].Content != "hi" {
		t.Fatalf("second page = %+v", page)
	}
	for _, q := range []string{"limit=0", "limit=1000", "before=x", "before=-1"} {
		expectError(t, e.do(httptest.NewRequest("GET", "/api/history?"+q, nil)), http.StatusBadRequest)
	}

	expectError(t, e.json("POST", "/api/messages/1/dismiss", nil), http.StatusBadRequest)
	expectError(t, e.json("POST", "/api/messages/99/dismiss", nil), http.StatusNotFound)
	expectError(t, e.json("POST", "/api/messages/abc/dismiss", nil), http.StatusNotFound)
	expect(t, e.json("POST", "/api/messages/3/dismiss", nil), http.StatusNoContent)
	if evt := <-client.events; evt.Type != "dismissed" || evt.ID != 3 {
		t.Fatalf("SSE dismissed = %+v", evt)
	}
	page = decode[historyResponse](t, e.do(httptest.NewRequest("GET", "/api/history", nil)))
	if !page.Messages[2].Dismissed {
		t.Fatalf("dismissed not returned: %+v", page.Messages[2])
	}
}
