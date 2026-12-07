package tools

import (
	"context"
	"fmt"
	"strings"
	"time"

	"localagent/pkg/news"
)

type AIPapersTool struct {
	maxItems int
}

func NewAIPapersTool(maxItems int) *AIPapersTool {
	if maxItems <= 0 {
		maxItems = 15
	}
	return &AIPapersTool{maxItems: maxItems}
}

func (t *AIPapersTool) Name() string {
	return "ai_papers"
}

func (t *AIPapersTool) Description() string {
	return "Fetch trending AI and machine learning research papers from Hugging Face. Returns titles, links, and upvotes. Use this to stay up to date with the latest AI/ML research."
}

func (t *AIPapersTool) Parameters() map[string]any {
	return map[string]any{
		"type": "object",
		"properties": map[string]any{
			"period": map[string]any{
				"type":        "string",
				"description": "Time period for trending papers: daily (today's papers), weekly (current week, e.g. 2026-W08), or monthly (current month, e.g. 2026-02)",
				"enum":        []string{"daily", "weekly", "monthly"},
				"default":     "daily",
			},
			"count": map[string]any{
				"type":        "integer",
				"description": "Number of papers to fetch (1-50)",
				"minimum":     1.0,
				"maximum":     50.0,
			},
		},
	}
}

func (t *AIPapersTool) DeclaredDomains() []string {
	return []string{"huggingface.co"}
}

func (t *AIPapersTool) Execute(ctx context.Context, args map[string]any) *ToolResult {
	period := "daily"
	if p, ok := args["period"].(string); ok && p != "" {
		period = p
	}

	count := t.maxItems
	if c, ok := args["count"].(float64); ok && int(c) > 0 && int(c) <= 50 {
		count = int(c)
	}

	path, err := news.PapersPath(period, time.Now())
	if err != nil {
		return ErrorResult(err.Error())
	}
	papers, err := news.Papers(ctx, path, count)
	if err != nil {
		return ErrorResult(fmt.Sprintf("failed to fetch %s papers: %v", period, err))
	}

	lines := []string{fmt.Sprintf("## Hugging Face %s%s Papers", strings.ToUpper(period[:1]), period[1:])}
	for i, p := range papers {
		lines = append(lines, fmt.Sprintf("%d. %s\n   %s\n   %d upvotes | %d comments", i+1, p.Title, p.URL, p.Score, p.Comments))
	}
	return SilentResult(strings.Join(lines, "\n"))
}
