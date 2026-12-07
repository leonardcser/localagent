package webchat

import (
	"context"
	"embed"
	"errors"
	"io/fs"
	"net"
	"net/http"
	"path/filepath"
	"strings"
	"time"

	"localagent/pkg/config"
	"localagent/pkg/imagegen"
	"localagent/pkg/linktitle"
	"localagent/pkg/logger"
	"localagent/pkg/todo"

	"github.com/labstack/echo/v5"
	"github.com/labstack/echo/v5/middleware"
)

//go:embed all:static
var staticFiles embed.FS

const maxBodyBytes = 32 << 20

type Server struct {
	echo        *echo.Echo
	httpServer  *http.Server
	channel     *WebChatChannel
	mediaDir    string
	imageJobs   *imagegen.Store
	pushManager *PushManager
	todoService *todo.TodoService
	// fetchTitle reads a page title for links saved without one.
	fetchTitle func(ctx context.Context, url string) (string, error)

	// ctx is the parent of every request context. Stop cancels it so that
	// long-lived streams (SSE, voice) end and shutdown does not hang on them.
	ctx    context.Context
	cancel context.CancelFunc
}

func NewServer(channel *WebChatChannel) *Server {
	webchatDir := filepath.Join(channel.dataDir, "webchat")

	pm, err := NewPushManager(webchatDir)
	if err != nil {
		logger.Warn("push notifications disabled: %v", err)
	}

	ctx, cancel := context.WithCancel(context.Background())
	s := &Server{
		echo:        echo.New(),
		channel:     channel,
		mediaDir:    config.MediaDir(channel.dataDir),
		imageJobs:   channel.images,
		pushManager: pm,
		todoService: channel.todoService,
		fetchTitle:  linktitle.Fetch,
		ctx:         ctx,
		cancel:      cancel,
	}

	e := s.echo
	e.HTTPErrorHandler = errorHandler
	e.Use(middleware.Recover())
	e.Use(middleware.Secure())
	e.Use(rejectCrossOrigin)
	e.Use(middleware.BodyLimit(maxBodyBytes))
	e.Use(middleware.GzipWithConfig(middleware.GzipConfig{
		Skipper: func(c *echo.Context) bool {
			p := c.Request().URL.Path
			return p == "/api/events" || p == "/api/voice" || p == "/api/tts"
		},
	}))
	s.setupRoutes()
	return s
}

func (s *Server) setupRoutes() {
	e := s.echo

	e.GET("/api/session", s.handleSession)
	e.GET("/api/session/signin", s.handleSessionSignIn)

	e.POST("/api/messages", s.handleSendMessage)
	e.GET("/api/history", s.handleHistory)
	e.POST("/api/messages/:id/dismiss", s.handleDismiss)
	e.GET("/api/events", s.handleSSE)
	e.POST("/api/active", s.handleActive)
	e.POST("/api/upload", s.handleUpload)
	e.GET("/api/media/:filename", s.handleMedia)
	e.POST("/api/transcribe", s.handleTranscribe)
	e.GET("/api/voice", s.handleVoice)
	e.POST("/api/tts", s.handleTTS)

	e.GET("/api/image/models", s.handleImageModels)
	e.POST("/api/image/unload", s.handleImageUnload)
	e.POST("/api/image/generate", s.handleImageGenerate)
	e.POST("/api/image/edit", s.handleImageEdit)
	e.POST("/api/image/upscale", s.handleImageUpscale)
	e.GET("/api/image/jobs", s.handleImageJobs)
	e.GET("/api/image/jobs/:id", s.handleImageJob)
	e.DELETE("/api/image/jobs/:id", s.handleImageDelete)
	e.GET("/api/image/result/:id/:index", s.handleImageResult)
	e.DELETE("/api/image/result/:id/:index", s.handleImageResultDelete)
	e.GET("/api/image/source/:id/:index", s.handleImageSource)

	e.GET("/api/push/vapid-public-key", s.handleVAPIDPublicKey)
	e.POST("/api/push/subscribe", s.handlePushSubscribe)

	e.GET("/api/tasks", s.handleTaskList)
	e.POST("/api/tasks", s.handleTaskCreate)
	e.GET("/api/tasks/:id", s.handleTaskGet)
	e.PUT("/api/tasks/:id", s.handleTaskUpdate)
	e.DELETE("/api/tasks/:id", s.handleTaskDelete)
	e.POST("/api/tasks/:id/done", s.handleTaskDone)
	e.POST("/api/tasks/batch/update", s.handleTaskBatchUpdate)
	e.POST("/api/tasks/batch/complete", s.handleTaskBatchComplete)
	e.POST("/api/tasks/batch/delete", s.handleTaskBatchDelete)

	e.GET("/api/blocks", s.handleBlockList)
	e.POST("/api/blocks", s.handleBlockCreate)
	e.PUT("/api/blocks/:id", s.handleBlockUpdate)
	e.DELETE("/api/blocks/:id", s.handleBlockDelete)

	e.GET("/api/areas", s.handleAreaList)
	e.PUT("/api/areas/:name", s.handleAreaUpdate)
	e.POST("/api/tags/rename", s.handleTagRename)
	e.POST("/api/tags/delete", s.handleTagDelete)

	e.GET("/api/links", s.handleLinkList)
	e.POST("/api/links", s.handleLinkCreate)
	e.PUT("/api/links/:id", s.handleLinkUpdate)
	e.DELETE("/api/links/:id", s.handleLinkDelete)

	e.Any("/api/*", func(*echo.Context) error { return echo.ErrNotFound })
	e.GET("/*", s.handleSPA)
}

// Start binds the listener synchronously, so address errors surface to the
// caller, then serves in the background until Stop.
func (s *Server) Start(addr string) error {
	ln, err := net.Listen("tcp", addr)
	if err != nil {
		return err
	}
	s.httpServer = &http.Server{
		Handler:           s.echo,
		ReadHeaderTimeout: 10 * time.Second,
		IdleTimeout:       2 * time.Minute,
		BaseContext:       func(net.Listener) context.Context { return s.ctx },
	}
	go func() {
		if err := s.httpServer.Serve(ln); err != nil && !errors.Is(err, http.ErrServerClosed) {
			logger.Error("webchat server error: %v", err)
		}
	}()
	return nil
}

// Stop ends streams, drains in-flight requests until ctx expires and stops
// the image worker.
func (s *Server) Stop(ctx context.Context) error {
	s.cancel()
	var err error
	if s.httpServer != nil {
		err = s.httpServer.Shutdown(ctx)
	}
	return err
}

var crossOrigin = http.NewCrossOriginProtection()

// sameOrigin reports whether a browser request comes from the app itself.
// It treats every request as state-changing, which is what WebSocket
// handshakes (plain GETs) need.
func sameOrigin(r *http.Request) bool {
	post := r.Clone(r.Context())
	post.Method = http.MethodPost
	return crossOrigin.Check(post) == nil
}

// rejectCrossOrigin blocks state-changing requests from other sites, so a page
// open in the same browser cannot drive the agent (CSRF).
func rejectCrossOrigin(next echo.HandlerFunc) echo.HandlerFunc {
	return func(c *echo.Context) error {
		if err := crossOrigin.Check(c.Request()); err != nil {
			return echo.NewHTTPError(http.StatusForbidden, "cross-origin request rejected")
		}
		return next(c)
	}
}

// errorHandler renders every error as {"error": "..."} with a matching status.
func errorHandler(c *echo.Context, err error) {
	if r, _ := echo.UnwrapResponse(c.Response()); r != nil && r.Committed {
		return
	}

	code := http.StatusInternalServerError
	msg := http.StatusText(code)
	var sc echo.HTTPStatusCoder
	if errors.As(err, &sc) && sc.StatusCode() != 0 {
		code = sc.StatusCode()
		msg = http.StatusText(code)
	}
	var he *echo.HTTPError
	if errors.As(err, &he) && he.Message != "" {
		msg = he.Message
	}
	if code >= http.StatusInternalServerError {
		req := c.Request()
		logger.Error("webchat %s %s: %v", req.Method, req.URL.Path, err)
	}

	if c.Request().Method == http.MethodHead {
		c.NoContent(code)
		return
	}
	c.JSON(code, map[string]string{"error": msg})
}

func (s *Server) handleSPA(c *echo.Context) error {
	path := strings.TrimPrefix(c.Request().URL.Path, "/")
	static, _ := fs.Sub(staticFiles, "static")

	if path != "" {
		if info, err := fs.Stat(static, path); err == nil && !info.IsDir() {
			if strings.HasPrefix(path, "_app/immutable/") {
				c.Response().Header().Set("Cache-Control", "public, max-age=31536000, immutable")
			}
			return echo.StaticDirectoryHandler(static, false)(c)
		}
	}

	index, err := fs.ReadFile(static, "index.html")
	if err != nil {
		return echo.ErrNotFound
	}
	c.Response().Header().Set("Cache-Control", "no-cache, no-store, must-revalidate")
	return c.HTMLBlob(http.StatusOK, index)
}
