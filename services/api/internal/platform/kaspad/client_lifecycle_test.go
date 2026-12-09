package kaspad

import (
	"context"
	"errors"
	"net"
	"testing"
	"time"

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

type cancelOnClientRequestServer struct {
	protowire.UnimplementedRPCServer
	received chan struct{}
	closed   chan struct{}
}

func (s *cancelOnClientRequestServer) MessageStream(stream protowire.RPC_MessageStreamServer) error {
	if _, err := stream.Recv(); err != nil {
		return err
	}
	close(s.received)
	<-stream.Context().Done()
	close(s.closed)
	return nil
}

func TestSendCancellationPoisonsActiveStream(t *testing.T) {
	listener := bufconn.Listen(1024 * 1024)
	server := grpc.NewServer()
	rpcServer := &cancelOnClientRequestServer{received: make(chan struct{}), closed: make(chan struct{})}
	protowire.RegisterRPCServer(server, rpcServer)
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

	clientCtx, clientCancel := context.WithCancel(context.Background())
	t.Cleanup(clientCancel)
	streamCtx, streamCancel := context.WithCancel(clientCtx)
	stream, err := protowire.NewRPCClient(conn).MessageStream(streamCtx)
	if err != nil {
		t.Fatalf("create RPC stream: %v", err)
	}
	client := &Client{
		conn:         conn,
		stream:       stream,
		streamCancel: streamCancel,
		ctx:          clientCtx,
		connected:    true,
		callSem:      make(chan struct{}, 1),
	}

	requestCtx, cancelRequest := context.WithCancel(context.Background())
	result := make(chan error, 1)
	go func() {
		_, err := client.send(requestCtx, &protowire.KaspadMessage{})
		result <- err
	}()

	select {
	case <-rpcServer.received:
	case <-time.After(2 * time.Second):
		t.Fatal("server did not receive the RPC request")
	}
	cancelRequest()

	select {
	case err := <-result:
		if !errors.Is(err, context.Canceled) {
			t.Fatalf("send() error = %v, want context.Canceled", err)
		}
	case <-time.After(2 * time.Second):
		t.Fatal("send() did not return after request cancellation")
	}

	if client.IsConnected() {
		t.Fatal("client remained connected after request cancellation")
	}
	if client.respChan != nil {
		t.Fatal("cancelled request response channel was not cleared")
	}
	if client.streamCancel != nil {
		t.Fatal("cancelled request stream cancel function was not cleared")
	}
	select {
	case <-rpcServer.closed:
	case <-time.After(2 * time.Second):
		t.Fatal("server stream was not cancelled after request cancellation")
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
