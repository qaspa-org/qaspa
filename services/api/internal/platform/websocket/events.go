package websocket

import "github.com/qaspa-org/qaspa/services/api/internal/shared/types"

// Room represents a subscription channel
type Room string

const (
	RoomBlocks     Room = "blocks"
	RoomStealth    Room = "stealth"
	RoomCoinSupply Room = "coinsupply"
	RoomBlockDAG   Room = "blockdag"
	RoomBlueScore  Room = "bluescore"
	RoomMempool    Room = "mempool"
)

// Event names matching frontend expectations
const (
	EventNewBlock            = "new-block"
	EventVirtualChainChanged = "virtual-chain-changed"
	EventStealthStats        = "stealth-stats"
	EventLastBlocks          = "last-blocks"
	EventCoinSupply          = "coin-supply"
	EventMempoolSize         = "mempool-size"
)

// BlockEvent represents a new block notification
type BlockEvent struct {
	BlockHash          string          `json:"block_hash"`
	DAAScore           uint64          `json:"daaScore"`
	BlueScore          uint64          `json:"blueScore"`
	Timestamp          int64           `json:"timestamp"`
	TxCount            int             `json:"txCount"`
	IsChainBlock       bool            `json:"isChainBlock"`
	Difficulty         float64         `json:"difficulty"`
	StealthOutputCount int             `json:"stealthOutputCount"`
	StealthAmount      types.Sompi     `json:"stealthAmount"`
	TotalAmount        types.Sompi     `json:"totalAmount"`
	Txs                []TxSummary     `json:"txs"`
}

// TxSummary represents a transaction in a block event
type TxSummary struct {
	TxID    string     `json:"txId"`
	Outputs []TxOutput `json:"outputs"`
}

// TxOutput represents a transaction output
type TxOutput struct {
	Address   *string `json:"address"`
	Amount    types.Sompi `json:"amount"`
	IsStealth bool    `json:"isStealth"`
}

// StealthStatsEvent represents stealth statistics update
type StealthStatsEvent struct {
	PeriodStartDAA      uint64 `json:"periodStartDaa"`
	TotalStealthOutputs int    `json:"totalStealthOutputs"`
	TotalStealthAmount  types.Sompi `json:"totalStealthAmount"`
	BlockCount          int    `json:"blockCount"`
}

// MempoolEvent represents mempool size update
type MempoolEvent struct {
	Size int `json:"size"`
}

// Broadcaster defines the interface for emitting events to clients
// Following Interface Segregation Principle - small, focused interface
type Broadcaster interface {
	// BroadcastToRoom sends an event to all clients in a room
	BroadcastToRoom(room Room, event string, data interface{})

	// BroadcastToAll sends an event to all connected clients
	BroadcastToAll(event string, data interface{})
}

// EventSource defines the interface for components that produce events
// Allows Dependency Inversion - high-level modules depend on abstractions
type EventSource interface {
	// Subscribe registers a broadcaster to receive events
	Subscribe(broadcaster Broadcaster)
}
