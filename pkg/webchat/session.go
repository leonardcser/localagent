package webchat

import (
	"net/http"

	"github.com/labstack/echo/v5"
)

// The reverse proxy in front of the gateway owns authentication. These two
// endpoints let the web app tell "signed out" apart from "offline" and run the
// proxy's sign-in flow from inside the home screen app.

// handleSession answers 200 whenever the request made it through the proxy.
// A signed-out proxy redirects or rejects the request before it gets here.
func (s *Server) handleSession(c *echo.Context) error {
	c.Response().Header().Set("Cache-Control", "no-store")
	return c.JSON(http.StatusOK, map[string]bool{"ok": true})
}

// signedInPage runs in the window the app opened for sign-in, after the proxy
// completed authentication. It tells the app and closes itself; if it cannot
// close (it replaced the app window), it loads the app.
const signedInPage = `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1, viewport-fit=cover">
<meta name="color-scheme" content="dark light">
<title>localagent</title>
</head>
<body>
<script>
if ("BroadcastChannel" in window) new BroadcastChannel("localagent-session").postMessage("signed-in");
if (window.opener) window.close();
location.replace("/");
</script>
</body>
</html>
`

func (s *Server) handleSessionSignIn(c *echo.Context) error {
	c.Response().Header().Set("Cache-Control", "no-store")
	return c.HTML(http.StatusOK, signedInPage)
}
