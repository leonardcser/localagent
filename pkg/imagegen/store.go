package imagegen

import (
	"bytes"
	"context"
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
)

// Job is one generate, edit or upscale request and its results. The Images
// page and the generate_image tool both create jobs, so every image lands in
// the same gallery.
type Job struct {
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
	MaxCount   = 4
	MaxSide    = 4096
	queueSize  = 16
	jobTimeout = 10 * time.Minute
)

var ErrQueueFull = errors.New("too many pending image jobs")

// ResultURL is where the web chat serves result image index of a job.
func ResultURL(id string, index int) string {
	return fmt.Sprintf("/api/image/result/%s/%d", id, index)
}

// Store persists jobs under baseDir/<id>/ and runs them one at a time
// against the image service. Jobs are only mutated under mu; readers get
// copies. The worker starts with the first submitted job.
type Store struct {
	mu       sync.Mutex
	jobs     map[string]*Job
	order    []string
	finished map[string]chan struct{}
	baseDir  string
	cfg      config.ImageConfig

	queue  chan string
	start  sync.Once
	ctx    context.Context
	cancel context.CancelFunc
	done   chan struct{}
}

func NewStore(baseDir string, cfg config.ImageConfig) *Store {
	ctx, cancel := context.WithCancel(context.Background())
	s := &Store{
		jobs:     make(map[string]*Job),
		finished: make(map[string]chan struct{}),
		baseDir:  baseDir,
		cfg:      cfg,
		queue:    make(chan string, queueSize),
		ctx:      ctx,
		cancel:   cancel,
		done:     make(chan struct{}),
	}
	s.load()
	return s
}

func (s *Store) run() {
	defer close(s.done)
	for {
		select {
		case <-s.ctx.Done():
			return
		case id := <-s.queue:
			s.process(id)
		}
	}
}

// Stop cancels the running job and waits for the worker to return.
func (s *Store) Stop() {
	s.cancel()
	started := true
	s.start.Do(func() { started = false })
	if started {
		<-s.done
	}
}

// Submit stores a new job with its source images and queues it.
func (s *Store) Submit(job *Job, sources [][]byte) error {
	s.start.Do(func() { go s.run() })
	job.ID = utils.RandHex(8)
	job.Status = "pending"
	job.SourceImages = len(sources)
	job.CreatedAt = time.Now()

	dir := s.jobDir(job.ID)
	if err := os.MkdirAll(dir, 0755); err != nil {
		return err
	}
	for i, data := range sources {
		if err := os.WriteFile(s.SourcePath(job.ID, i), data, 0644); err != nil {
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
		return ErrQueueFull
	}
	s.jobs[job.ID] = job
	s.order = append(s.order, job.ID)
	s.finished[job.ID] = make(chan struct{})
	s.saveLocked(job)
	return nil
}

// Wait blocks until the job is done or failed and returns it.
func (s *Store) Wait(ctx context.Context, id string) (Job, error) {
	s.mu.Lock()
	ch := s.finished[id]
	s.mu.Unlock()
	if ch != nil {
		select {
		case <-ch:
		case <-ctx.Done():
			return Job{}, ctx.Err()
		}
	}
	job, ok := s.Get(id)
	if !ok {
		return Job{}, fmt.Errorf("image job %s was deleted", id)
	}
	return job, nil
}

func (s *Store) Get(id string) (Job, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	job, ok := s.jobs[id]
	if !ok {
		return Job{}, false
	}
	return *job, true
}

func (s *Store) All() []Job {
	s.mu.Lock()
	defer s.mu.Unlock()
	result := make([]Job, 0, len(s.order))
	for _, id := range s.order {
		result = append(result, *s.jobs[id])
	}
	return result
}

func (s *Store) Delete(id string) bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.deleteLocked(id)
}

func (s *Store) deleteLocked(id string) bool {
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
func (s *Store) DeleteImage(id string, index int) (int, bool) {
	s.mu.Lock()
	defer s.mu.Unlock()
	job, ok := s.jobs[id]
	if !ok || index < 0 || index >= job.ImageCount {
		return 0, false
	}
	os.Remove(s.ImagePath(id, index))
	for i := index + 1; i < job.ImageCount; i++ {
		os.Rename(s.ImagePath(id, i), s.ImagePath(id, i-1))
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
func (s *Store) update(id string, fn func(*Job)) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if job, ok := s.jobs[id]; ok {
		fn(job)
		s.saveLocked(job)
	}
}

func (s *Store) fail(id string, format string, args ...any) {
	s.update(id, func(j *Job) {
		j.Status = "error"
		j.Error = fmt.Sprintf(format, args...)
	})
}

// finish wakes the waiters of a job that is done or failed.
func (s *Store) finish(id string) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if ch, ok := s.finished[id]; ok {
		close(ch)
		delete(s.finished, id)
	}
}

func (s *Store) process(id string) {
	defer s.finish(id)
	job, ok := s.Get(id)
	if !ok {
		return
	}
	s.update(id, func(j *Job) { j.Status = "generating" })

	ctx, cancel := context.WithTimeout(s.ctx, jobTimeout)
	defer cancel()

	gen, err := s.request(ctx, job)
	if err != nil {
		s.fail(id, "%v", err)
		return
	}
	images, err := gen.Decode()
	if err != nil {
		s.fail(id, "%v", err)
		return
	}

	s.update(id, func(j *Job) {
		for i, data := range images {
			if err := os.WriteFile(s.ImagePath(id, i), data, 0644); err != nil {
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

func (s *Store) request(ctx context.Context, job Job) (Response, error) {
	if job.Type == "generate" {
		return Generate(ctx, s.cfg, GenerateRequest{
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
	}

	var buf bytes.Buffer
	w := multipart.NewWriter(&buf)
	for i := range job.SourceImages {
		data, err := os.ReadFile(s.SourcePath(job.ID, i))
		if err != nil {
			return Response{}, fmt.Errorf("read source image %d: %w", i, err)
		}
		part, err := w.CreateFormFile("images", fmt.Sprintf("source_%d.png", i))
		if err != nil {
			return Response{}, err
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
	var out Response
	resp, err := Do(ctx, s.cfg, "POST", "/"+job.Type, w.FormDataContentType(), &buf)
	if err != nil {
		return out, err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		body, _ := io.ReadAll(io.LimitReader(resp.Body, 4096))
		return out, fmt.Errorf("image service returned %d: %s", resp.StatusCode, body)
	}
	if err := json.NewDecoder(resp.Body).Decode(&out); err != nil {
		return out, fmt.Errorf("invalid response from image service: %w", err)
	}
	return out, nil
}

func (s *Store) load() {
	entries, err := os.ReadDir(s.baseDir)
	if err != nil {
		return
	}

	var loaded []*Job
	for _, entry := range entries {
		if !entry.IsDir() {
			continue
		}
		data, err := os.ReadFile(filepath.Join(s.baseDir, entry.Name(), "job.json"))
		if err != nil {
			continue
		}
		var job Job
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

func (s *Store) jobDir(id string) string {
	return filepath.Join(s.baseDir, id)
}

func (s *Store) ImagePath(id string, index int) string {
	return filepath.Join(s.jobDir(id), fmt.Sprintf("%d.png", index))
}

func (s *Store) SourcePath(id string, index int) string {
	return filepath.Join(s.jobDir(id), fmt.Sprintf("source_%d.png", index))
}

func (s *Store) saveLocked(job *Job) {
	data, err := json.MarshalIndent(job, "", "  ")
	if err != nil {
		logger.Error("failed to marshal image job %s: %v", job.ID, err)
		return
	}
	if err := writeAtomic(filepath.Join(s.jobDir(job.ID), "job.json"), data); err != nil {
		logger.Error("failed to save image job %s: %v", job.ID, err)
	}
}

func writeAtomic(path string, data []byte) error {
	tmp, err := os.CreateTemp(filepath.Dir(path), filepath.Base(path)+".tmp-*")
	if err != nil {
		return err
	}
	defer os.Remove(tmp.Name())
	_, err = tmp.Write(data)
	if cerr := tmp.Close(); err == nil {
		err = cerr
	}
	if err != nil {
		return err
	}
	return os.Rename(tmp.Name(), path)
}
