package webchat

import (
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"

	"localagent/pkg/logger"
	"localagent/pkg/session"
	"localagent/pkg/todo"
	"localagent/pkg/tools"
	"localagent/pkg/utils"

	webpush "github.com/SherClockHolmes/webpush-go"
	"github.com/labstack/echo/v5"
)

// sseKeepAlive is how often an idle event stream sends a comment, so proxies
// and mobile browsers do not drop it.
const sseKeepAlive = 25 * time.Second

type sendMessageRequest struct {
	Content string   `json:"content"`
	Media   []string `json:"media"`
}

type uploadResponse struct {
	Name string `json:"name"`
	URL  string `json:"url"`
}

type historyResponse struct {
	Messages []*ChatMessage `json:"messages"`
	HasMore  bool           `json:"has_more"`
}

const (
	defaultHistoryLimit = 50
	maxHistoryLimit     = 200
)

func httpError(code int, format string, args ...any) error {
	return echo.NewHTTPError(code, fmt.Sprintf(format, args...))
}

// bindJSON decodes a JSON request body into v.
func bindJSON(c *echo.Context, v any) error {
	if err := json.NewDecoder(c.Request().Body).Decode(v); err != nil {
		var tooLarge *http.MaxBytesError
		if errors.As(err, &tooLarge) {
			return echo.ErrStatusRequestEntityTooLarge
		}
		return httpError(http.StatusBadRequest, "invalid JSON body: %v", err)
	}
	return nil
}

// todoError maps todo service errors to HTTP errors.
func todoError(err error) error {
	var inv *todo.InvalidError
	switch {
	case errors.As(err, &inv):
		return httpError(http.StatusBadRequest, "%s", inv.Msg)
	case errors.Is(err, todo.ErrNotFound):
		return httpError(http.StatusNotFound, "%v", err)
	default:
		return err
	}
}

// --- Chat ---

func (s *Server) handleSendMessage(c *echo.Context) error {
	var req sendMessageRequest
	if err := bindJSON(c, &req); err != nil {
		return err
	}
	if strings.TrimSpace(req.Content) == "" && len(req.Media) == 0 {
		return httpError(http.StatusBadRequest, "message needs content or media")
	}

	paths := make([]string, 0, len(req.Media))
	for _, name := range req.Media {
		path, ok := s.mediaPath(name)
		if !ok {
			return httpError(http.StatusBadRequest, "unknown media %q (upload it first)", name)
		}
		paths = append(paths, path)
	}

	msg := s.channel.HandleIncoming(req.Content, paths, nil)
	return c.JSON(http.StatusAccepted, chatMessage(msg))
}

// queryInt parses an optional non-negative integer query parameter.
func queryInt(c *echo.Context, name string, def int64) (int64, error) {
	v := c.QueryParam(name)
	if v == "" {
		return def, nil
	}
	n, err := strconv.ParseInt(v, 10, 64)
	if err != nil || n < 0 {
		return 0, httpError(http.StatusBadRequest, "%s must be a non-negative integer", name)
	}
	return n, nil
}

// handleHistory returns a page of the chat timeline: the newest messages, or
// those older than ?before=<id>, oldest first.
func (s *Server) handleHistory(c *echo.Context) error {
	before, err := queryInt(c, "before", 0)
	if err != nil {
		return err
	}
	limit, err := queryInt(c, "limit", defaultHistoryLimit)
	if err != nil {
		return err
	}
	if limit < 1 || limit > maxHistoryLimit {
		return httpError(http.StatusBadRequest, "limit must be between 1 and %d", maxHistoryLimit)
	}

	resp := historyResponse{Messages: []*ChatMessage{}}
	if s.channel.sessions == nil {
		return c.JSON(http.StatusOK, resp)
	}
	page, hasMore := s.channel.sessions.Page(WebSessionKey, before, int(limit))
	for _, m := range page {
		resp.Messages = append(resp.Messages, chatMessage(m))
	}
	resp.HasMore = hasMore
	return c.JSON(http.StatusOK, resp)
}

func (s *Server) handleDismiss(c *echo.Context) error {
	id, err := strconv.ParseInt(c.Param("id"), 10, 64)
	if err != nil || id <= 0 {
		return httpError(http.StatusNotFound, "message not found")
	}
	switch err := s.channel.Dismiss(id); {
	case errors.Is(err, session.ErrNotFound):
		return httpError(http.StatusNotFound, "message %d not found", id)
	case errors.Is(err, session.ErrNotDismissible):
		return httpError(http.StatusBadRequest, "%v", err)
	case err != nil:
		return err
	}
	return c.NoContent(http.StatusNoContent)
}

func (s *Server) handleSSE(c *echo.Context) error {
	clientID := utils.RandHex(16)
	client := s.channel.registerClient(clientID)
	defer s.channel.unregisterClient(clientID)

	w := c.Response()
	w.Header().Set("Content-Type", "text/event-stream")
	w.Header().Set("Cache-Control", "no-cache")
	w.Header().Set("X-Accel-Buffering", "no")
	w.WriteHeader(http.StatusOK)
	rc := http.NewResponseController(w)

	send := func(event OutgoingEvent) error {
		data, err := json.Marshal(event)
		if err != nil {
			logger.Error("webchat SSE marshal error: %v", err)
			return nil
		}
		if _, err := fmt.Fprintf(w, "data: %s\n\n", data); err != nil {
			return err
		}
		return rc.Flush()
	}

	processing := s.channel.processing.Load()
	if err := send(OutgoingEvent{Type: "status", Processing: &processing, ClientID: clientID}); err != nil {
		return nil
	}

	ping := time.NewTicker(sseKeepAlive)
	defer ping.Stop()
	ctx := c.Request().Context()
	for {
		select {
		case <-ctx.Done():
			return nil
		case <-ping.C:
			if _, err := io.WriteString(w, ": ping\n\n"); err != nil || rc.Flush() != nil {
				return nil
			}
		case event := <-client.events:
			if err := send(event); err != nil {
				return nil
			}
		}
	}
}

func (s *Server) handleActive(c *echo.Context) error {
	var req struct {
		ClientID string `json:"client_id"`
		Active   bool   `json:"active"`
	}
	if err := bindJSON(c, &req); err != nil {
		return err
	}
	if req.ClientID == "" {
		return httpError(http.StatusBadRequest, "client_id is required")
	}
	if !s.channel.setClientActive(req.ClientID, req.Active) {
		return httpError(http.StatusNotFound, "unknown client %s", req.ClientID)
	}
	return c.NoContent(http.StatusNoContent)
}

// --- Media ---

func (s *Server) handleUpload(c *echo.Context) error {
	file, err := c.FormFile("file")
	if err != nil {
		return httpError(http.StatusBadRequest, "multipart field \"file\" is required")
	}

	name, err := s.saveUpload(file)
	if err != nil {
		return fmt.Errorf("save upload: %w", err)
	}

	logger.Info("webchat file uploaded: %s", name)
	return c.JSON(http.StatusCreated, uploadResponse{Name: name, URL: mediaURL(name)})
}

func mediaURL(name string) string {
	return "/api/media/" + url.PathEscape(name)
}

func (s *Server) handleMedia(c *echo.Context) error {
	path, ok := s.mediaPath(c.Param("filename"))
	if !ok {
		return echo.ErrNotFound
	}
	sandbox(c)
	return serveFile(c, path)
}

// sandbox stops user-supplied files from running as pages in the app origin.
func sandbox(c *echo.Context) {
	h := c.Response().Header()
	h.Set("Content-Security-Policy", "default-src 'none'; img-src 'self'; media-src 'self'; style-src 'unsafe-inline'; sandbox")
	h.Set("X-Content-Type-Options", "nosniff")
}

func (s *Server) handleTranscribe(c *echo.Context) error {
	stt := s.channel.stt
	if stt.URL == "" {
		return httpError(http.StatusServiceUnavailable, "speech-to-text is not configured")
	}
	file, err := c.FormFile("file")
	if err != nil {
		return httpError(http.StatusBadRequest, "multipart field \"file\" is required")
	}

	if err := os.MkdirAll(s.mediaDir, 0700); err != nil {
		return err
	}
	tmp, err := os.CreateTemp(s.mediaDir, "transcribe-*"+filepath.Ext(safeFilename(file.Filename)))
	if err != nil {
		return err
	}
	defer os.Remove(tmp.Name())

	src, err := file.Open()
	if err != nil {
		tmp.Close()
		return err
	}
	_, err = io.Copy(tmp, src)
	src.Close()
	if cerr := tmp.Close(); err == nil {
		err = cerr
	}
	if err != nil {
		return err
	}

	text, err := tools.TranscribeAudio(c.Request().Context(), tmp.Name(), stt.URL, stt.ResolveAPIKey())
	if err != nil {
		logger.Error("transcription failed: %v", err)
		return httpError(http.StatusBadGateway, "transcription failed")
	}
	return c.JSON(http.StatusOK, map[string]string{"text": text})
}

// --- Push ---

func (s *Server) handleVAPIDPublicKey(c *echo.Context) error {
	if s.pushManager == nil {
		return httpError(http.StatusServiceUnavailable, "push notifications are not available")
	}
	return c.JSON(http.StatusOK, map[string]string{"key": s.pushManager.VAPIDPublicKey()})
}

func (s *Server) handlePushSubscribe(c *echo.Context) error {
	if s.pushManager == nil {
		return httpError(http.StatusServiceUnavailable, "push notifications are not available")
	}
	var sub webpush.Subscription
	if err := bindJSON(c, &sub); err != nil {
		return err
	}
	if u, err := url.Parse(sub.Endpoint); err != nil || u.Scheme != "https" || u.Host == "" {
		return httpError(http.StatusBadRequest, "endpoint must be an https URL")
	}
	if sub.Keys.P256dh == "" || sub.Keys.Auth == "" {
		return httpError(http.StatusBadRequest, "keys.p256dh and keys.auth are required")
	}
	if err := s.pushManager.AddSubscription(sub); err != nil {
		return fmt.Errorf("save push subscription: %w", err)
	}
	return c.NoContent(http.StatusNoContent)
}

// --- Tasks ---

type idsRequest struct {
	IDs   []string       `json:"ids"`
	Patch map[string]any `json:"patch"`
}

func bindIDs(c *echo.Context) (idsRequest, error) {
	var req idsRequest
	if err := bindJSON(c, &req); err != nil {
		return req, err
	}
	if len(req.IDs) == 0 {
		return req, httpError(http.StatusBadRequest, "ids must be a non-empty list")
	}
	return req, nil
}

func (s *Server) handleTaskList(c *echo.Context) error {
	tasks := s.todoService.ListTasks(c.QueryParam("status"), c.QueryParam("tag"))
	if tasks == nil {
		tasks = []todo.Task{}
	}
	return c.JSON(http.StatusOK, map[string]any{"tasks": tasks})
}

func (s *Server) handleTaskGet(c *echo.Context) error {
	task, err := s.todoService.GetTask(c.Param("id"))
	if err != nil {
		return todoError(err)
	}
	return c.JSON(http.StatusOK, task)
}

func (s *Server) handleTaskCreate(c *echo.Context) error {
	var task todo.Task
	if err := bindJSON(c, &task); err != nil {
		return err
	}
	created, err := s.todoService.AddTask(task)
	if err != nil {
		return todoError(err)
	}
	return c.JSON(http.StatusCreated, created)
}

func (s *Server) handleTaskUpdate(c *echo.Context) error {
	var patch map[string]any
	if err := bindJSON(c, &patch); err != nil {
		return err
	}
	task, err := s.todoService.UpdateTask(c.Param("id"), patch)
	if err != nil {
		return todoError(err)
	}
	return c.JSON(http.StatusOK, task)
}

func (s *Server) handleTaskDone(c *echo.Context) error {
	task, err := s.todoService.CompleteTask(c.Param("id"))
	if err != nil {
		return todoError(err)
	}
	return c.JSON(http.StatusOK, task)
}

func (s *Server) handleTaskDelete(c *echo.Context) error {
	if err := s.todoService.RemoveTask(c.Param("id")); err != nil {
		return todoError(err)
	}
	return c.NoContent(http.StatusNoContent)
}

func (s *Server) handleTaskBatchUpdate(c *echo.Context) error {
	req, err := bindIDs(c)
	if err != nil {
		return err
	}
	if len(req.Patch) == 0 {
		return httpError(http.StatusBadRequest, "patch must be a non-empty object")
	}
	updated, errs := s.todoService.BatchUpdate(req.IDs, req.Patch)
	return c.JSON(http.StatusOK, map[string]any{"updated": updated, "errors": errs})
}

func (s *Server) handleTaskBatchComplete(c *echo.Context) error {
	req, err := bindIDs(c)
	if err != nil {
		return err
	}
	completed, errs := s.todoService.BatchComplete(req.IDs)
	return c.JSON(http.StatusOK, map[string]any{"completed": completed, "errors": errs})
}

func (s *Server) handleTaskBatchDelete(c *echo.Context) error {
	req, err := bindIDs(c)
	if err != nil {
		return err
	}
	deleted, errs := s.todoService.BatchDelete(req.IDs)
	return c.JSON(http.StatusOK, map[string]any{"deleted": deleted, "errors": errs})
}

// --- Blocks ---

func queryMillis(c *echo.Context, name string) (int64, error) {
	v := c.QueryParam(name)
	if v == "" {
		return 0, nil
	}
	n, err := strconv.ParseInt(v, 10, 64)
	if err != nil || n < 0 {
		return 0, httpError(http.StatusBadRequest, "%s must be a millisecond timestamp", name)
	}
	return n, nil
}

func (s *Server) handleBlockList(c *echo.Context) error {
	start, err := queryMillis(c, "start")
	if err != nil {
		return err
	}
	end, err := queryMillis(c, "end")
	if err != nil {
		return err
	}
	blocks := s.todoService.ListBlocks(c.QueryParam("taskId"), start, end)
	if blocks == nil {
		blocks = []todo.Block{}
	}
	return c.JSON(http.StatusOK, map[string]any{"blocks": blocks})
}

func (s *Server) handleBlockCreate(c *echo.Context) error {
	var block todo.Block
	if err := bindJSON(c, &block); err != nil {
		return err
	}
	created, err := s.todoService.AddBlock(block)
	if err != nil {
		return todoError(err)
	}
	return c.JSON(http.StatusCreated, created)
}

func (s *Server) handleBlockUpdate(c *echo.Context) error {
	var patch map[string]any
	if err := bindJSON(c, &patch); err != nil {
		return err
	}
	block, err := s.todoService.UpdateBlock(c.Param("id"), patch)
	if err != nil {
		return todoError(err)
	}
	return c.JSON(http.StatusOK, block)
}

func (s *Server) handleBlockDelete(c *echo.Context) error {
	if err := s.todoService.RemoveBlock(c.Param("id")); err != nil {
		return todoError(err)
	}
	return c.NoContent(http.StatusNoContent)
}

// --- Links ---

func (s *Server) handleLinkList(c *echo.Context) error {
	links := s.todoService.ListLinks(c.QueryParam("tag"))
	if links == nil {
		links = []todo.Link{}
	}
	return c.JSON(http.StatusOK, map[string]any{"links": links})
}

func (s *Server) handleLinkCreate(c *echo.Context) error {
	var link todo.Link
	if err := bindJSON(c, &link); err != nil {
		return err
	}
	created, err := s.todoService.AddLink(link)
	if err != nil {
		return todoError(err)
	}
	if created.Title == "" {
		go s.fillLinkTitle(created.ID, created.URL)
	}
	return c.JSON(http.StatusCreated, created)
}

// fillLinkTitle titles a link the user saved without one; the "updated" link
// event refreshes open clients. Links the agent saves are not fetched, so a
// prompt cannot use this to reach hosts outside the egress whitelist.
func (s *Server) fillLinkTitle(id, rawURL string) {
	title, err := s.fetchTitle(s.ctx, rawURL)
	if err != nil {
		logger.Info("no title for link %s: %v", id, err)
		return
	}
	if title == "" {
		return
	}
	if err := s.todoService.FillLinkTitle(id, title); err != nil {
		logger.Warn("saving title of link %s: %v", id, err)
	}
}

func (s *Server) handleLinkUpdate(c *echo.Context) error {
	var patch map[string]any
	if err := bindJSON(c, &patch); err != nil {
		return err
	}
	link, err := s.todoService.UpdateLink(c.Param("id"), patch)
	if err != nil {
		return todoError(err)
	}
	return c.JSON(http.StatusOK, link)
}

func (s *Server) handleLinkDelete(c *echo.Context) error {
	if err := s.todoService.RemoveLink(c.Param("id")); err != nil {
		return todoError(err)
	}
	return c.NoContent(http.StatusNoContent)
}

// --- Areas and tags ---

func (s *Server) handleAreaList(c *echo.Context) error {
	areas := s.todoService.ListAreas()
	if areas == nil {
		areas = []todo.Area{}
	}
	return c.JSON(http.StatusOK, map[string]any{"areas": areas})
}

// handleAreaUpdate sets an area's color; a null hue restores the default.
func (s *Server) handleAreaUpdate(c *echo.Context) error {
	var body struct {
		Hue *int `json:"hue"`
	}
	if err := bindJSON(c, &body); err != nil {
		return err
	}
	if err := s.todoService.SetAreaHue(c.Param("name"), body.Hue); err != nil {
		return todoError(err)
	}
	return c.NoContent(http.StatusNoContent)
}

func (s *Server) handleTagRename(c *echo.Context) error {
	var body struct {
		From string `json:"from"`
		To   string `json:"to"`
	}
	if err := bindJSON(c, &body); err != nil {
		return err
	}
	if err := s.todoService.RenameTag(body.From, body.To); err != nil {
		return todoError(err)
	}
	return c.NoContent(http.StatusNoContent)
}

func (s *Server) handleTagDelete(c *echo.Context) error {
	var body struct {
		Tag string `json:"tag"`
	}
	if err := bindJSON(c, &body); err != nil {
		return err
	}
	if err := s.todoService.DeleteTag(body.Tag); err != nil {
		return todoError(err)
	}
	return c.NoContent(http.StatusNoContent)
}
