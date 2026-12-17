package kaspad

import (
	"net"
	"testing"
	"time"

	"go.uber.org/zap"
	"go.uber.org/zap/zapcore"
	"go.uber.org/zap/zaptest/observer"
	"google.golang.org/grpc"

	"github.com/qaspa-org/qaspa/services/api/internal/platform/kaspad/protowire"
)

// fakeNode answers GetBlockDagInfo on the kaspad RPC message stream.
type fakeNode struct {
	protowire.UnimplementedRPCServer
	daa uint64
}

func (n *fakeNode) MessageStream(stream grpc.BidiStreamingServer[protowire.KaspadMessage, protowire.KaspadMessage]) error {
	for {
		if _, err := stream.Recv(); err != nil {
			return err
		}
		if err := stream.Send(&protowire.KaspadMessage{Payload: &protowire.KaspadMessage_GetBlockDagInfoResponse{
			GetBlockDagInfoResponse: &protowire.GetBlockDagInfoResponseMessage{NetworkName: "test", VirtualDaaScore: n.daa},
		}}); err != nil {
			return err
		}
	}
}

func serveNode(t *testing.T, addr string, daa uint64) *grpc.Server {
	t.Helper()
	var lis net.Listener
	var err error
	for i := 0; i < 50; i++ { // the port of a just-stopped server can take a moment to be free again
		if lis, err = net.Listen("tcp", addr); err == nil {
			break
		}
		time.Sleep(100 * time.Millisecond)
	}
	if err != nil {
		t.Fatalf("listen %s: %v", addr, err)
	}
	s := grpc.NewServer()
	protowire.RegisterRPCServer(s, &fakeNode{daa: daa})
	go func() { _ = s.Serve(lis) }()
	return s
}

func waitFor(t *testing.T, what string, timeout time.Duration, cond func() bool) {
	t.Helper()
	deadline := time.Now().Add(timeout)
	for !cond() {
		if time.Now().After(deadline) {
			t.Fatalf("timed out waiting for %s", what)
		}
		time.Sleep(20 * time.Millisecond)
	}
}

// Regression (pilot stop/restart of node-a): after the node went away, one failed reconnect attempt left the client
// disconnected for good, so /ready stayed node_chain unverified until the API was restarted. The client now keeps
// retrying with bounded backoff, and a new connection epoch makes readiness verify the node again.
func TestReconnectsAfterTheNodeIsBack(t *testing.T) {
	oldMin, oldMax := reconnectMinBackoff, reconnectMaxBackoff
	reconnectMinBackoff, reconnectMaxBackoff = 20*time.Millisecond, 80*time.Millisecond
	t.Cleanup(func() { reconnectMinBackoff, reconnectMaxBackoff = oldMin, oldMax })

	lis, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	addr := lis.Addr().String()
	_ = lis.Close()

	node := serveNode(t, addr, 100)
	core, logs := observer.New(zapcore.DebugLevel)
	failures := func() int { return logs.FilterMessage("Failed to reconnect").Len() }
	c, err := NewClient(addr, zap.New(core))
	if err != nil {
		t.Fatal(err)
	}
	defer c.Close()
	// NewClient is lazy (grpc.NewClient): the reconnect loop makes the first connection in the background
	waitFor(t, "first connection", 5*time.Second, func() bool { return c.ConnectionEpoch() > 0 })
	if daa, err := c.GetVirtualDAAScore(t.Context()); err != nil || daa != 100 {
		t.Fatalf("first call: %d %v", daa, err)
	}
	first := c.ConnectionEpoch()

	node.Stop() // the node goes down (pilot stop node-a)
	waitFor(t, "disconnect", 5*time.Second, func() bool { return c.ConnectionEpoch() == 0 })
	// several attempts fail while it is down; the old client gave up after the first. An attempt can take up to
	// connect()'s 5 s transport-readiness timeout, so allow time for two.
	waitFor(t, "repeated reconnect attempts", 15*time.Second, func() bool { return failures() >= 2 })
	if _, err := c.GetVirtualDAAScore(t.Context()); err == nil {
		t.Fatal("a call succeeded while the node was down")
	}

	node = serveNode(t, addr, 200) // the node is back on the same address
	defer node.Stop()
	waitFor(t, "reconnect", 5*time.Second, func() bool { return c.ConnectionEpoch() > first })
	var daa uint64
	waitFor(t, "a call on the new connection", 5*time.Second, func() bool {
		daa, err = c.GetVirtualDAAScore(t.Context())
		return err == nil
	})
	if daa != 200 {
		t.Fatalf("answered by the restarted node: got %d", daa)
	}
}
