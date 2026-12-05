package tools

import (
	"fmt"
	"os"
	"path/filepath"
	"strings"
)

// fsRoot confines file tool access to a directory tree. Paths may be relative
// to the root or absolute inside it. Everything is opened through os.Root, so
// neither ".." nor symlinks can reach outside the tree.
type fsRoot struct {
	dir  string // absolute root directory
	real string // dir with symlinks resolved, when it differs
}

func newFSRoot(dir string) fsRoot {
	abs, err := filepath.Abs(dir)
	if err != nil {
		abs = filepath.Clean(dir)
	}
	r := fsRoot{dir: abs}
	if real, err := filepath.EvalSymlinks(abs); err == nil && real != abs {
		r.real = real
	}
	return r
}

// rel converts a model-supplied path into a clean path relative to the root.
func (r fsRoot) rel(path string) (string, error) {
	if path == "" {
		return "", fmt.Errorf("path is required")
	}
	if err := checkPathChars(path); err != nil {
		return "", err
	}
	if filepath.IsAbs(path) {
		rel, ok := r.within(path)
		if !ok {
			return "", fmt.Errorf("path %q is outside the workspace %s", path, r.dir)
		}
		path = rel
	}
	path = filepath.Clean(path)
	if !filepath.IsLocal(path) && path != "." {
		return "", fmt.Errorf("path %q is outside the workspace %s", path, r.dir)
	}
	for _, part := range strings.Split(path, string(filepath.Separator)) {
		if part != "." && strings.Trim(part, ".") == "" {
			return "", fmt.Errorf("invalid path %q: %q is not a valid name", path, part)
		}
	}
	return path, nil
}

func (r fsRoot) within(abs string) (string, bool) {
	abs = filepath.Clean(abs)
	for _, dir := range []string{r.dir, r.real} {
		if dir == "" {
			continue
		}
		if rel, err := filepath.Rel(dir, abs); err == nil && (rel == "." || filepath.IsLocal(rel)) {
			return rel, true
		}
	}
	return "", false
}

// open resolves path and opens the root it lives in. The caller closes the root.
func (r fsRoot) open(path string) (*os.Root, string, error) {
	rel, err := r.rel(path)
	if err != nil {
		return nil, "", err
	}
	root, err := os.OpenRoot(r.dir)
	if err != nil {
		return nil, "", fmt.Errorf("open workspace: %w", err)
	}
	return root, rel, nil
}

// openAny opens path in the first root that contains it. Relative paths
// always resolve against the first root (the workspace).
func openAny(roots []fsRoot, path string) (*os.Root, string, error) {
	if filepath.IsAbs(path) {
		for _, r := range roots[1:] {
			if _, ok := r.within(path); ok {
				return r.open(path)
			}
		}
	}
	return roots[0].open(path)
}

// checkPathChars rejects names that no legitimate file in the workspace has:
// control characters, Windows separators and shell glob/reserved characters.
func checkPathChars(path string) error {
	for _, c := range path {
		if c < 0x20 || c == 0x7f {
			return fmt.Errorf("invalid path %q: contains control characters", path)
		}
		if strings.ContainsRune(`\?*<>|"`, c) {
			return fmt.Errorf("invalid path %q: %q is not allowed in file names (use / as the separator)", path, c)
		}
	}
	return nil
}

// path resolves p to an absolute path of an existing file inside the root,
// for callers that need a plain path (such as service uploads).
func (r fsRoot) path(p string) (string, error) {
	root, rel, err := r.open(p)
	if err != nil {
		return "", err
	}
	defer root.Close()
	if _, err := root.Stat(rel); err != nil {
		return "", err
	}
	return filepath.Join(r.dir, rel), nil
}
