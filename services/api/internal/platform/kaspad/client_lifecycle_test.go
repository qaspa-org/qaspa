package kaspad

import (
	"context"
	"errors"
	"net"
	"testing"
	"time"

	"go.uber.org/zap"
	"google.golang.org/grpc"
	"google.golang.org/grpc/credentials/insecure"
	"google.golang.org/grpc/test/bufconn"

	"github.com/qaspa-org/qaspa/services/api/internal/platform/kaspad/protowire"
)

func TestSendReturnsWhenRequestContextIsCancelledWhileWaitingForCallSlot(t *testing.T) {
	client := &Client{
		ctx:     context.Background(),
		callSem: make(chan struct{}, 1),
	}
	client.callSem <- struct{}{} // Simulate another RPC holding the serialized call slot.

	ctx, cancel := context.WithCancel(context.Background())
	cancel()

	_, err := client.send(ctx, &protowire.KaspadMessage{})
	if !errors.Is(err, context.Canceled) {
		t.Fatalf("send() error = %v, want context.Canceled", err)
	}
}

func TestSendRejectsAlreadyCancelledRequestContext(t *testing.T) {
	client := &Client{
		ctx:     context.Background(),
		callSem: make(chan struct{}, 1),
	}
	ctx, cancel := context.WithCancel(context.Background())
	cancel()

	_, err := client.send(ctx, &protowire.KaspadMessage{})
	if !errors.Is(err, context.Canceled) {
		t.Fatalf("send() error = %v, want context.Canceled", err)
	}
	if len(client.callSem) != 0 {
		t.Fatal("send() retained the serialized call slot after cancellation")
	}
}

type drainTestNode struct {
	protowire.UnimplementedRPCServer
	received chan struct{}
	reply    chan *protowire.KaspadMessage
	closed   chan struct{}
}

func (s *drainTestNode) MessageStream(stream protowire.RPC_MessageStreamServer) error {
	for {
		msg, err := stream.Recv()
		if err != nil {
			return err
		}
		switch msg.GetPayload().(type) {
		case *protowire.KaspadMessage_GetMempoolEntriesRequest:
			defer close(s.closed)
			close(s.received)
			select {
			case reply := <-s.reply:
				if err := stream.Send(reply); err != nil {
					return err
				}
			case <-stream.Context().Done():
				return stream.Context().Err()
			}
		case *protowire.KaspadMessage_GetBlockDagInfoRequest:
			if err := stream.Send(&protowire.KaspadMessage{Payload: &protowire.KaspadMessage_GetBlockDagInfoResponse{
				GetBlockDagInfoResponse: &protowire.GetBlockDagInfoResponseMessage{VirtualDaaScore: 123},
			}}); err != nil {
				return err
			}
		}
	}
}

func TestCancelledRPCKeepsStreamUntilExchangeCompletes(t *testing.T) {
	for _, tc := range []struct {
		name  string
		reply *protowire.KaspadMessage
		reuse bool
	}{
		{"drains valid reply", &protowire.KaspadMessage{Payload: &protowire.KaspadMessage_GetMempoolEntriesResponse{
			GetMempoolEntriesResponse: &protowire.GetMempoolEntriesResponseMessage{},
		}}, true},
		{"retires on wrong reply", &protowire.KaspadMessage{Payload: &protowire.KaspadMessage_GetBlockDagInfoResponse{
			GetBlockDagInfoResponse: &protowire.GetBlockDagInfoResponseMessage{},
		}}, false},
		{"retires on service timeout", nil, false},
	} {
		t.Run(tc.name, func(t *testing.T) {
			listener := bufconn.Listen(1024 * 1024)
			server := grpc.NewServer()
			node := &drainTestNode{
				received: make(chan struct{}),
				reply:    make(chan *protowire.KaspadMessage, 1),
				closed:   make(chan struct{}),
			}
			protowire.RegisterRPCServer(server, node)
			go func() { _ = server.Serve(listener) }()
			t.Cleanup(server.Stop)

			conn, err := grpc.NewClient(
				"passthrough:///bufnet",
				grpc.WithContextDialer(func(context.Context, string) (net.Conn, error) { return listener.Dial() }),
				grpc.WithTransportCredentials(insecure.NewCredentials()),
			)
			if err != nil {
				t.Fatal(err)
			}
			clientCtx, clientCancel := context.WithCancel(t.Context())
			client := &Client{
				conn: conn, ctx: clientCtx, cancel: clientCancel, logger: zap.NewNop(),
				callSem: make(chan struct{}, 1), responseTimeout: 5 * time.Second,
			}
			if tc.reply == nil {
				client.responseTimeout = time.Second
			}
			loopDone := make(chan struct{})
			t.Cleanup(func() { _ = client.Close(); <-loopDone })
			if err := client.connect(); err != nil {
				close(loopDone)
				t.Fatal(err)
			}
			go func() { defer close(loopDone); client.receiveLoop() }()
			epoch := client.ConnectionEpoch()

			requestCtx, cancel := context.WithCancel(t.Context())
			defer cancel()
			result := make(chan error, 1)
			go func() {
				_, err := client.GetMempoolEntries(requestCtx)
				result <- err
			}()
			select {
			case <-node.received:
			case <-time.After(3 * time.Second):
				t.Fatal("server did not receive the mempool request")
			}
			cancel()
			select {
			case err := <-result:
				if !errors.Is(err, context.Canceled) {
					t.Fatalf("GetMempoolEntries() error = %v, want context.Canceled", err)
				}
			case <-time.After(3 * time.Second):
				t.Fatal("caller did not return after cancellation")
			}
			if client.ConnectionEpoch() != epoch || len(client.callSem) == 0 {
				t.Fatal("caller cancellation interrupted the exchange")
			}

			if tc.reply != nil {
				node.reply <- tc.reply
			}
			if tc.reuse {
				ctx, stop := context.WithTimeout(t.Context(), 3*time.Second)
				defer stop()
				if score, err := client.GetVirtualDAAScore(ctx); err != nil || score != 123 {
					t.Fatalf("subsequent RPC returned score %d, error %v", score, err)
				}
				if client.ConnectionEpoch() != epoch {
					t.Fatal("subsequent RPC did not use the original stream")
				}
				return
			}
			select {
			case <-node.closed:
			case <-time.After(3 * time.Second):
				t.Fatal("failed exchange did not retire its stream")
			}
		})
	}
}

func TestWaitForReadyAcceptsEstablishedTransport(t *testing.T) {
	listener := bufconn.Listen(1024 * 1024)
	server := grpc.NewServer()
	go func() {
		_ = server.Serve(listener)
	}()
	t.Cleanup(func() {
		server.Stop()
		_ = listener.Close()
	})

	conn, err := grpc.NewClient(
		"passthrough:///bufnet",
		grpc.WithContextDialer(func(context.Context, string) (net.Conn, error) {
			return listener.Dial()
		}),
		grpc.WithTransportCredentials(insecure.NewCredentials()),
	)
	if err != nil {
		t.Fatalf("create gRPC client: %v", err)
	}
	t.Cleanup(func() { _ = conn.Close() })

	ctx, cancel := context.WithTimeout(context.Background(), time.Second)
	defer cancel()
	if err := waitForReady(ctx, conn); err != nil {
		t.Fatalf("waitForReady() returned error for live bufconn server: %v", err)
	}
}

func TestWaitForReadyRejectsUnavailableTransport(t *testing.T) {
	conn, err := grpc.NewClient(
		"passthrough:///127.0.0.1:1",
		grpc.WithTransportCredentials(insecure.NewCredentials()),
	)
	if err != nil {
		t.Fatalf("create gRPC client: %v", err)
	}
	t.Cleanup(func() { _ = conn.Close() })

	ctx, cancel := context.WithTimeout(context.Background(), 200*time.Millisecond)
	defer cancel()
	if err := waitForReady(ctx, conn); err == nil {
		t.Fatal("waitForReady() unexpectedly succeeded for unavailable transport")
	}
}

func TestResetStreamAfterFailedCallCancelsPoisonedStream(t *testing.T) {
	clientCtx, clientCancel := context.WithCancel(context.Background())
	t.Cleanup(clientCancel)

	streamCtx, streamCancel := context.WithCancel(clientCtx)
	response := make(chan *protowire.KaspadMessage, 1)
	client := &Client{
		ctx:          clientCtx,
		connected:    true,
		respChan:     response,
		streamCancel: streamCancel,
	}

	client.resetStreamAfterFailedCall(response)

	if client.IsConnected() {
		t.Fatal("client remained connected after a failed request poisoned its stream")
	}
	if client.respChan != nil {
		t.Fatal("failed request response channel was not cleared")
	}
	if client.streamCancel != nil {
		t.Fatal("poisoned stream cancel function was not cleared")
	}
	select {
	case <-streamCtx.Done():
	case <-time.After(time.Second):
		t.Fatal("poisoned stream context was not cancelled")
	}
}

func TestResetStreamAfterFailedCallDoesNotClearNewerRequest(t *testing.T) {
	clientCtx, clientCancel := context.WithCancel(context.Background())
	t.Cleanup(clientCancel)

	oldResponse := make(chan *protowire.KaspadMessage, 1)
	newResponse := make(chan *protowire.KaspadMessage, 1)
	client := &Client{
		ctx:       clientCtx,
		connected: true,
		respChan:  newResponse,
	}

	client.resetStreamAfterFailedCall(oldResponse)

	if !client.IsConnected() {
		t.Fatal("stale request reset disconnected a newer request")
	}
	if client.respChan != newResponse {
		t.Fatal("stale request reset replaced the newer response channel")
	}
}
