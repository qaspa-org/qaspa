package kaspad

import (
	"context"
	"fmt"
	"strings"
	"sync"
	"time"

	"go.uber.org/zap"
	"google.golang.org/grpc"
	"google.golang.org/grpc/connectivity"
	"google.golang.org/grpc/credentials/insecure"

	"github.com/qaspa-org/qaspa/services/api/internal/platform/kaspad/protowire"
)

// Client provides access to kaspad RPC.
// Uses synchronous request-response model: only one RPC call at a time.
type Client struct {
	conn         *grpc.ClientConn
	stream       protowire.RPC_MessageStreamClient
	streamCancel context.CancelFunc
	logger       *zap.Logger

	mu              sync.Mutex
	connected       bool
	connectionEpoch uint64
	responseTimeout time.Duration

	// Serialize RPC calls - one request at a time to ensure correct response routing
	callSem  chan struct{}
	respChan chan *protowire.KaspadMessage

	// Context for graceful shutdown
	ctx    context.Context
	cancel context.CancelFunc
}

// NewClient creates a new kaspad RPC client.
func NewClient(address string, logger *zap.Logger) (*Client, error) {
	conn, err := grpc.NewClient(address,
		grpc.WithTransportCredentials(insecure.NewCredentials()),
		grpc.WithDefaultCallOptions(grpc.MaxCallRecvMsgSize(64*1024*1024)),
	)
	if err != nil {
		return nil, fmt.Errorf("failed to connect to kaspad: %w", err)
	}

	ctx, cancel := context.WithCancel(context.Background())

	client := &Client{
		conn:            conn,
		logger:          logger,
		ctx:             ctx,
		cancel:          cancel,
		responseTimeout: 10 * time.Second,
		callSem:         make(chan struct{}, 1),
		// respChan is created fresh for each request in send()
	}

	// Start the reconnect loop immediately. A grpc.NewClient connection is lazy,
	// so constructing a ClientConn does not prove that the node is reachable.
	go client.receiveLoop()

	return client, nil
}

func waitForReady(ctx context.Context, conn *grpc.ClientConn) error {
	conn.Connect()
	for {
		state := conn.GetState()
		if state == connectivity.Ready {
			return nil
		}
		if state == connectivity.Shutdown {
			return fmt.Errorf("gRPC connection shut down before becoming ready")
		}
		if !conn.WaitForStateChange(ctx, state) {
			return fmt.Errorf("timed out waiting for gRPC transport readiness")
		}
	}
}

func (c *Client) connect() error {
	ctx, cancel := context.WithTimeout(c.ctx, 5*time.Second)
	defer cancel()
	if err := waitForReady(ctx, c.conn); err != nil {
		return fmt.Errorf("kaspad transport is not ready: %w", err)
	}

	rpcClient := protowire.NewRPCClient(c.conn)
	// Give each stream its own cancellation boundary. A timed-out request must
	// poison only its stream so a late response can never be routed to a later call.
	streamCtx, streamCancel := context.WithCancel(c.ctx)
	stream, err := rpcClient.MessageStream(streamCtx)
	if err != nil {
		streamCancel()
		return fmt.Errorf("failed to create message stream: %w", err)
	}

	c.mu.Lock()
	if c.ctx.Err() != nil {
		c.mu.Unlock()
		streamCancel()
		return fmt.Errorf("client is shutting down")
	}
	oldStreamCancel := c.streamCancel
	c.stream = stream
	c.streamCancel = streamCancel
	c.respChan = nil
	c.connected = true
	c.connectionEpoch++
	c.mu.Unlock()

	if oldStreamCancel != nil {
		oldStreamCancel()
	}
	return nil
}

// Reconnect backoff after the RPC stream is lost: doubled after every failed attempt, bounded, reset on success.
var (
	reconnectMinBackoff = time.Second
	reconnectMaxBackoff = 30 * time.Second
)

func (c *Client) receiveLoop() {
	// Reusable timer to reduce GC pressure (vs time.After creating new timer each call)
	reconnectTimer := time.NewTimer(time.Second)
	reconnectTimer.Stop() // Start stopped, will be reset when needed
	defer reconnectTimer.Stop()
	backoff := reconnectMinBackoff

	for {
		// Check for shutdown signal
		select {
		case <-c.ctx.Done():
			c.logger.Debug("receiveLoop shutting down")
			return
		default:
		}

		c.mu.Lock()
		stream := c.stream
		connected := c.connected
		c.mu.Unlock()

		if !connected || stream == nil {
			// A ClientConn may be lazy or temporarily unavailable. Retry the
			// transport handshake rather than reporting a stream as connected
			// merely because NewStream returned a client-side handle.
			// Keep retrying until the node answers again, with bounded backoff.
			reconnectTimer.Reset(backoff)
			select {
			case <-c.ctx.Done():
				return
			case <-reconnectTimer.C:
			}
			// this backoff is the bound: do not also wait out gRPC's own channel backoff (up to 120s)
			c.conn.ResetConnectBackoff()
			if err := c.connect(); err != nil {
				backoff = min(2*backoff, reconnectMaxBackoff)
				c.logger.Warn("Failed to reconnect", zap.Error(err), zap.Duration("retry_in", backoff))
				continue
			}
			// a new connection epoch: readiness verifies the node's network and genesis again before using it
			c.logger.Info("Connected to kaspad", zap.Uint64("epoch", c.ConnectionEpoch()))
			backoff = reconnectMinBackoff
			continue
		}

		msg, err := stream.Recv()
		if err != nil {
			// Check if we're shutting down
			select {
			case <-c.ctx.Done():
				return
			default:
			}

			c.logger.Error("Failed to receive message", zap.Error(err))
			c.mu.Lock()
			c.connected = false
			c.respChan = nil
			streamCancel := c.streamCancel
			c.streamCancel = nil
			c.mu.Unlock()
			if streamCancel != nil {
				streamCancel()
			}
			// reconnect through the disconnected branch above (same first wait, then bounded backoff)
			continue
		}

		// Route response to waiting caller
		// Read respChan under mutex to get the current active channel
		c.mu.Lock()
		respChan := c.respChan
		c.mu.Unlock()

		if respChan != nil {
			select {
			case respChan <- msg:
				// Response delivered
			default:
				c.logger.Warn("Unexpected message received, no caller waiting")
			}
		}
	}
}

func (c *Client) send(ctx context.Context, msg *protowire.KaspadMessage) (*protowire.KaspadMessage, error) {
	if ctx == nil {
		return nil, fmt.Errorf("request context is nil")
	}

	select {
	case c.callSem <- struct{}{}:
	case <-ctx.Done():
		return nil, ctx.Err()
	case <-c.ctx.Done():
		return nil, fmt.Errorf("client shutting down")
	}
	if err := ctx.Err(); err != nil {
		<-c.callSem
		return nil, err
	}

	// After admission, the exchange owns the slot until it has drained the
	// response or retired the stream. The caller can stop waiting independently.
	type result struct {
		response *protowire.KaspadMessage
		err      error
	}
	done := make(chan result, 1)
	go func() {
		resp, err := c.exchange(msg)
		<-c.callSem
		done <- result{resp, err}
	}()

	select {
	case <-ctx.Done():
		return nil, ctx.Err()
	case r := <-done:
		if err := ctx.Err(); err != nil {
			return nil, err
		}
		return r.response, r.err
	}
}

func (c *Client) exchange(msg *protowire.KaspadMessage) (*protowire.KaspadMessage, error) {
	timeout := c.responseTimeout
	if timeout <= 0 {
		timeout = 10 * time.Second
	}
	callCtx, cancel := context.WithTimeout(c.ctx, timeout)
	defer cancel()
	respChan := make(chan *protowire.KaspadMessage, 1)

	c.mu.Lock()
	if !c.connected || c.stream == nil {
		c.mu.Unlock()
		return nil, fmt.Errorf("not connected to kaspad")
	}
	c.respChan = respChan
	stream := c.stream
	c.mu.Unlock()

	// The service deadline must also interrupt a blocked Send. Retire only
	// the stream used by this exchange so its late reply cannot be reused.
	stop := context.AfterFunc(callCtx, func() { c.resetStreamAfterFailedCall(respChan) })
	defer stop()
	if err := callCtx.Err(); err != nil {
		c.resetStreamAfterFailedCall(respChan)
		return nil, err
	}
	if err := stream.Send(msg); err != nil {
		c.resetStreamAfterFailedCall(respChan)
		if callErr := callCtx.Err(); callErr != nil {
			return nil, callErr
		}
		return nil, fmt.Errorf("failed to send message: %w", err)
	}

	select {
	case resp := <-respChan:
		if err := callCtx.Err(); err != nil {
			c.resetStreamAfterFailedCall(respChan)
			return nil, err
		}
		if !matchesResponse(msg, resp) {
			c.resetStreamAfterFailedCall(respChan)
			return nil, fmt.Errorf("unexpected response type")
		}
		c.clearResponseChannel(respChan)
		return resp, nil
	case <-callCtx.Done():
		c.resetStreamAfterFailedCall(respChan)
		return nil, callCtx.Err()
	case <-stream.Context().Done():
		c.resetStreamAfterFailedCall(respChan)
		if err := callCtx.Err(); err != nil {
			return nil, err
		}
		return nil, fmt.Errorf("kaspad stream closed")
	case <-c.ctx.Done():
		c.resetStreamAfterFailedCall(respChan)
		return nil, fmt.Errorf("client shutting down")
	}
}

// A wrong response cannot complete a drain: the actual reply may still arrive.
func matchesResponse(req, resp *protowire.KaspadMessage) bool {
	switch req.GetPayload().(type) {
	case *protowire.KaspadMessage_GetMempoolEntriesRequest:
		return resp.GetGetMempoolEntriesResponse() != nil
	case *protowire.KaspadMessage_EstimateNetworkHashesPerSecondRequest:
		return resp.GetEstimateNetworkHashesPerSecondResponse() != nil
	case *protowire.KaspadMessage_GetBlockDagInfoRequest:
		return resp.GetGetBlockDagInfoResponse() != nil
	case *protowire.KaspadMessage_GetServerInfoRequest:
		return resp.GetGetServerInfoResponse() != nil
	default:
		return false
	}
}

// clearResponseChannel detaches a completed request without disturbing a newer call.
func (c *Client) clearResponseChannel(respChan chan *protowire.KaspadMessage) {
	c.mu.Lock()
	if c.respChan == respChan {
		c.respChan = nil
	}
	c.mu.Unlock()
}

// resetStreamAfterFailedCall poisons the stream associated with a failed request.
// The stream is cancelled so a late response cannot be mistaken for a later RPC.
func (c *Client) resetStreamAfterFailedCall(respChan chan *protowire.KaspadMessage) {
	c.mu.Lock()
	if c.respChan != respChan {
		c.mu.Unlock()
		return
	}
	c.respChan = nil
	c.connected = false
	streamCancel := c.streamCancel
	c.streamCancel = nil
	c.mu.Unlock()

	if streamCancel != nil {
		streamCancel()
	}
}

// MempoolEntry represents a transaction in the mempool.
type MempoolEntry struct {
	TxID         string
	Fee          uint64
	Mass         uint64
	InputsCount  int
	OutputsCount int
	TotalAmount  uint64
	IsOrphan     bool
}

// GetMempoolEntries returns all transactions in the mempool.
func (c *Client) GetMempoolEntries(ctx context.Context) ([]MempoolEntry, error) {
	msg := &protowire.KaspadMessage{
		Payload: &protowire.KaspadMessage_GetMempoolEntriesRequest{
			GetMempoolEntriesRequest: &protowire.GetMempoolEntriesRequestMessage{
				IncludeOrphanPool:     false,
				FilterTransactionPool: false,
			},
		},
	}

	resp, err := c.send(ctx, msg)
	if err != nil {
		return nil, err
	}

	entriesResp := resp.GetGetMempoolEntriesResponse()
	if entriesResp == nil {
		return nil, fmt.Errorf("unexpected response type")
	}

	if entriesResp.Error != nil {
		return nil, fmt.Errorf("kaspad error: %s", entriesResp.Error.Message)
	}

	entries := make([]MempoolEntry, 0, len(entriesResp.Entries))
	for _, e := range entriesResp.Entries {
		tx := e.Transaction
		if tx == nil {
			continue
		}

		var totalAmount uint64
		for _, out := range tx.Outputs {
			totalAmount += out.Amount
		}

		// Calculate mass from transaction size (simplified)
		mass := uint64(len(tx.Inputs)*148 + len(tx.Outputs)*34 + 10)

		// Safely get transaction ID (VerboseData may be nil)
		txID := ""
		if tx.VerboseData != nil {
			txID = tx.VerboseData.GetTransactionId()
		}

		entries = append(entries, MempoolEntry{
			TxID:         txID,
			Fee:          e.Fee,
			Mass:         mass,
			InputsCount:  len(tx.Inputs),
			OutputsCount: len(tx.Outputs),
			TotalAmount:  totalAmount,
			IsOrphan:     e.IsOrphan,
		})
	}

	return entries, nil
}

// GetMempoolSize returns the number of transactions in the mempool.
func (c *Client) GetMempoolSize(ctx context.Context) (int, error) {
	entries, err := c.GetMempoolEntries(ctx)
	if err != nil {
		return 0, err
	}
	return len(entries), nil
}

// GetNetworkHashRate returns the estimated network hash rate.
func networkHashRateRequest(windowSize uint32) *protowire.KaspadMessage {
	return &protowire.KaspadMessage{
		Payload: &protowire.KaspadMessage_EstimateNetworkHashesPerSecondRequest{
			EstimateNetworkHashesPerSecondRequest: &protowire.EstimateNetworkHashesPerSecondRequestMessage{
				WindowSize: windowSize,
				StartHash: "",
			},
		},
	}
}

func parseNetworkHashRate(resp *protowire.KaspadMessage) (uint64, error) {
	if resp == nil { return 0, fmt.Errorf("empty response") }
	rate := resp.GetEstimateNetworkHashesPerSecondResponse()
	if rate == nil { return 0, fmt.Errorf("unexpected response type") }
	if rate.Error != nil { return 0, fmt.Errorf("kaspad error: %s", rate.Error.Message) }
	return rate.NetworkHashesPerSecond, nil
}

func (c *Client) GetNetworkHashRate(ctx context.Context, windowSize uint32) (uint64, error) {
	resp, err := c.send(ctx, networkHashRateRequest(windowSize))
	if err != nil { return 0, err }
	return parseNetworkHashRate(resp)
}

// GetVerifiedNetworkHashRate samples the same estimator on a separate RPC
// stream. Cancelling an optional metric cannot retire the readiness stream.
// Identity and the estimate are observed on this one stream, not inferred
// from another connection.
func (c *Client) GetVerifiedNetworkHashRate(ctx context.Context, network, genesis string, windowSize uint32) (uint64, error) {
	if network == "" || genesis == "" { return 0, fmt.Errorf("node identity unavailable") }
	ctx, cancel := context.WithCancel(ctx)
	defer cancel()
	stream, err := protowire.NewRPCClient(c.conn).MessageStream(ctx)
	if err != nil { return 0, err }
	defer stream.CloseSend()
	request := func(msg *protowire.KaspadMessage) (*protowire.KaspadMessage, error) {
		if err := stream.Send(msg); err != nil { return nil, err }
		return stream.Recv()
	}
	server, err := request(serverInfoRequest())
	if err != nil { return 0, err }
	dag, err := request(&protowire.KaspadMessage{Payload: &protowire.KaspadMessage_GetBlockDagInfoRequest{
		GetBlockDagInfoRequest: &protowire.GetBlockDagInfoRequestMessage{},
	}})
	if err != nil { return 0, err }
	if _, err := verifiedNodeDAA(dag.GetGetBlockDagInfoResponse(), server.GetGetServerInfoResponse(), network, genesis); err != nil { return 0, err }
	resp, err := request(networkHashRateRequest(windowSize))
	if err != nil { return 0, err }
	return parseNetworkHashRate(resp)
}

func (c *Client) getBlockDagInfo(ctx context.Context) (*protowire.GetBlockDagInfoResponseMessage, error) {
	resp, err := c.send(ctx, &protowire.KaspadMessage{
		Payload: &protowire.KaspadMessage_GetBlockDagInfoRequest{
			GetBlockDagInfoRequest: &protowire.GetBlockDagInfoRequestMessage{},
		},
	})
	if err != nil {
		return nil, err
	}
	info := resp.GetGetBlockDagInfoResponse()
	if info == nil {
		return nil, fmt.Errorf("unexpected response type")
	}
	if info.Error != nil {
		return nil, fmt.Errorf("kaspad error: %s", info.Error.Message)
	}
	return info, nil
}

// GetVirtualDAAScore observes freshness only; it does not verify the node's identity.
func (c *Client) GetVirtualDAAScore(ctx context.Context) (uint64, error) {
	info, err := c.getBlockDagInfo(ctx)
	if err != nil {
		return 0, err
	}
	return info.VirtualDaaScore, nil
}

// ConnectionEpoch identifies a connected RPC stream; zero means disconnected.
func (c *Client) ConnectionEpoch() uint64 {
	c.mu.Lock()
	defer c.mu.Unlock()
	if !c.connected || c.stream == nil {
		return 0
	}
	return c.connectionEpoch
}

// GetVerifiedVirtualDAAScore uses the API's own RPC connection and the configured genesis.
// Reject any reconnection between the identity and freshness observations.
func (c *Client) GetVerifiedVirtualDAAScore(ctx context.Context, network, genesis string, epoch uint64) (uint64, error) {
	if network == "" || genesis == "" || epoch == 0 || c.ConnectionEpoch() != epoch {
		return 0, fmt.Errorf("node identity unavailable")
	}
	resp, err := c.send(ctx, serverInfoRequest())
	if err != nil {
		return 0, err
	}
	info, err := c.getBlockDagInfo(ctx)
	if err != nil {
		return 0, err
	}
	if c.ConnectionEpoch() != epoch {
		return 0, fmt.Errorf("node connection changed during verification")
	}
	return verifiedNodeDAA(info, resp.GetGetServerInfoResponse(), network, genesis)
}

// PqAdmissionContract is the node admission contract this API release serves (2: bounded signed native payload). A node
// on another contract, older or newer, is another network for this release.
const PqAdmissionContract = 2

func serverInfoRequest() *protowire.KaspadMessage {
	return &protowire.KaspadMessage{Payload: &protowire.KaspadMessage_GetServerInfoRequest{
		GetServerInfoRequest: &protowire.GetServerInfoRequestMessage{},
	}}
}

// verifiedNodeDAA accepts the node's virtual DAA score only when the node reports the configured network and, in
// getServerInfo, a PQ identity whose Genesis is the configured one under the payment contract this API serves. That
// identity is the node's configuration and survives pruning; the Genesis block itself does not on a non-archival node
// (#131). The chain id must be present but is not compared: the API is configured with the Genesis only, and the
// indexer and preflight compare the chain id against the bundle profile.
func verifiedNodeDAA(info *protowire.GetBlockDagInfoResponseMessage, server *protowire.GetServerInfoResponseMessage, network, genesis string) (uint64, error) {
	if network == "" || genesis == "" || info == nil || info.Error != nil || info.NetworkName != network {
		return 0, fmt.Errorf("node network identity mismatch")
	}
	if server == nil || server.Error != nil || server.PqChainId == nil || *server.PqChainId == "" || server.GenesisHash == nil ||
		server.PqPaymentVersion == nil {
		return 0, fmt.Errorf("node reports no PQ chain identity")
	}
	if !strings.EqualFold(*server.GenesisHash, genesis) || *server.PqPaymentVersion != PqAdmissionContract {
		return 0, fmt.Errorf("node genesis identity mismatch")
	}
	return info.VirtualDaaScore, nil
}

// Close closes the connection to kaspad.
func (c *Client) Close() error {
	// Signal receiveLoop to stop
	c.cancel()

	c.mu.Lock()
	c.connected = false
	c.mu.Unlock()

	return c.conn.Close()
}

// IsConnected returns true if the client is connected to kaspad.
func (c *Client) IsConnected() bool {
	c.mu.Lock()
	defer c.mu.Unlock()
	return c.connected
}
