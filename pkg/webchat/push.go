package webchat

import (
	"encoding/json"
	"fmt"
	"net/http"
	"os"
	"path/filepath"
	"slices"
	"sync"
	"time"

	"localagent/pkg/logger"

	webpush "github.com/SherClockHolmes/webpush-go"
)

type vapidKeys struct {
	Public  string `json:"public"`
	Private string `json:"private"`
}

type PushManager struct {
	dir           string
	vapid         vapidKeys
	subscriptions []webpush.Subscription
	mu            sync.RWMutex
}

func NewPushManager(webchatDir string) (*PushManager, error) {
	dir := filepath.Join(webchatDir, "push")
	if err := os.MkdirAll(dir, 0700); err != nil {
		return nil, fmt.Errorf("create push dir: %w", err)
	}

	pm := &PushManager{dir: dir}

	if err := pm.loadVAPID(); err != nil {
		return nil, fmt.Errorf("load vapid keys: %w", err)
	}

	pm.loadSubscriptions()
	return pm, nil
}

func (pm *PushManager) VAPIDPublicKey() string {
	return pm.vapid.Public
}

func (pm *PushManager) AddSubscription(sub webpush.Subscription) error {
	pm.mu.Lock()
	defer pm.mu.Unlock()

	for i, existing := range pm.subscriptions {
		if existing.Endpoint == sub.Endpoint {
			if existing.Keys == sub.Keys {
				return nil
			}
			pm.subscriptions[i] = sub
			return pm.saveSubscriptions()
		}
	}

	pm.subscriptions = append(pm.subscriptions, sub)
	return pm.saveSubscriptions()
}

type PushMessage struct {
	Type   string `json:"type"`
	Title  string `json:"title"`
	Body   string `json:"body"`
	URL    string `json:"url"`
	TaskID string `json:"taskId,omitempty"`
}

var pushClient = &http.Client{Timeout: 30 * time.Second}

// SendPush delivers msg to every subscription and drops the ones the push
// service reports as gone.
func (pm *PushManager) SendPush(msg PushMessage) {
	pm.mu.RLock()
	subs := slices.Clone(pm.subscriptions)
	pm.mu.RUnlock()

	if len(subs) == 0 {
		return
	}

	payload, _ := json.Marshal(msg)

	expired := map[string]bool{}
	for _, sub := range subs {
		resp, err := webpush.SendNotification(payload, &sub, &webpush.Options{
			HTTPClient:      pushClient,
			VAPIDPublicKey:  pm.vapid.Public,
			VAPIDPrivateKey: pm.vapid.Private,
			Subscriber:      "localagent@example.com",
			TTL:             60,
			Urgency:         webpush.UrgencyNormal,
		})
		if err != nil {
			logger.Warn("push: send failed for %s: %v", sub.Endpoint, err)
			continue
		}
		resp.Body.Close()
		if resp.StatusCode == http.StatusGone || resp.StatusCode == http.StatusNotFound {
			expired[sub.Endpoint] = true
		}
	}

	if len(expired) > 0 {
		pm.removeExpired(expired)
	}
}

func (pm *PushManager) removeExpired(endpoints map[string]bool) {
	pm.mu.Lock()
	defer pm.mu.Unlock()

	pm.subscriptions = slices.DeleteFunc(pm.subscriptions, func(sub webpush.Subscription) bool {
		return endpoints[sub.Endpoint]
	})
	if err := pm.saveSubscriptions(); err != nil {
		logger.Error("push save subscriptions after cleanup: %v", err)
	}
}

func (pm *PushManager) loadVAPID() error {
	path := filepath.Join(pm.dir, "vapid.json")
	data, err := os.ReadFile(path)
	if err == nil {
		if err := json.Unmarshal(data, &pm.vapid); err == nil && pm.vapid.Public != "" && pm.vapid.Private != "" {
			return nil
		}
	}

	privKey, pubKey, err := webpush.GenerateVAPIDKeys()
	if err != nil {
		return fmt.Errorf("generate VAPID keys: %w", err)
	}

	pm.vapid.Private = privKey
	pm.vapid.Public = pubKey

	out, err := json.MarshalIndent(pm.vapid, "", "  ")
	if err != nil {
		return err
	}
	return atomicWrite(path, out)
}

func (pm *PushManager) loadSubscriptions() {
	path := filepath.Join(pm.dir, "subscriptions.json")
	data, err := os.ReadFile(path)
	if err != nil {
		return
	}
	json.Unmarshal(data, &pm.subscriptions)
}

func (pm *PushManager) saveSubscriptions() error {
	path := filepath.Join(pm.dir, "subscriptions.json")
	data, err := json.MarshalIndent(pm.subscriptions, "", "  ")
	if err != nil {
		return err
	}
	return atomicWrite(path, data)
}

// atomicWrite replaces path with data so readers never see a partial file.
func atomicWrite(path string, data []byte) error {
	tmp, err := os.CreateTemp(filepath.Dir(path), filepath.Base(path)+".tmp-*")
	if err != nil {
		return err
	}
	defer os.Remove(tmp.Name())
	_, err = tmp.Write(data)
	if cerr := tmp.Close(); err == nil {
		err = cerr
	}
	if err != nil {
		return err
	}
	return os.Rename(tmp.Name(), path)
}
