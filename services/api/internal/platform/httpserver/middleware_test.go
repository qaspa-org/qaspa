package httpserver

import (
	"bufio"
	"net"
	"net/http"
	"net/http/httptest"
	"testing"

	"go.uber.org/zap"
)

type hijackableTestWriter struct {
	header http.Header
}

func (w *hijackableTestWriter) Header() http.Header {
	if w.header == nil {
		w.header = make(http.Header)
	}
	return w.header
}

func (*hijackableTestWriter) Write(p []byte) (int, error) { return len(p), nil }
func (*hijackableTestWriter) WriteHeader(int)             {}
func (*hijackableTestWriter) Flush()                      {}
func (*hijackableTestWriter) Hijack() (net.Conn, *bufio.ReadWriter, error) {
	return nil, nil, nil
}

func TestRequestLoggerPreservesHijackerAndFlusher(t *testing.T) {
	var hasHijacker, hasFlusher bool
	handler := RequestLogger(zap.NewNop())(http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) {
		_, hasHijacker = w.(http.Hijacker)
		_, hasFlusher = w.(http.Flusher)
	}))

	handler.ServeHTTP(&hijackableTestWriter{}, httptest.NewRequest(http.MethodGet, "/", nil))

	if !hasHijacker {
		t.Fatal("RequestLogger removed http.Hijacker from the response writer")
	}
	if !hasFlusher {
		t.Fatal("RequestLogger removed http.Flusher from the response writer")
	}
}

func TestRateLimiterStopIsIdempotent(t *testing.T) {
	limiter := NewRateLimiter(1, 1)
	limiter.Stop()
	limiter.Stop()
}

func TestRateLimiterDoesNotEvictActiveVisitorsWhenIPTableIsFull(t *testing.T) {
	limiter := NewRateLimiter(0, 1)
	limiter.maxSize = 1
	t.Cleanup(limiter.Stop)

	victimLimiter := limiter.getVisitor("victim")
	if !victimLimiter.Allow() {
		t.Fatal("victim's initial request should consume the burst token")
	}
	if victimLimiter.Allow() {
		t.Fatal("victim should be rate limited after consuming the burst token")
	}

	// Distinct new IPs share the bounded overflow limiter; they must not evict
	// the victim's limiter and reset its rate budget.
	if !limiter.getVisitor("attacker-1").Allow() {
		t.Fatal("first overflow request should consume the shared burst token")
	}
	if limiter.getVisitor("attacker-2").Allow() {
		t.Fatal("new overflow IP unexpectedly received a fresh rate budget")
	}
	if limiter.getVisitor("victim") != victimLimiter {
		t.Fatal("active victim limiter was replaced after IP churn")
	}
	if limiter.getVisitor("victim").Allow() {
		t.Fatal("IP churn reset the victim's rate budget")
	}
	if len(limiter.visitors) != 1 {
		t.Fatalf("visitor count = %d, want 1", len(limiter.visitors))
	}
}
