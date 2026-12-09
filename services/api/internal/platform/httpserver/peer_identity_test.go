package httpserver

import (
	"fmt"
	"net/http"
	"net/http/httptest"
	"testing"

	"go.uber.org/zap"
	"go.uber.org/zap/zaptest/observer"

	"github.com/qaspa-org/qaspa/services/api/internal/platform/config"
)

// newLimitedServer builds the real server middleware chain with a burst of `burst` requests per peer.
func newLimitedServer(t *testing.T, burst int, logger *zap.Logger) *Server {
	t.Helper()
	cfg := &config.Config{
		CORS:      config.CORSConfig{AllowedOrigins: []string{"http://localhost"}},
		RateLimit: config.RateLimitConfig{Enabled: true, RPS: 1, Burst: burst},
	}
	s := NewServer(cfg, logger)
	t.Cleanup(func() { s.rateLimiter.Stop() })
	s.Router().Get("/ping", func(w http.ResponseWriter, _ *http.Request) { w.WriteHeader(http.StatusOK) })
	return s
}

func doRequest(s *Server, remoteAddr string, headers map[string]string) int {
	req := httptest.NewRequest(http.MethodGet, "/ping", nil)
	req.RemoteAddr = remoteAddr
	for k, v := range headers {
		req.Header.Set(k, v)
	}
	rec := httptest.NewRecorder()
	s.Router().ServeHTTP(rec, req)
	return rec.Code
}

func TestRateLimitIgnoresRotatingForwardingHeaders(t *testing.T) {
	const burst = 3
	cases := map[string]func(i int) map[string]string{
		"x-forwarded-for": func(i int) map[string]string {
			return map[string]string{"X-Forwarded-For": fmt.Sprintf("198.51.100.%d", i)}
		},
		"x-real-ip": func(i int) map[string]string {
			return map[string]string{"X-Real-IP": fmt.Sprintf("198.51.100.%d", i)}
		},
		"forwarded": func(i int) map[string]string {
			return map[string]string{"Forwarded": fmt.Sprintf("for=198.51.100.%d", i)}
		},
		"multiple-xff": func(i int) map[string]string {
			return map[string]string{"X-Forwarded-For": fmt.Sprintf("198.51.100.%d, 203.0.113.%d, 10.0.0.1", i, i)}
		},
		"malformed": func(i int) map[string]string {
			return map[string]string{
				"X-Forwarded-For": fmt.Sprintf(" ,,not-an-ip-%d,,", i),
				"X-Real-IP":       fmt.Sprintf("[::%d", i),
				"Forwarded":       fmt.Sprintf("for=\"%d", i),
			}
		},
		"all-rotating": func(i int) map[string]string {
			return map[string]string{
				"X-Forwarded-For": fmt.Sprintf("198.51.100.%d", i),
				"X-Real-IP":       fmt.Sprintf("203.0.113.%d", i),
				"Forwarded":       fmt.Sprintf("for=192.0.2.%d", i),
			}
		},
	}
	for name, headers := range cases {
		t.Run(name, func(t *testing.T) {
			s := newLimitedServer(t, burst, zap.NewNop())
			for i := 0; i < burst; i++ {
				if code := doRequest(s, "192.0.2.10:40000", headers(i)); code != http.StatusOK {
					t.Fatalf("request %d within burst: status %d, want 200", i, code)
				}
			}
			// A fresh spoofed value on every request must not mint a new limiter for the same socket peer.
			if code := doRequest(s, "192.0.2.10:40001", headers(burst)); code != http.StatusTooManyRequests {
				t.Fatalf("request past burst with rotated headers: status %d, want 429", code)
			}
		})
	}
}

func TestRateLimitSeparatesDistinctSocketPeers(t *testing.T) {
	s := newLimitedServer(t, 1, zap.NewNop())
	spoof := map[string]string{"X-Forwarded-For": "198.51.100.1", "X-Real-IP": "198.51.100.1"}
	if code := doRequest(s, "192.0.2.10:1000", spoof); code != http.StatusOK {
		t.Fatalf("peer A first request: %d", code)
	}
	if code := doRequest(s, "192.0.2.10:1001", spoof); code != http.StatusTooManyRequests {
		t.Fatalf("peer A second request (other source port): %d, want 429", code)
	}
	// Same forwarding headers, different real peer: its own limiter.
	if code := doRequest(s, "192.0.2.11:1000", spoof); code != http.StatusOK {
		t.Fatalf("peer B first request: %d, want 200", code)
	}
	if code := doRequest(s, "[2001:db8::1]:1000", nil); code != http.StatusOK {
		t.Fatalf("IPv6 peer first request: %d, want 200", code)
	}
}

func TestPeerIP(t *testing.T) {
	cases := []struct{ remote, want string }{
		{"192.0.2.10:1234", "192.0.2.10"},
		{"[2001:db8::1]:443", "2001:db8::1"},
		{"@", "@"}, // no port (e.g. Unix socket)
	}
	for _, c := range cases {
		req := httptest.NewRequest(http.MethodGet, "/", nil)
		req.RemoteAddr = c.remote
		req.Header.Set("X-Forwarded-For", "198.51.100.1")
		req.Header.Set("X-Real-IP", "198.51.100.2")
		req.Header.Set("Forwarded", "for=198.51.100.3")
		if got := peerIP(req); got != c.want {
			t.Errorf("peerIP(%q) = %q, want %q", c.remote, got, c.want)
		}
	}
}

func TestRequestLoggerRecordsSocketPeerNotHeaders(t *testing.T) {
	core, logs := observer.New(zap.InfoLevel)
	s := newLimitedServer(t, 10, zap.New(core))
	doRequest(s, "192.0.2.10:5555", map[string]string{
		"X-Forwarded-For": "198.51.100.1",
		"X-Real-IP":       "198.51.100.2",
		"Forwarded":       "for=198.51.100.3",
	})
	entries := logs.FilterMessage("HTTP request").All()
	if len(entries) != 1 {
		t.Fatalf("got %d request log entries, want 1", len(entries))
	}
	fields := entries[0].ContextMap()
	if got := fields["peer_ip"]; got != "192.0.2.10" {
		t.Fatalf("peer_ip = %v, want socket peer 192.0.2.10", got)
	}
	for k, v := range fields {
		if s, ok := v.(string); ok && len(s) >= 10 && s[:10] == "198.51.100" {
			t.Fatalf("log field %q carries forwarding header text %q", k, s)
		}
	}
}
