package channels

import (
	"context"
	"sync/atomic"

	"localagent/pkg/bus"
)

type Channel interface {
	Name() string
	Start(ctx context.Context) error
	Stop(ctx context.Context) error
	Send(ctx context.Context, msg bus.OutboundMessage) error
	IsRunning() bool
}

// BaseChannel holds what every channel shares: its name, the bus and a
// running flag.
type BaseChannel struct {
	name    string
	bus     *bus.MessageBus
	running atomic.Bool
}

func NewBaseChannel(name string, bus *bus.MessageBus) *BaseChannel {
	return &BaseChannel{name: name, bus: bus}
}

func (c *BaseChannel) Name() string            { return c.name }
func (c *BaseChannel) Bus() *bus.MessageBus    { return c.bus }
func (c *BaseChannel) IsRunning() bool         { return c.running.Load() }
func (c *BaseChannel) SetRunning(running bool) { c.running.Store(running) }
