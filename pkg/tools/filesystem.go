package tools

import (
	"context"
	"fmt"
	"io/fs"
	"path/filepath"
	"strings"
)

type ReadFileTool struct {
	roots []fsRoot
}

// NewReadFileTool reads files in the workspace and, by absolute path, in the
// optional read-only directories (such as skill directories).
func NewReadFileTool(workspace string, readOnly ...string) *ReadFileTool {
	roots := []fsRoot{newFSRoot(workspace)}
	for _, dir := range readOnly {
		if dir != "" {
			roots = append(roots, newFSRoot(dir))
		}
	}
	return &ReadFileTool{roots: roots}
}

func (t *ReadFileTool) Name() string {
	return "read_file"
}

func (t *ReadFileTool) Description() string {
	return "Read the contents of a file"
}

func (t *ReadFileTool) Parameters() map[string]any {
	return map[string]any{
		"type": "object",
		"properties": map[string]any{
			"path": map[string]any{
				"type":        "string",
				"description": "Path to the file, relative to the workspace",
			},
		},
		"required": []string{"path"},
	}
}

func (t *ReadFileTool) Execute(ctx context.Context, args map[string]any) *ToolResult {
	path, ok := args["path"].(string)
	if !ok {
		return ErrorResult("path is required")
	}

	root, rel, err := openAny(t.roots, path)
	if err != nil {
		return ErrorResult(err.Error())
	}
	defer root.Close()

	content, err := root.ReadFile(rel)
	if err != nil {
		return ErrorResult(fmt.Sprintf("failed to read file: %v", err))
	}

	return NewToolResult(string(content))
}

type WriteFileTool struct {
	root fsRoot
}

func NewWriteFileTool(workspace string) *WriteFileTool {
	return &WriteFileTool{root: newFSRoot(workspace)}
}

func (t *WriteFileTool) Name() string {
	return "write_file"
}

func (t *WriteFileTool) Description() string {
	return "Write content to a file"
}

func (t *WriteFileTool) Parameters() map[string]any {
	return map[string]any{
		"type": "object",
		"properties": map[string]any{
			"path": map[string]any{
				"type":        "string",
				"description": "Path to the file, relative to the workspace",
			},
			"content": map[string]any{
				"type":        "string",
				"description": "Content to write to the file",
			},
		},
		"required": []string{"path", "content"},
	}
}

func (t *WriteFileTool) Execute(ctx context.Context, args map[string]any) *ToolResult {
	path, ok := args["path"].(string)
	if !ok {
		return ErrorResult("path is required")
	}

	content, ok := args["content"].(string)
	if !ok {
		return ErrorResult("content is required")
	}

	root, rel, err := t.root.open(path)
	if err != nil {
		return ErrorResult(err.Error())
	}
	defer root.Close()

	if err := root.MkdirAll(filepath.Dir(rel), 0755); err != nil {
		return ErrorResult(fmt.Sprintf("failed to create directory: %v", err))
	}

	if err := root.WriteFile(rel, []byte(content), 0644); err != nil {
		return ErrorResult(fmt.Sprintf("failed to write file: %v", err))
	}

	return SilentResult(fmt.Sprintf("File written: %s", path))
}

type ListDirTool struct {
	roots []fsRoot
}

// NewListDirTool lists directories in the workspace and, by absolute path, in
// the optional read-only directories.
func NewListDirTool(workspace string, readOnly ...string) *ListDirTool {
	return &ListDirTool{roots: NewReadFileTool(workspace, readOnly...).roots}
}

func (t *ListDirTool) Name() string {
	return "list_dir"
}

func (t *ListDirTool) Description() string {
	return "List files and directories in a path"
}

func (t *ListDirTool) Parameters() map[string]any {
	return map[string]any{
		"type": "object",
		"properties": map[string]any{
			"path": map[string]any{
				"type":        "string",
				"description": "Directory path, relative to the workspace",
			},
		},
		"required": []string{"path"},
	}
}

func (t *ListDirTool) Execute(ctx context.Context, args map[string]any) *ToolResult {
	path, _ := args["path"].(string)
	if path == "" {
		path = "."
	}

	root, rel, err := openAny(t.roots, path)
	if err != nil {
		return ErrorResult(err.Error())
	}
	defer root.Close()

	entries, err := fs.ReadDir(root.FS(), filepath.ToSlash(rel))
	if err != nil {
		return ErrorResult(fmt.Sprintf("failed to read directory: %v", err))
	}

	var result strings.Builder
	for _, entry := range entries {
		if entry.IsDir() {
			result.WriteString("DIR:  " + entry.Name() + "\n")
		} else {
			result.WriteString("FILE: " + entry.Name() + "\n")
		}
	}

	return NewToolResult(result.String())
}
