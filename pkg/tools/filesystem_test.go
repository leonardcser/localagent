package tools

import (
	"context"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func run(t *testing.T, tool Tool, args map[string]any) *ToolResult {
	t.Helper()
	return tool.Execute(context.Background(), args)
}

func TestReadFile(t *testing.T) {
	ws := t.TempDir()
	os.WriteFile(filepath.Join(ws, "notes.txt"), []byte("test content"), 0644)
	tool := NewReadFileTool(ws)

	for _, path := range []string{"notes.txt", "./notes.txt", filepath.Join(ws, "notes.txt")} {
		res := run(t, tool, map[string]any{"path": path})
		if res.IsError || res.ForLLM != "test content" {
			t.Errorf("read %q: got %+v", path, res)
		}
		if res.ForUser != "" {
			t.Errorf("read %q: file content must not go to the user", path)
		}
	}

	if res := run(t, tool, map[string]any{"path": "missing.txt"}); !res.IsError || !strings.Contains(res.ForLLM, "failed to read") {
		t.Errorf("missing file: got %+v", res)
	}
	if res := run(t, tool, map[string]any{}); !res.IsError || !strings.Contains(res.ForLLM, "path is required") {
		t.Errorf("missing path: got %+v", res)
	}
}

func TestReadFileReadOnlyRoots(t *testing.T) {
	ws, skills := t.TempDir(), t.TempDir()
	skill := filepath.Join(skills, "demo", "SKILL.md")
	os.MkdirAll(filepath.Dir(skill), 0755)
	os.WriteFile(skill, []byte("skill body"), 0644)

	res := run(t, NewReadFileTool(ws, skills), map[string]any{"path": skill})
	if res.IsError || res.ForLLM != "skill body" {
		t.Fatalf("read skill: got %+v", res)
	}
	if res := run(t, NewWriteFileTool(ws), map[string]any{"path": skill, "content": "x"}); !res.IsError {
		t.Fatalf("write into read-only root must fail")
	}
}

func TestWriteFile(t *testing.T) {
	ws := t.TempDir()
	tool := NewWriteFileTool(ws)

	res := run(t, tool, map[string]any{"path": "sub/dir/new.txt", "content": "hello"})
	if res.IsError || !res.Silent || res.ForUser != "" {
		t.Fatalf("write: got %+v", res)
	}
	if b, _ := os.ReadFile(filepath.Join(ws, "sub", "dir", "new.txt")); string(b) != "hello" {
		t.Fatalf("content = %q", b)
	}

	if res := run(t, tool, map[string]any{"path": filepath.Join(ws, "abs.txt"), "content": "x"}); res.IsError {
		t.Fatalf("absolute path inside workspace: %s", res.ForLLM)
	}
	if res := run(t, tool, map[string]any{"path": "x.txt"}); !res.IsError || !strings.Contains(res.ForLLM, "content is required") {
		t.Fatalf("missing content: got %+v", res)
	}
}

// TestFileToolsRejectEscapes covers the paths that produced junk files such as
// `..\..\..\..\....??` in the production workspace, and every way out of it.
func TestFileToolsRejectEscapes(t *testing.T) {
	parent := t.TempDir()
	ws := filepath.Join(parent, "workspace")
	os.Mkdir(ws, 0755)
	os.WriteFile(filepath.Join(parent, "secret.txt"), []byte("secret"), 0644)
	os.Symlink(parent, filepath.Join(ws, "link"))

	bad := []string{
		`..\..\..\..\..\..\..\..\....??`,
		`..\secret.txt`,
		"../secret.txt",
		"a/../../secret.txt",
		filepath.Join(parent, "secret.txt"),
		"/etc/passwd",
		"link/secret.txt",
		"....",
		"dir/.../x",
		"what?.txt",
		"a*b",
		"tab\there",
		"nul\x00byte",
	}
	tools := []Tool{
		NewReadFileTool(ws),
		NewWriteFileTool(ws),
		NewEditFileTool(ws),
		NewAppendFileTool(ws),
		NewListDirTool(ws),
	}
	for _, tool := range tools {
		for _, path := range bad {
			res := run(t, tool, map[string]any{"path": path, "content": "OK?", "old_text": "secret", "new_text": "pwned"})
			if !res.IsError {
				t.Errorf("%s(%q) succeeded: %s", tool.Name(), path, res.ForLLM)
			}
		}
	}

	if b, _ := os.ReadFile(filepath.Join(parent, "secret.txt")); string(b) != "secret" {
		t.Fatalf("file outside the workspace was modified: %q", b)
	}
	entries, _ := os.ReadDir(ws)
	if len(entries) != 1 {
		t.Fatalf("workspace gained junk entries: %v", entries)
	}
	entries, _ = os.ReadDir(parent)
	if len(entries) != 2 {
		t.Fatalf("workspace parent gained junk entries: %v", entries)
	}
}

func TestListDir(t *testing.T) {
	ws := t.TempDir()
	os.WriteFile(filepath.Join(ws, "file1.txt"), []byte("content"), 0644)
	os.Mkdir(filepath.Join(ws, "subdir"), 0755)
	tool := NewListDirTool(ws)

	for _, args := range []map[string]any{{"path": ws}, {"path": "."}, {}} {
		res := run(t, tool, args)
		if res.IsError || !strings.Contains(res.ForLLM, "FILE: file1.txt") || !strings.Contains(res.ForLLM, "DIR:  subdir") {
			t.Errorf("list %v: got %+v", args, res)
		}
	}
	if res := run(t, tool, map[string]any{"path": "missing"}); !res.IsError || !strings.Contains(res.ForLLM, "failed to read") {
		t.Errorf("missing dir: got %+v", res)
	}
}
