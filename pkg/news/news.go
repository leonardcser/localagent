// Package news fetches stories from Hacker News, Lobsters and the Hugging
// Face papers page as structured items, so tools can format them for the
// model and check-ins can tell which ones are new.
package news

import (
	"bytes"
	"cmp"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"strings"
	"time"

	"golang.org/x/net/html"
)

// Story is one item from a news source.
type Story struct {
	// ID is unique across sources, e.g. "hn:41234567".
	ID     string
	Source string
	Title  string
	// URL is the linked article, or the discussion page for text posts.
	URL string
	// Discussion is the comment page on the source site.
	Discussion string
	Score      int
	Comments   int
	Tags       []string
}

// Domains lists the hosts the fetchers contact.
var Domains = []string{"hn.algolia.com", "lobste.rs", "huggingface.co"}

var client = &http.Client{Timeout: 15 * time.Second}

func get(ctx context.Context, url string) ([]byte, error) {
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, url, nil)
	if err != nil {
		return nil, err
	}
	resp, err := client.Do(req)
	if err != nil {
		return nil, err
	}
	defer resp.Body.Close()
	if resp.StatusCode != http.StatusOK {
		return nil, fmt.Errorf("%s returned status %d", url, resp.StatusCode)
	}
	return io.ReadAll(resp.Body)
}

// HackerNews returns up to n stories from the front page.
func HackerNews(ctx context.Context, n int) ([]Story, error) {
	body, err := get(ctx, fmt.Sprintf("https://hn.algolia.com/api/v1/search?tags=front_page&hitsPerPage=%d", n))
	if err != nil {
		return nil, err
	}
	var data struct {
		Hits []struct {
			Title    string `json:"title"`
			URL      string `json:"url"`
			Points   int    `json:"points"`
			Comments int    `json:"num_comments"`
			ObjectID string `json:"objectID"`
		} `json:"hits"`
	}
	if err := json.Unmarshal(body, &data); err != nil {
		return nil, fmt.Errorf("parse Hacker News: %w", err)
	}
	stories := make([]Story, 0, min(n, len(data.Hits)))
	for _, h := range data.Hits[:min(n, len(data.Hits))] {
		discussion := "https://news.ycombinator.com/item?id=" + h.ObjectID
		stories = append(stories, Story{
			ID:         "hn:" + h.ObjectID,
			Source:     "Hacker News",
			Title:      h.Title,
			URL:        cmp.Or(h.URL, discussion),
			Discussion: discussion,
			Score:      h.Points,
			Comments:   h.Comments,
		})
	}
	return stories, nil
}

// Lobsters returns up to n of the hottest stories.
func Lobsters(ctx context.Context, n int) ([]Story, error) {
	body, err := get(ctx, "https://lobste.rs/hottest.json")
	if err != nil {
		return nil, err
	}
	var data []struct {
		ShortID      string   `json:"short_id"`
		Title        string   `json:"title"`
		URL          string   `json:"url"`
		Score        int      `json:"score"`
		CommentCount int      `json:"comment_count"`
		Tags         []string `json:"tags"`
		ShortIDURL   string   `json:"short_id_url"`
	}
	if err := json.Unmarshal(body, &data); err != nil {
		return nil, fmt.Errorf("parse Lobsters: %w", err)
	}
	stories := make([]Story, 0, min(n, len(data)))
	for _, s := range data[:min(n, len(data))] {
		stories = append(stories, Story{
			ID:         "lobsters:" + s.ShortID,
			Source:     "Lobsters",
			Title:      s.Title,
			URL:        cmp.Or(s.URL, s.ShortIDURL),
			Discussion: s.ShortIDURL,
			Score:      s.Score,
			Comments:   s.CommentCount,
			Tags:       s.Tags,
		})
	}
	return stories, nil
}

// PapersPath is the Hugging Face page of trending papers for a period:
// "daily", "weekly" or "monthly".
func PapersPath(period string, now time.Time) (string, error) {
	switch period {
	case "daily":
		return fmt.Sprintf("/papers/date/%s", now.Format("2006-01-02")), nil
	case "weekly":
		year, week := now.ISOWeek()
		return fmt.Sprintf("/papers/week/%d-W%02d", year, week), nil
	case "monthly":
		return fmt.Sprintf("/papers/month/%s", now.Format("2006-01")), nil
	}
	return "", fmt.Errorf("unknown period: %s (use daily, weekly, or monthly)", period)
}

// Papers returns up to n trending papers from a Hugging Face papers page.
func Papers(ctx context.Context, path string, n int) ([]Story, error) {
	body, err := get(ctx, "https://huggingface.co"+path)
	if err != nil {
		return nil, err
	}
	entries, err := parsePapers(bytes.NewReader(body))
	if err != nil {
		return nil, err
	}
	if len(entries) == 0 {
		return nil, fmt.Errorf("no papers found on page")
	}
	stories := make([]Story, 0, min(n, len(entries)))
	for _, p := range entries[:min(n, len(entries))] {
		url := "https://huggingface.co/papers/" + p.Paper.ID
		stories = append(stories, Story{
			ID:         "paper:" + p.Paper.ID,
			Source:     "Hugging Face Papers",
			Title:      p.Paper.Title,
			URL:        url,
			Discussion: url,
			Score:      p.Paper.Upvotes,
			Comments:   p.NumComments,
		})
	}
	return stories, nil
}

type paperEntry struct {
	Paper struct {
		ID      string `json:"id"`
		Title   string `json:"title"`
		Upvotes int    `json:"upvotes"`
	} `json:"paper"`
	NumComments int `json:"numComments"`
}

// parsePapers reads the paper list embedded in the data-props attribute of
// the papers page.
func parsePapers(r io.Reader) ([]paperEntry, error) {
	doc, err := html.Parse(r)
	if err != nil {
		return nil, fmt.Errorf("parse HTML: %w", err)
	}
	raw := findDataProps(doc, "dailyPapers")
	if raw == "" {
		return nil, fmt.Errorf("could not find paper data in page")
	}
	var props struct {
		DailyPapers []paperEntry `json:"dailyPapers"`
	}
	if err := json.Unmarshal([]byte(raw), &props); err != nil {
		return nil, fmt.Errorf("parse embedded paper data: %w", err)
	}
	return props.DailyPapers, nil
}

// findDataProps returns the first data-props attribute that contains key.
func findDataProps(n *html.Node, key string) string {
	if n.Type == html.ElementNode {
		for _, attr := range n.Attr {
			if attr.Key == "data-props" && strings.Contains(attr.Val, `"`+key+`"`) {
				return attr.Val
			}
		}
	}
	for c := n.FirstChild; c != nil; c = c.NextSibling {
		if v := findDataProps(c, key); v != "" {
			return v
		}
	}
	return ""
}
