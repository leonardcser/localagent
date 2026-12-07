package heartbeat

import (
	"context"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"sync"
	"time"

	"localagent/pkg/news"
	"localagent/pkg/prompts"
	"localagent/pkg/todo"
)

// storyMemory is how long a presented story stays known, so it is not
// presented again when it climbs back onto a front page.
const storyMemory = 72 * time.Hour

// Sources provide what a check-in looks at. Any of them may be nil.
type Sources struct {
	// Tasks returns the open tasks due today or earlier.
	Tasks func() []todo.Task
	// Stories returns the current top stories.
	Stories func(ctx context.Context) ([]news.Story, error)
	// Location describes where the user is.
	Location func(ctx context.Context) (string, error)
}

// snapshot is the state of the world at one check-in.
type snapshot struct {
	tasks    []todo.Task
	stories  []news.Story
	location string
}

// delta is what a snapshot holds that no earlier check-in today presented.
type delta struct {
	tasks   []todo.Task
	stories []news.Story
}

func (d delta) empty() bool { return len(d.tasks) == 0 && len(d.stories) == 0 }

// sentMessage is a check-in message delivered to the user.
type sentMessage struct {
	At   time.Time `json:"at"`
	Text string    `json:"text"`
}

// memory is what check-ins remember across runs and restarts.
type memory struct {
	// Day is the local date Sent and Tasks belong to.
	Day string `json:"day"`
	// Sent lists today's messages, oldest first.
	Sent []sentMessage `json:"sent"`
	// Tasks maps the ID of each task presented today to its fingerprint.
	Tasks map[string]string `json:"tasks"`
	// Stories maps the ID of each presented story to when it was presented.
	Stories map[string]time.Time `json:"stories"`
}

// memoryStore keeps the check-in memory in a JSON file.
type memoryStore struct {
	path string
	mu   sync.Mutex
	mem  memory
}

func newMemoryStore(workspace string) *memoryStore {
	ms := &memoryStore{path: filepath.Join(workspace, "state", "checkin.json")}
	if data, err := os.ReadFile(ms.path); err == nil {
		json.Unmarshal(data, &ms.mem)
	}
	return ms
}

// today returns the memory rolled over to the date of now: a new day starts
// with no sent messages and no presented tasks, and old stories are dropped.
// Must be called with mu held.
func (ms *memoryStore) today(now time.Time) *memory {
	m := &ms.mem
	if day := now.Format(time.DateOnly); m.Day != day {
		m.Day, m.Sent, m.Tasks = day, nil, nil
	}
	if m.Tasks == nil {
		m.Tasks = map[string]string{}
	}
	if m.Stories == nil {
		m.Stories = map[string]time.Time{}
	}
	for id, at := range m.Stories {
		if now.Sub(at) > storyMemory {
			delete(m.Stories, id)
		}
	}
	return m
}

func (ms *memoryStore) save() error {
	data, err := json.MarshalIndent(ms.mem, "", "  ")
	if err != nil {
		return err
	}
	if err := os.MkdirAll(filepath.Dir(ms.path), 0755); err != nil {
		return err
	}
	tmp := ms.path + ".tmp"
	if err := os.WriteFile(tmp, data, 0644); err != nil {
		return err
	}
	return os.Rename(tmp, ms.path)
}

// sentToday returns today's messages.
func (ms *memoryStore) sentToday(now time.Time) []sentMessage {
	ms.mu.Lock()
	defer ms.mu.Unlock()
	return slices.Clone(ms.today(now).Sent)
}

// diff returns what s holds that was not presented yet today.
func (ms *memoryStore) diff(s snapshot, now time.Time) delta {
	ms.mu.Lock()
	defer ms.mu.Unlock()
	m := ms.today(now)
	var d delta
	for _, t := range s.tasks {
		if m.Tasks[t.ID] != fingerprint(t) {
			d.tasks = append(d.tasks, t)
		}
	}
	for _, st := range s.stories {
		if _, seen := m.Stories[st.ID]; !seen {
			d.stories = append(d.stories, st)
		}
	}
	return d
}

// presented records that the model saw d, whatever it decided.
func (ms *memoryStore) presented(d delta, now time.Time) error {
	ms.mu.Lock()
	defer ms.mu.Unlock()
	m := ms.today(now)
	for _, t := range d.tasks {
		m.Tasks[t.ID] = fingerprint(t)
	}
	for _, st := range d.stories {
		m.Stories[st.ID] = now
	}
	return ms.save()
}

// recordSent adds a delivered message to today's list.
func (ms *memoryStore) recordSent(text string, now time.Time) error {
	ms.mu.Lock()
	defer ms.mu.Unlock()
	m := ms.today(now)
	m.Sent = append(m.Sent, sentMessage{At: now, Text: text})
	return ms.save()
}

// fingerprint changes when a task changes in a way worth a new look.
func fingerprint(t todo.Task) string {
	return strings.Join([]string{t.Title, t.Due, t.Status, fmt.Sprint(t.Flagged)}, "|")
}

// gather reads all sources. A failing source is reported and left out.
func (src Sources) gather(ctx context.Context, logf func(string, ...any)) snapshot {
	var s snapshot
	if src.Tasks != nil {
		s.tasks = src.Tasks()
	}
	if src.Stories != nil {
		stories, err := src.Stories(ctx)
		if err != nil {
			logf("Stories unavailable: %v", err)
		}
		s.stories = stories
	}
	if src.Location != nil {
		loc, err := src.Location(ctx)
		if err != nil {
			logf("Location unavailable: %v", err)
		}
		s.location = loc
	}
	return s
}

// TopStories fetches the front pages a check-in looks at. It returns what it
// could fetch and an error only when every source failed.
func TopStories(ctx context.Context) ([]news.Story, error) {
	papers := func(ctx context.Context, n int) ([]news.Story, error) {
		path, _ := news.PapersPath("daily", time.Now())
		return news.Papers(ctx, path, n)
	}
	feeds := []struct {
		n     int
		fetch func(context.Context, int) ([]news.Story, error)
	}{{10, news.HackerNews}, {5, news.Lobsters}, {5, papers}}

	results := make([][]news.Story, len(feeds))
	errs := make([]error, len(feeds))
	var wg sync.WaitGroup
	for i, f := range feeds {
		wg.Go(func() { results[i], errs[i] = f.fetch(ctx, f.n) })
	}
	wg.Wait()

	var stories []news.Story
	var failures []string
	for i := range feeds {
		stories = append(stories, results[i]...)
		if errs[i] != nil {
			failures = append(failures, errs[i].Error())
		}
	}
	if len(stories) == 0 && len(failures) > 0 {
		return nil, fmt.Errorf("%s", strings.Join(failures, "; "))
	}
	return stories, nil
}

// checkInPrompt is the user turn of a check-in: what is new, what is still
// open, what was already said today, and the budget.
func checkInPrompt(s snapshot, d delta, sent []sentMessage, maxDaily int, now time.Time) string {
	var b strings.Builder
	tz, _ := now.Zone()
	fmt.Fprintf(&b, "Check-in at %s (%s).\n", now.Format("Monday 2006-01-02 15:04"), tz)
	if s.location != "" {
		fmt.Fprintf(&b, "%s\n", s.location)
	}
	fmt.Fprintf(&b, "Messages sent today: %d of %d.\n", len(sent), maxDaily)

	b.WriteString("\n## New since the last check-in\n")
	if len(d.tasks) > 0 {
		b.WriteString("\nTasks due:\n")
		for _, t := range d.tasks {
			b.WriteString(taskLine(t, now))
		}
	}
	if len(d.stories) > 0 {
		b.WriteString("\nStories:\n")
		for _, st := range d.stories {
			fmt.Fprintf(&b, "- [%s] %s (%s, %d points, %d comments)\n  link: %s\n", st.ID, st.Title, st.Source, st.Score, st.Comments, st.URL)
			if st.Discussion != st.URL {
				fmt.Fprintf(&b, "  discussion: %s\n", st.Discussion)
			}
		}
	}

	var known []todo.Task
	for _, t := range s.tasks {
		if !slices.ContainsFunc(d.tasks, func(n todo.Task) bool { return n.ID == t.ID }) {
			known = append(known, t)
		}
	}
	if len(known) > 0 {
		b.WriteString("\n## Still due, already presented today\n")
		for _, t := range known {
			b.WriteString(taskLine(t, now))
		}
	}

	b.WriteString("\n## Sent today\n")
	if len(sent) == 0 {
		b.WriteString("Nothing yet.\n")
	}
	for _, m := range sent {
		fmt.Fprintf(&b, "- %s: %s\n", m.At.Format("15:04"), m.Text)
	}

	b.WriteString("\n" + strings.TrimSpace(prompts.CheckIn))
	return b.String()
}

func taskLine(t todo.Task, now time.Time) string {
	when := "due today"
	if date, _, _ := strings.Cut(t.Due, "T"); date < now.Format(time.DateOnly) {
		when = "overdue since " + date
	}
	flag := ""
	if t.Flagged {
		flag = ", flagged"
	}
	return fmt.Sprintf("- %s (%s%s)\n", t.Title, when, flag)
}
