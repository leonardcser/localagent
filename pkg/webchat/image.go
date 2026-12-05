package webchat

import (
	"bytes"
	"context"
	"encoding/base64"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"mime/multipart"
	"net/http"
	"os"
	"path/filepath"
	"slices"
	"sort"
	"strconv"
	"sync"
	"time"

	"localagent/pkg/config"
	"localagent/pkg/logger"
	"localagent/pkg/utils"

	"github.com/labstack/echo/v5"
)

type ImageJob struct {
	ID             string    `json:"id"`
	Type           string    `json:"type"`
	Model          string    `json:"model"`
	Prompt         string    `json:"prompt"`
	NegativePrompt string    `json:"negative_prompt,omitempty"`
	Width          int       `json:"width"`
	Height         int       `json:"height"`
	Seed           *int      `json:"seed,omitempty"`
	Steps          *int      `json:"steps,omitempty"`
	GuidanceScale  *float64  `json:"guidance_scale,omitempty"`
	Scale          *int      `json:"scale,omitempty"`
	Count          int       `json:"count"`
	SourceImages   int       `json:"source_images,omitempty"`
	Status         string    `json:"status"`
	ImageCount     int       `json:"image_count"`
	Error          string    `json:"error,omitempty"`
	CreatedAt      time.Time `json:"created_at"`
}

const (
	maxImageCount   = 4
	maxImageSide    = 4096
	imageQueueSize  = 16
	imageJobTimeout = 10 * time.Minute
)

var errImageQueueFull = errors.New("too many pending image jobs")

// ImageJobStore persists image jobs under baseDir/<id>/ and runs them one at
// a time against the image service. Jobs are only mutated under mu; readers
// get copies.
type ImageJobStore struct {
	mu      sync.Mutex
	jobs    map[string]*ImageJob
	order   []string
	baseDir string

	queue  chan string
	ctx    context.Context
	cancel context.CancelFunc
	done   chan struct{}
}

func NewImageJobStore(baseDir string) *ImageJobStore {
	ctx, cancel := context.WithCancel(context.Background())
	s := &ImageJobStore{
		jobs:    make(map[string]*ImageJob),
		baseDir: baseDir,
		queue:   make(chan string, imageQueueSize),
		ctx:     ctx,
		cancel:  cancel,
		done:    make(chan struct{}),
	}
	s.load()
	return s
}

// Run processes queued jobs until Stop. cfg is the image service to call.
func (s *ImageJobStore) Run(cfg config.ImageConfig) {
	defer close(s.done)
	for {
		select {
		case <-s.ctx.Done():
			return
		case id := <-s.queue:
			s.process(id, cfg)
		}
	}
}

// Stop cancels the running job and waits for Run to return.
func (s *ImageJobStore) Stop() {
	s.cancel()
	<-s.done
}

// Submit stores a new job with its source images and queues it.
func (s *ImageJobStore) Submit(job *ImageJob, sources [][]byte) error {
	job.ID = utils.RandHex(8)
	job.Status = "pending"
	job.SourceImages = len(sources)
	job.CreatedAt = time.Now()

	dir := s.jobDir(job.ID)
	if err := os.MkdirAll(dir, 0755); err != nil {
		return err
	}
	for i, data := range sources {
		if err := os.WriteFile(s.sourcePath(job.ID, i), data, 0644); err != nil {
			os.RemoveAll(dir)
			return err
		}
	}

	s.mu.Lock()
	defer s.mu.Unlock()
	select {
	case s.queue <- job.ID:
	default:
		os.RemoveAll(dir)
		return errImageQueueFull
	}
	s.jobs[job.ID] = job
	s.order = append(s.order, job.ID)
	s.saveLocked(job)
	return nil
}

func (s *ImageJobStore) Get(id string) (ImageJob, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	job, ok := s.jobs[id]
	if !ok {
		return ImageJob{}, false
	}
	return *job, true
}

func (s *ImageJobStore) All() []ImageJob {
	s.mu.Lock()
	defer s.mu.Unlock()
	result := make([]ImageJob, 0, len(s.order))
	for _, id := range s.order {
		result = append(result, *s.jobs[id])
	}
	return result
}

func (s *ImageJobStore) Delete(id string) bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.deleteLocked(id)
}

func (s *ImageJobStore) deleteLocked(id string) bool {
	if _, ok := s.jobs[id]; !ok {
		return false
	}
	delete(s.jobs, id)
	s.order = slices.DeleteFunc(s.order, func(oid string) bool { return oid == id })
	os.RemoveAll(s.jobDir(id))
	return true
}

// DeleteImage removes one result image, shifting later ones down. It returns
// the remaining image count; the job is deleted with its last image.
func (s *ImageJobStore) DeleteImage(id string, index int) (int, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	job, ok := s.jobs[id]
	if !ok || index < 0 || index >= job.ImageCount {
		return 0, false
	}
	os.Remove(s.imagePath(id, index))
	for i := index + 1; i < job.ImageCount; i++ {
		os.Rename(s.imagePath(id, i), s.imagePath(id, i-1))
	}
	job.ImageCount--
	if job.ImageCount == 0 {
		s.deleteLocked(id)
	} else {
		s.saveLocked(job)
	}
	return job.ImageCount, true
}

// update applies fn to a job that still exists and persists it.
func (s *ImageJobStore) update(id string, fn func(*ImageJob)) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if job, ok := s.jobs[id]; ok {
		fn(job)
		s.saveLocked(job)
	}
}

func (s *ImageJobStore) fail(id string, format string, args ...any) {
	s.update(id, func(j *ImageJob) {
		j.Status = "error"
		j.Error = fmt.Sprintf(format, args...)
	})
}

func (s *ImageJobStore) process(id string, cfg config.ImageConfig) {
	job, ok := s.Get(id)
	if !ok {
		return
	}
	s.update(id, func(j *ImageJob) { j.Status = "generating" })

	ctx, cancel := context.WithTimeout(s.ctx, imageJobTimeout)
	defer cancel()

	resp, err := s.request(ctx, job, cfg)
	if err != nil {
		s.fail(id, "request failed: %v", err)
		return
	}
	defer resp.Body.Close()

	if resp.StatusCode != http.StatusOK {
		body, _ := io.ReadAll(io.LimitReader(resp.Body, 4096))
		s.fail(id, "image service returned %d: %s", resp.StatusCode, body)
		return
	}

	var gen remoteGenerateResponse
	if err := json.NewDecoder(resp.Body).Decode(&gen); err != nil {
		s.fail(id, "invalid response: %v", err)
		return
	}

	var images [][]byte
	for _, b64 := range gen.Images {
		data, err := base64.StdEncoding.DecodeString(b64)
		if err != nil {
			logger.Warn("image decode error for job %s: %v", id, err)
			continue
		}
		images = append(images, data)
	}

	s.update(id, func(j *ImageJob) {
		for i, data := range images {
			if err := os.WriteFile(s.imagePath(id, i), data, 0644); err != nil {
				logger.Error("failed to save image %s/%d: %v", id, i, err)
				images = images[:i]
				break
			}
		}
		j.ImageCount = len(images)
		if gen.Width > 0 && gen.Height > 0 {
			j.Width, j.Height = gen.Width, gen.Height
		}
		j.Status = "done"
	})
}

func (s *ImageJobStore) request(ctx context.Context, job ImageJob, cfg config.ImageConfig) (*http.Response, error) {
	if job.Type == "generate" {
		body, err := json.Marshal(remoteGenerateRequest{
			Model:          job.Model,
			Prompt:         job.Prompt,
			NegativePrompt: job.NegativePrompt,
			Width:          job.Width,
			Height:         job.Height,
			Seed:           job.Seed,
			Steps:          job.Steps,
			GuidanceScale:  job.GuidanceScale,
			Count:          job.Count,
		})
		if err != nil {
			return nil, err
		}
		return imageRequest(ctx, cfg, "POST", "/generate", "application/json", bytes.NewReader(body))
	}

	var buf bytes.Buffer
	w := multipart.NewWriter(&buf)
	for i := range job.SourceImages {
		data, err := os.ReadFile(s.sourcePath(job.ID, i))
		if err != nil {
			return nil, fmt.Errorf("read source image %d: %w", i, err)
		}
		part, err := w.CreateFormFile("images", fmt.Sprintf("source_%d.png", i))
		if err != nil {
			return nil, err
		}
		part.Write(data)
	}
	w.WriteField("model", job.Model)
	switch job.Type {
	case "edit":
		w.WriteField("prompt", job.Prompt)
		if job.NegativePrompt != "" {
			w.WriteField("negative_prompt", job.NegativePrompt)
		}
		if job.Seed != nil {
			w.WriteField("seed", strconv.Itoa(*job.Seed))
		}
		if job.Steps != nil {
			w.WriteField("steps", strconv.Itoa(*job.Steps))
		}
		if job.GuidanceScale != nil {
			w.WriteField("guidance_scale", strconv.FormatFloat(*job.GuidanceScale, 'f', -1, 64))
		}
		w.WriteField("count", strconv.Itoa(job.Count))
	case "upscale":
		if job.Scale != nil {
			w.WriteField("scale", strconv.Itoa(*job.Scale))
		}
	}
	w.Close()
	return imageRequest(ctx, cfg, "POST", "/"+job.Type, w.FormDataContentType(), &buf)
}

func (s *ImageJobStore) load() {
	entries, err := os.ReadDir(s.baseDir)
	if err != nil {
		return
	}

	var loaded []*ImageJob
	for _, entry := range entries {
		if !entry.IsDir() {
			continue
		}
		data, err := os.ReadFile(filepath.Join(s.baseDir, entry.Name(), "job.json"))
		if err != nil {
			continue
		}
		var job ImageJob
		if err := json.Unmarshal(data, &job); err != nil || job.ID != entry.Name() {
			continue
		}
		loaded = append(loaded, &job)
	}
	sort.Slice(loaded, func(i, j int) bool { return loaded[i].CreatedAt.Before(loaded[j].CreatedAt) })

	for _, job := range loaded {
		if job.Status == "generating" || job.Status == "pending" {
			job.Status = "error"
			job.Error = "interrupted by restart"
			s.saveLocked(job)
		}
		s.jobs[job.ID] = job
		s.order = append(s.order, job.ID)
	}
	if len(loaded) > 0 {
		logger.Info("loaded %d image jobs from disk", len(loaded))
	}
}

func (s *ImageJobStore) jobDir(id string) string {
	return filepath.Join(s.baseDir, id)
}

func (s *ImageJobStore) imagePath(id string, index int) string {
	return filepath.Join(s.jobDir(id), fmt.Sprintf("%d.png", index))
}

func (s *ImageJobStore) sourcePath(id string, index int) string {
	return filepath.Join(s.jobDir(id), fmt.Sprintf("source_%d.png", index))
}

func (s *ImageJobStore) saveLocked(job *ImageJob) {
	data, err := json.MarshalIndent(job, "", "  ")
	if err != nil {
		logger.Error("failed to marshal image job %s: %v", job.ID, err)
		return
	}
	if err := atomicWrite(filepath.Join(s.jobDir(job.ID), "job.json"), data); err != nil {
		logger.Error("failed to save image job %s: %v", job.ID, err)
	}
}

type remoteGenerateRequest struct {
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

type remoteHealthResponse struct {
	LoadedModel    *string  `json:"loaded_model"`
	GenerateModels []string `json:"generate_models"`
	EditModels     []string `json:"edit_models"`
	UpscaleModels  []string `json:"upscale_models"`
}

type remoteGenerateResponse struct {
	Images []string `json:"images"`
	Width  int      `json:"width"`
	Height int      `json:"height"`
}

func imageRequest(ctx context.Context, cfg config.ImageConfig, method, path, contentType string, body io.Reader) (*http.Response, error) {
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
	resp, err := imageRequest(ctx, cfg, method, path, "", nil)
	if err != nil {
		return httpError(http.StatusBadGateway, "image service unreachable")
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK || json.NewDecoder(resp.Body).Decode(v) != nil {
		return httpError(http.StatusBadGateway, "invalid response from image service")
	}
	return nil
}

func (s *Server) handleImageModels(c *echo.Context) error {
	var health remoteHealthResponse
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

func (s *Server) submitImageJob(c *echo.Context, job *ImageJob, sources [][]byte) error {
	if job.Model == "" {
		return httpError(http.StatusBadRequest, "model is required")
	}
	if job.Type != "upscale" && job.Prompt == "" {
		return httpError(http.StatusBadRequest, "prompt is required")
	}
	if job.Width < 0 || job.Height < 0 || job.Width > maxImageSide || job.Height > maxImageSide {
		return httpError(http.StatusBadRequest, "width and height must be between 0 and %d", maxImageSide)
	}
	if job.Type != "upscale" {
		job.Count = min(max(job.Count, 1), maxImageCount)
	}
	if err := s.imageJobs.Submit(job, sources); err != nil {
		if errors.Is(err, errImageQueueFull) {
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
	return s.submitImageJob(c, &ImageJob{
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
	job := &ImageJob{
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
	return s.submitImageJob(c, &ImageJob{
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
	count, path := job.ImageCount, s.imageJobs.imagePath
	if source {
		count, path = job.SourceImages, s.imageJobs.sourcePath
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
