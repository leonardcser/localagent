package todo

import (
	"errors"
	"slices"
	"testing"
)

func TestRenameTagRewritesNestedTagsAndMerges(t *testing.T) {
	s := testService(t)
	a, _ := s.AddTask(Task{Title: "a", Tags: []string{"school::s7", "home"}})
	b, _ := s.AddTask(Task{Title: "b", Tags: []string{"school", "uni"}})
	c, _ := s.AddTask(Task{Title: "c", Tags: []string{"schooling"}})
	l, _ := s.AddLink(Link{URL: "https://example.com", Tags: []string{"school::s7::cnm"}})

	if err := s.RenameTag("school", " uni :: heig "); err != nil {
		t.Fatal(err)
	}
	tags := func(id string) []string { got, _ := s.GetTask(id); return got.Tags }
	if got := tags(a.ID); !slices.Equal(got, []string{"uni::heig::s7", "home"}) {
		t.Errorf("nested tag = %v", got)
	}
	if got := tags(b.ID); !slices.Equal(got, []string{"uni::heig", "uni"}) {
		t.Errorf("renamed tag = %v", got)
	}
	if got := tags(c.ID); !slices.Equal(got, []string{"schooling"}) {
		t.Errorf("a tag sharing the prefix must stay: %v", got)
	}
	if got := s.ListLinks("")[0].Tags; got[0] != "uni::heig::s7::cnm" || s.ListLinks("")[0].ID != l.ID {
		t.Errorf("link tags = %v", got)
	}

	if err := s.RenameTag("uni::heig", "uni"); err != nil {
		t.Fatal(err)
	}
	if got := tags(b.ID); !slices.Equal(got, []string{"uni"}) {
		t.Errorf("merging must dedupe: %v", got)
	}

	if err := s.RenameTag("missing", "x"); !errors.Is(err, ErrNotFound) {
		t.Errorf("unknown tag: %v", err)
	}
	var inv *InvalidError
	if err := s.RenameTag("home", "a:: ::b"); !errors.As(err, &inv) {
		t.Errorf("empty level: %v", err)
	}
}

func TestRenamedAreaKeepsItsColor(t *testing.T) {
	s := testService(t)
	s.AddTask(Task{Title: "a", Tags: []string{"work"}})
	s.AddTask(Task{Title: "b", Tags: []string{"home"}})
	hue, other := 145, 300
	s.SetAreaHue("work", &hue)
	s.SetAreaHue("home", &other)

	s.RenameTag("work", "job")
	if got := s.ListAreas(); !slices.Equal(got, []Area{{"home", 300}, {"job", 145}}) {
		t.Fatalf("after rename = %v", got)
	}
	s.RenameTag("job", "home")
	if got := s.ListAreas(); !slices.Equal(got, []Area{{"home", 300}}) {
		t.Fatalf("a merge keeps the target's color: %v", got)
	}
	s.RenameTag("home", "life::home")
	if got := s.ListAreas(); len(got) != 0 {
		t.Fatalf("a nested area has no color of its own: %v", got)
	}

	var inv *InvalidError
	bad := 360
	if err := s.SetAreaHue("life", &bad); !errors.As(err, &inv) {
		t.Errorf("hue out of range: %v", err)
	}
	if err := s.SetAreaHue("life::home", &hue); !errors.As(err, &inv) {
		t.Errorf("nested area: %v", err)
	}
	s.SetAreaHue("life", &hue)
	s.SetAreaHue("life", nil)
	if got := s.ListAreas(); len(got) != 0 {
		t.Errorf("nil hue must clear: %v", got)
	}
}

func TestDeleteTagKeepsTasks(t *testing.T) {
	s := testService(t)
	a, _ := s.AddTask(Task{Title: "a", Tags: []string{"work::client", "home"}})
	s.AddLink(Link{URL: "https://example.com", Tags: []string{"work"}})
	hue := 145
	s.SetAreaHue("work", &hue)

	if err := s.DeleteTag("work"); err != nil {
		t.Fatal(err)
	}
	if got, _ := s.GetTask(a.ID); !slices.Equal(got.Tags, []string{"home"}) {
		t.Errorf("task tags = %v", got.Tags)
	}
	if got := s.ListLinks(""); len(got) != 1 || len(got[0].Tags) != 0 {
		t.Errorf("links = %+v", got)
	}
	if got := s.ListAreas(); len(got) != 0 {
		t.Errorf("the color must go: %v", got)
	}
	if err := s.DeleteTag("work"); !errors.Is(err, ErrNotFound) {
		t.Errorf("deleting again: %v", err)
	}
}
