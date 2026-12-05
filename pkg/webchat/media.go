package webchat

import (
	"errors"
	"fmt"
	"io"
	"io/fs"
	"mime/multipart"
	"os"
	"path/filepath"
	"strings"
	"time"
	"unicode"
	"unicode/utf8"

	"localagent/pkg/utils"

	"github.com/labstack/echo/v5"
)

// mediaRetention is how long uploads are kept. Chat history links to them, so
// they must outlive the conversation that references them.
const mediaRetention = 30 * 24 * time.Hour

const maxFilenameBytes = 100

// safeFilename reduces an untrusted upload name to a plain, portable file
// name: no directories, no control or shell characters, no leading dots.
func safeFilename(name string) string {
	name = strings.ReplaceAll(name, `\`, "/")
	name = name[strings.LastIndex(name, "/")+1:]

	var b strings.Builder
	lastUnderscore := false
	for _, r := range name {
		ok := unicode.IsLetter(r) || unicode.IsDigit(r) || strings.ContainsRune(".-_ ", r)
		if !ok {
			r = '_'
		}
		if r == '_' && lastUnderscore {
			continue
		}
		lastUnderscore = r == '_'
		b.WriteRune(r)
	}
	name = strings.TrimLeft(strings.TrimSpace(b.String()), ".")
	if strings.Trim(name, "._ ") == "" {
		return "file"
	}

	if len(name) > maxFilenameBytes {
		ext := filepath.Ext(name)
		if len(ext) > 16 {
			ext = ""
		}
		stem := name[:maxFilenameBytes-len(ext)]
		for !utf8.ValidString(stem) {
			stem = stem[:len(stem)-1]
		}
		name = stem + ext
	}
	return name
}

// saveUpload stores an uploaded file in the media directory under a unique
// safe name and returns that name.
func (s *Server) saveUpload(fh *multipart.FileHeader) (string, error) {
	if err := os.MkdirAll(s.mediaDir, 0700); err != nil {
		return "", err
	}
	utils.CleanOldMedia(s.mediaDir, mediaRetention)

	src, err := fh.Open()
	if err != nil {
		return "", err
	}
	defer src.Close()

	name := safeFilename(fh.Filename)
	ext := filepath.Ext(name)
	stem := strings.TrimSuffix(name, ext)
	for i := 1; ; i++ {
		dst, err := os.OpenFile(filepath.Join(s.mediaDir, name), os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0600)
		if errors.Is(err, fs.ErrExist) {
			name = fmt.Sprintf("%s_%d%s", stem, i, ext)
			continue
		}
		if err != nil {
			return "", err
		}
		_, err = io.Copy(dst, src)
		if cerr := dst.Close(); err == nil {
			err = cerr
		}
		if err != nil {
			os.Remove(dst.Name())
			return "", err
		}
		return name, nil
	}
}

// mediaPath maps an upload name to its file, or reports false when the name
// is not a plain file name or no such upload exists.
func (s *Server) mediaPath(name string) (string, bool) {
	if name == "" || name != filepath.Base(name) || !filepath.IsLocal(name) || strings.ContainsAny(name, `\/`) {
		return "", false
	}
	path := filepath.Join(s.mediaDir, name)
	info, err := os.Lstat(path)
	if err != nil || !info.Mode().IsRegular() {
		return "", false
	}
	return path, true
}

// serveFile serves the file at an absolute path. Echo's File resolves names
// against its own filesystem rooted at the working directory.
func serveFile(c *echo.Context, path string) error {
	return c.FileFS(filepath.Base(path), os.DirFS(filepath.Dir(path)))
}
