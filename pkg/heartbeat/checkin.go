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

// recall is how far back the agent sees the messages it sent.
const recall = 48 * time.Hour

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

// sentMessage is a check-in message delivered to the user.
type sentMessage struct {
	At   time.Time `json:"at"`
	Text string    `json:"text"`
}

// sentLog keeps the check-in messages of the last day in a JSON file, so
// the agent knows what it already told the user, across restarts.
type sentLog struct {
	path string
	mu   sync.Mutex
	sent []sentMessage
}

func newSentLog(workspace string) *sentLog {
	l := &sentLog{path: filepath.Join(workspace, "state", "checkin.json")}
	if data, err := os.ReadFile(l.path); err == nil {
		json.Unmarshal(data, &l.sent)
	}
	return l
}

// recent returns the messages sent within recall of now, oldest first.
func (l *sentLog) recent(now time.Time) []sentMessage {
	l.mu.Lock()
	defer l.mu.Unlock()
	return slices.DeleteFunc(slices.Clone(l.sent), func(m sentMessage) bool { return now.Sub(m.At) > recall })
}

// add records a delivered message and drops the ones past recall.
func (l *sentLog) add(text string, now time.Time) error {
	l.mu.Lock()
	defer l.mu.Unlock()
	l.sent = append(slices.DeleteFunc(l.sent, func(m sentMessage) bool { return now.Sub(m.At) > recall }),
		sentMessage{At: now, Text: text})
	data, err := json.MarshalIndent(l.sent, "", "  ")
	if err != nil {
		return err
	}
	if err := os.MkdirAll(filepath.Dir(l.path), 0755); err != nil {
		return err
	}
	tmp := l.path + ".tmp"
	if err := os.WriteFile(tmp, data, 0644); err != nil {
		return err
	}
	return os.Rename(tmp, l.path)
}

// sentOn counts the messages sent on the calendar day of now.
func sentOn(sent []sentMessage, now time.Time) int {
	day := now.Format(time.DateOnly)
	n := 0
	for _, m := range sent {
		if m.At.Format(time.DateOnly) == day {
			n++
		}
	}
	return n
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

// checkInPrompt is the user turn of a check-in: the due tasks, the top
// stories, and what the agent already sent.
func checkInPrompt(s snapshot, sent []sentMessage, maxDaily int, now time.Time) string {
	var b strings.Builder
	tz, _ := now.Zone()
	fmt.Fprintf(&b, "Check-in at %s (%s).\n", now.Format("Monday 2006-01-02 15:04"), tz)
	if s.location != "" {
		fmt.Fprintf(&b, "%s\n", s.location)
	}
	fmt.Fprintf(&b, "Messages sent today: %d of %d.\n", sentOn(sent, now), maxDaily)

	b.WriteString("\n## Sent in the last 48 hours\n")
	if len(sent) == 0 {
		b.WriteString("Nothing.\n")
	}
	for _, m := range sent {
		fmt.Fprintf(&b, "- %s: %s\n", m.At.Format("Mon 15:04"), m.Text)
	}

	if len(s.tasks) > 0 {
		b.WriteString("\n## Tasks due\n")
		for _, t := range s.tasks {
			b.WriteString(taskLine(t, now))
		}
	}
	if len(s.stories) > 0 {
		b.WriteString("\n## Top stories\n")
		for _, st := range s.stories {
			fmt.Fprintf(&b, "- [%s] %s (%s, %d points, %d comments)\n  link: %s\n", st.ID, st.Title, st.Source, st.Score, st.Comments, st.URL)
			if st.Discussion != st.URL {
				fmt.Fprintf(&b, "  discussion: %s\n", st.Discussion)
			}
		}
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
