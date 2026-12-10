package kaspad

import (
	"context"
	"fmt"
	"sync"
	"time"

	"go.uber.org/zap"
	"google.golang.org/grpc"
	"google.golang.org/grpc/credentials/insecure"

	"github.com/qaspa-org/qaspa/services/api/internal/platform/kaspad/protowire"
)

// Client provides access to kaspad RPC.
// Uses synchronous request-response model: only one RPC call at a time.
type Client struct {
	conn   *grpc.ClientConn
	stream protowire.RPC_MessageStreamClient
	logger *zap.Logger

	mu              sync.Mutex
	connected       bool
	connectionEpoch uint64

	// Serialize RPC calls - one request at a time to ensure correct response routing
	callMu   sync.Mutex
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
		conn:   conn,
		logger: logger,
		ctx:    ctx,
		cancel: cancel,
		// respChan is created fresh for each request in send()
	}

	if err := client.connect(); err != nil {
		cancel()
		conn.Close()
		return nil, err
	}

	go client.receiveLoop()

	return client, nil
}

func (c *Client) connect() error {
	rpcClient := protowire.NewRPCClient(c.conn)
	// Use client context so stream is cancelled when client is closed
	stream, err := rpcClient.MessageStream(c.ctx)
	if err != nil {
		return fmt.Errorf("failed to create message stream: %w", err)
	}

	c.mu.Lock()
	c.stream = stream
	c.connected = true
	c.connectionEpoch++
	c.mu.Unlock()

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
			// Disconnected: retry until the node answers again. A failed attempt used to leave the client
			// disconnected for good (readiness stayed node_chain unverified until the API was restarted).
			// Use context-aware sleep to allow graceful shutdown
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
			c.logger.Info("Reconnected to kaspad")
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
			c.mu.Unlock()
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

func (c *Client) send(msg *protowire.KaspadMessage) (*protowire.KaspadMessage, error) {
	// Serialize RPC calls - only one request at a time
	c.callMu.Lock()
	defer c.callMu.Unlock()

	// Create fresh channel for this request to prevent stale responses
	respChan := make(chan *protowire.KaspadMessage, 1)

	c.mu.Lock()
	if !c.connected || c.stream == nil {
		c.mu.Unlock()
		return nil, fmt.Errorf("not connected to kaspad")
	}
	c.respChan = respChan // Set active response channel
	stream := c.stream
	c.mu.Unlock()

	if err := stream.Send(msg); err != nil {
		return nil, fmt.Errorf("failed to send message: %w", err)
	}

	select {
	case resp := <-respChan:
		return resp, nil
	case <-c.ctx.Done():
		return nil, fmt.Errorf("client shutting down")
	case <-time.After(10 * time.Second):
		return nil, fmt.Errorf("timeout waiting for response")
	}
	// After timeout, respChan goes out of scope and any late response
	// will be sent to the old (orphaned) channel, preventing stale data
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

	resp, err := c.send(msg)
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
func (c *Client) GetNetworkHashRate(ctx context.Context, windowSize uint32) (uint64, error) {
	msg := &protowire.KaspadMessage{
		Payload: &protowire.KaspadMessage_EstimateNetworkHashesPerSecondRequest{
			EstimateNetworkHashesPerSecondRequest: &protowire.EstimateNetworkHashesPerSecondRequestMessage{
				WindowSize: windowSize,
				StartHash:  "", // Empty = from tip
			},
		},
	}

	resp, err := c.send(msg)
	if err != nil {
		return 0, err
	}

	hashRateResp := resp.GetEstimateNetworkHashesPerSecondResponse()
	if hashRateResp == nil {
		return 0, fmt.Errorf("unexpected response type")
	}

	if hashRateResp.Error != nil {
		return 0, fmt.Errorf("kaspad error: %s", hashRateResp.Error.Message)
	}

	return hashRateResp.NetworkHashesPerSecond, nil
}

func (c *Client) getBlockDagInfo() (*protowire.GetBlockDagInfoResponseMessage, error) {
	resp, err := c.send(&protowire.KaspadMessage{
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
	info, err := c.getBlockDagInfo()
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
	resp, err := c.send(&protowire.KaspadMessage{
		Payload: &protowire.KaspadMessage_GetBlockRequest{
			GetBlockRequest: &protowire.GetBlockRequestMessage{Hash: genesis, IncludeTransactions: false},
		},
	})
	if err != nil {
		return 0, err
	}
	info, err := c.getBlockDagInfo()
	if err != nil {
		return 0, err
	}
	if c.ConnectionEpoch() != epoch {
		return 0, fmt.Errorf("node connection changed during verification")
	}
	return verifiedNodeDAA(info, resp.GetGetBlockResponse(), network, genesis)
}

func verifiedNodeDAA(info *protowire.GetBlockDagInfoResponseMessage, genesisResponse *protowire.GetBlockResponseMessage, network, genesis string) (uint64, error) {
	if network == "" || genesis == "" || info == nil || info.Error != nil || info.NetworkName != network {
		return 0, fmt.Errorf("node network identity mismatch")
	}
	if genesisResponse == nil || genesisResponse.Error != nil || genesisResponse.Block == nil {
		return 0, fmt.Errorf("expected genesis unavailable")
	}
	block := genesisResponse.Block
	if block.Header == nil || len(block.Header.Parents) != 0 || block.VerboseData == nil || block.VerboseData.Hash != genesis {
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
