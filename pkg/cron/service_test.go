package cron

import (
	"os"
	"path/filepath"
	"testing"
)

func TestSaveStoreReplacesAtomically(t *testing.T) {
	dir := t.TempDir()
	path := filepath.Join(dir, "cron", "jobs.json")

	cs := NewCronService(path, nil)
	if _, err := cs.AddJob(CronJob{Name: "daily", Enabled: true, Schedule: CronSchedule{Kind: "cron", Expr: "0 6 * * *"}}); err != nil {
		t.Fatalf("add job: %v", err)
	}

	entries, err := os.ReadDir(filepath.Dir(path))
	if err != nil {
		t.Fatalf("read dir: %v", err)
	}
	if len(entries) != 1 || entries[0].Name() != "jobs.json" {
		t.Fatalf("store directory holds %v, want only jobs.json", entries)
	}

	reloaded := NewCronService(path, nil)
	if err := reloaded.Load(); err != nil {
		t.Fatalf("load: %v", err)
	}
	jobs := reloaded.ListJobs(true)
	if len(jobs) != 1 || jobs[0].Name != "daily" {
		t.Fatalf("reloaded jobs = %+v, want one job named daily", jobs)
	}
}
