package webchat

import (
	"fmt"
	"net/http"

	"github.com/gorilla/websocket"
	"github.com/labstack/echo/v5"
)

var wsUpgrader = websocket.Upgrader{
	CheckOrigin:     sameOrigin,
	ReadBufferSize:  4096,
	WriteBufferSize: 4096,
}

// handleVoice upgrades to the voice call WebSocket: microphone audio in,
// engine audio and call events out (see pkg/voice).
func (s *Server) handleVoice(c *echo.Context) error {
	v := s.channel.voice
	if v == nil {
		return httpError(http.StatusServiceUnavailable, "voice is not configured")
	}
	conn, err := wsUpgrader.Upgrade(c.Response(), c.Request(), nil)
	if err != nil {
		return fmt.Errorf("websocket upgrade: %w", err)
	}
	v.Serve(c.Request().Context(), conn)
	return nil
}
