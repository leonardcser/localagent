package channels

import (
	"context"
	"errors"
	"fmt"
	"sync"

	"localagent/pkg/bus"
	"localagent/pkg/constants"
	"localagent/pkg/logger"
)

// Manager starts and stops channels and routes outbound bus messages to them.
type Manager struct {
	channels       map[string]Channel
	bus            *bus.MessageBus
	stopDispatcher context.CancelFunc
	mu             sync.RWMutex
}

func NewManager(messageBus *bus.MessageBus) *Manager {
	return &Manager{
		channels: make(map[string]Channel),
		bus:      messageBus,
	}
}

func (m *Manager) StartAll(ctx context.Context) error {
	m.mu.Lock()
	defer m.mu.Unlock()

	if len(m.channels) == 0 {
		logger.Warn("no channels enabled")
		return nil
	}

	logger.Info("starting all channels")

	var errs []error
	for name, channel := range m.channels {
		logger.Info("starting channel: %s", name)
		if err := channel.Start(ctx); err != nil {
			errs = append(errs, fmt.Errorf("channel %s: %w", name, err))
		}
	}

	dispatchCtx, cancel := context.WithCancel(ctx)
	m.stopDispatcher = cancel
	go m.dispatchOutbound(dispatchCtx)

	logger.Info("all channels started")
	return errors.Join(errs...)
}

func (m *Manager) StopAll(ctx context.Context) error {
	m.mu.Lock()
	defer m.mu.Unlock()

	logger.Info("stopping all channels")

	if m.stopDispatcher != nil {
		m.stopDispatcher()
		m.stopDispatcher = nil
	}

	for name, channel := range m.channels {
		logger.Info("stopping channel: %s", name)
		if err := channel.Stop(ctx); err != nil {
			logger.Error("error stopping channel %s: %v", name, err)
		}
	}

	logger.Info("all channels stopped")
	return nil
}

func (m *Manager) dispatchOutbound(ctx context.Context) {
	logger.Info("outbound dispatcher started")

	for {
		select {
		case <-ctx.Done():
			logger.Info("outbound dispatcher stopped")
			return
		default:
			msg, ok := m.bus.SubscribeOutbound(ctx)
			if !ok {
				continue
			}

			if constants.IsInternalChannel(msg.Channel) {
				continue
			}

			m.mu.RLock()
			channel, exists := m.channels[msg.Channel]
			m.mu.RUnlock()

			if !exists {
				logger.Warn("unknown channel for outbound message: %s", msg.Channel)
				continue
			}

			if err := channel.Send(ctx, msg); err != nil {
				logger.Error("error sending message to channel %s: %v", msg.Channel, err)
			}
		}
	}
}

func (m *Manager) GetEnabledChannels() []string {
	m.mu.RLock()
	defer m.mu.RUnlock()

	names := make([]string, 0, len(m.channels))
	for name := range m.channels {
		names = append(names, name)
	}
	return names
}

func (m *Manager) RegisterChannel(name string, channel Channel) {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.channels[name] = channel
}
