package tools

import (
	"context"
	"fmt"
	"strings"

	"localagent/pkg/news"
)

type NewsTool struct {
	maxItems int
}

func NewNewsTool(maxItems int) *NewsTool {
	if maxItems <= 0 {
		maxItems = 15
	}
	return &NewsTool{maxItems: maxItems}
}

func (t *NewsTool) Name() string {
	return "tech_news"
}

func (t *NewsTool) Description() string {
	return "Fetch latest tech news from Hacker News and Lobsters. Returns titles, URLs, scores, and comments. Use this to stay up to date with what's happening in the tech world."
}

func (t *NewsTool) Parameters() map[string]any {
	return map[string]any{
		"type": "object",
		"properties": map[string]any{
			"source": map[string]any{
				"type":        "string",
				"description": "News source to fetch from",
				"enum":        []string{"hackernews", "lobsters", "all"},
				"default":     "all",
			},
			"count": map[string]any{
				"type":        "integer",
				"description": "Number of stories per source (1-30)",
				"minimum":     1.0,
				"maximum":     30.0,
			},
		},
	}
}

func (t *NewsTool) DeclaredDomains() []string {
	return []string{"hn.algolia.com", "lobste.rs"}
}

func (t *NewsTool) Execute(ctx context.Context, args map[string]any) *ToolResult {
	source := "all"
	if s, ok := args["source"].(string); ok && s != "" {
		source = s
	}

	count := t.maxItems
	if c, ok := args["count"].(float64); ok && int(c) > 0 && int(c) <= 30 {
		count = int(c)
	}

	type feed struct {
		title string
		fetch func(context.Context, int) ([]news.Story, error)
	}
	hn := feed{"Hacker News (Front Page)", news.HackerNews}
	lobsters := feed{"Lobsters (Hottest)", news.Lobsters}
	var feeds []feed
	switch source {
	case "hackernews":
		feeds = []feed{hn}
	case "lobsters":
		feeds = []feed{lobsters}
	case "all":
		feeds = []feed{hn, lobsters}
	default:
		return ErrorResult(fmt.Sprintf("unknown source: %s (use hackernews, lobsters, or all)", source))
	}

	var sections, failures []string
	for _, f := range feeds {
		stories, err := f.fetch(ctx, count)
		if err != nil {
			failures = append(failures, fmt.Sprintf("%s: %v", f.title, err))
			continue
		}
		sections = append(sections, FormatStories(f.title, stories))
	}
	if len(sections) == 0 {
		return ErrorResult("failed to fetch news: " + strings.Join(failures, "; "))
	}
	return SilentResult(strings.Join(sections, "\n\n"))
}

// FormatStories renders a numbered list of stories under a heading, with the
// link and the discussion page of each.
func FormatStories(title string, stories []news.Story) string {
	lines := []string{"## " + title}
	for i, s := range stories {
		name := s.Title
		if len(s.Tags) > 0 {
			name += " [" + strings.Join(s.Tags, ", ") + "]"
		}
		lines = append(lines, fmt.Sprintf("%d. %s\n   %s\n   %d points | %d comments | %s",
			i+1, name, s.URL, s.Score, s.Comments, s.Discussion))
	}
	return strings.Join(lines, "\n")
}
