package webchat

import (
	"context"
	"errors"
	"io"
	"net/http"
	"strconv"
	"time"

	"localagent/pkg/config"
	"localagent/pkg/imagegen"
	"localagent/pkg/logger"

	"github.com/labstack/echo/v5"
)

// --- Handlers ---

func (s *Server) imageConfig() (config.ImageConfig, error) {
	cfg := s.channel.image
	if cfg.URL == "" {
		return cfg, httpError(http.StatusServiceUnavailable, "image service is not configured")
	}
	return cfg, nil
}

// proxyImageJSON calls the image service and decodes its JSON reply into v.
func (s *Server) proxyImageJSON(c *echo.Context, method, path string, v any) error {
	cfg, err := s.imageConfig()
	if err != nil {
		return err
	}
	ctx, cancel := context.WithTimeout(c.Request().Context(), 15*time.Second)
	defer cancel()
	if err := imagegen.GetJSON(ctx, cfg, method, path, v); err != nil {
		logger.Warn("image service %s %s: %v", method, path, err)
		return httpError(http.StatusBadGateway, "image service unavailable")
	}
	return nil
}

func (s *Server) handleImageModels(c *echo.Context) error {
	var health imagegen.Health
	if err := s.proxyImageJSON(c, "GET", "/health", &health); err != nil {
		return err
	}
	return c.JSON(http.StatusOK, map[string]any{
		"generate":     health.GenerateModels,
		"edit":         health.EditModels,
		"upscale":      health.UpscaleModels,
		"loaded_model": health.LoadedModel,
	})
}

func (s *Server) handleImageUnload(c *echo.Context) error {
	var result map[string]any
	if err := s.proxyImageJSON(c, "POST", "/unload", &result); err != nil {
		return err
	}
	return c.JSON(http.StatusOK, result)
}

func (s *Server) submitImageJob(c *echo.Context, job *imagegen.Job, sources [][]byte) error {
	if job.Model == "" {
		return httpError(http.StatusBadRequest, "model is required")
	}
	if job.Type != "upscale" && job.Prompt == "" {
		return httpError(http.StatusBadRequest, "prompt is required")
	}
	if job.Width < 0 || job.Height < 0 || job.Width > imagegen.MaxSide || job.Height > imagegen.MaxSide {
		return httpError(http.StatusBadRequest, "width and height must be between 0 and %d", imagegen.MaxSide)
	}
	if job.Type != "upscale" {
		job.Count = min(max(job.Count, 1), imagegen.MaxCount)
	}
	if err := s.imageJobs.Submit(job, sources); err != nil {
		if errors.Is(err, imagegen.ErrQueueFull) {
			return httpError(http.StatusServiceUnavailable, "%v", err)
		}
		return err
	}
	return c.JSON(http.StatusAccepted, map[string]string{"id": job.ID})
}

func (s *Server) handleImageGenerate(c *echo.Context) error {
	if _, err := s.imageConfig(); err != nil {
		return err
	}
	var req struct {
		Model          string   `json:"model"`
		Prompt         string   `json:"prompt"`
		NegativePrompt string   `json:"negative_prompt"`
		Width          int      `json:"width"`
		Height         int      `json:"height"`
		Seed           *int     `json:"seed"`
		Steps          *int     `json:"steps"`
		GuidanceScale  *float64 `json:"guidance_scale"`
		Count          int      `json:"count"`
	}
	if err := bindJSON(c, &req); err != nil {
		return err
	}
	return s.submitImageJob(c, &imagegen.Job{
		Type:           "generate",
		Model:          req.Model,
		Prompt:         req.Prompt,
		NegativePrompt: req.NegativePrompt,
		Width:          req.Width,
		Height:         req.Height,
		Seed:           req.Seed,
		Steps:          req.Steps,
		GuidanceScale:  req.GuidanceScale,
		Count:          req.Count,
	}, nil)
}

// readSourceImages reads the "images[]" files of a multipart request.
func readSourceImages(c *echo.Context) ([][]byte, error) {
	form, err := c.MultipartForm()
	if err != nil {
		return nil, httpError(http.StatusBadRequest, "multipart form required")
	}
	files := form.File["images[]"]
	if len(files) == 0 {
		return nil, httpError(http.StatusBadRequest, "at least one source image is required")
	}
	sources := make([][]byte, 0, len(files))
	for _, fh := range files {
		f, err := fh.Open()
		if err != nil {
			return nil, httpError(http.StatusBadRequest, "failed to read uploaded file")
		}
		data, err := io.ReadAll(f)
		f.Close()
		if err != nil {
			return nil, httpError(http.StatusBadRequest, "failed to read uploaded file")
		}
		sources = append(sources, data)
	}
	return sources, nil
}

// formInt parses an optional positive integer form field.
func formInt(c *echo.Context, name string) *int {
	if n, err := strconv.Atoi(c.FormValue(name)); err == nil && n > 0 {
		return &n
	}
	return nil
}

func (s *Server) handleImageEdit(c *echo.Context) error {
	if _, err := s.imageConfig(); err != nil {
		return err
	}
	sources, err := readSourceImages(c)
	if err != nil {
		return err
	}
	job := &imagegen.Job{
		Type:           "edit",
		Model:          c.FormValue("model"),
		Prompt:         c.FormValue("prompt"),
		NegativePrompt: c.FormValue("negative_prompt"),
		Steps:          formInt(c, "steps"),
		Count:          1,
	}
	if n := formInt(c, "count"); n != nil {
		job.Count = *n
	}
	if n, err := strconv.Atoi(c.FormValue("seed")); err == nil {
		job.Seed = &n
	}
	if g, err := strconv.ParseFloat(c.FormValue("guidance_scale"), 64); err == nil && g > 0 {
		job.GuidanceScale = &g
	}
	return s.submitImageJob(c, job, sources)
}

func (s *Server) handleImageUpscale(c *echo.Context) error {
	if _, err := s.imageConfig(); err != nil {
		return err
	}
	sources, err := readSourceImages(c)
	if err != nil {
		return err
	}
	return s.submitImageJob(c, &imagegen.Job{
		Type:  "upscale",
		Model: c.FormValue("model"),
		Scale: formInt(c, "scale"),
		Count: len(sources),
	}, sources)
}

func (s *Server) handleImageJobs(c *echo.Context) error {
	return c.JSON(http.StatusOK, map[string]any{"jobs": s.imageJobs.All()})
}

func (s *Server) handleImageJob(c *echo.Context) error {
	job, ok := s.imageJobs.Get(c.Param("id"))
	if !ok {
		return httpError(http.StatusNotFound, "image job not found")
	}
	return c.JSON(http.StatusOK, job)
}

func (s *Server) handleImageDelete(c *echo.Context) error {
	if !s.imageJobs.Delete(c.Param("id")) {
		return httpError(http.StatusNotFound, "image job not found")
	}
	return c.NoContent(http.StatusNoContent)
}

func (s *Server) handleImageResultDelete(c *echo.Context) error {
	index, err := strconv.Atoi(c.Param("index"))
	if err != nil {
		return httpError(http.StatusNotFound, "image not found")
	}
	remaining, ok := s.imageJobs.DeleteImage(c.Param("id"), index)
	if !ok {
		return httpError(http.StatusNotFound, "image not found")
	}
	return c.JSON(http.StatusOK, map[string]int{"image_count": remaining})
}

// serveJobImage serves result or source image index of a job, if it exists.
func (s *Server) serveJobImage(c *echo.Context, source bool) error {
	id := c.Param("id")
	job, ok := s.imageJobs.Get(id)
	index, err := strconv.Atoi(c.Param("index"))
	count, path := job.ImageCount, s.imageJobs.ImagePath
	if source {
		count, path = job.SourceImages, s.imageJobs.SourcePath
	}
	if !ok || err != nil || index < 0 || index >= count {
		return httpError(http.StatusNotFound, "image not found")
	}
	sandbox(c)
	return serveFile(c, path(id, index))
}

func (s *Server) handleImageResult(c *echo.Context) error {
	return s.serveJobImage(c, false)
}

func (s *Server) handleImageSource(c *echo.Context) error {
	return s.serveJobImage(c, true)
}
