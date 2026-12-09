package http

import (
	"time"

	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
)

// MempoolTransactionDTO represents a mempool transaction in API response.
type MempoolTransactionDTO struct {
	TxID         string      `json:"transaction_id"`
	Fee          types.Sompi `json:"fee"`
	Mass         uint64      `json:"mass"`
	FeeRate      float64     `json:"fee_rate"`
	InputsCount  int         `json:"inputs_count"`
	OutputsCount int         `json:"outputs_count"`
	TotalAmount  types.Sompi `json:"total_amount"`
	IsOrphan     bool        `json:"is_orphan,omitempty"`
	ReceivedAt   time.Time   `json:"received_at"`
}

// MempoolInfoDTO represents mempool info in API response.
type MempoolInfoDTO struct {
	Size         int                     `json:"size"`
	TotalFees    types.Sompi             `json:"total_fees"`
	Transactions []MempoolTransactionDTO `json:"transactions"`
	LastUpdated  time.Time               `json:"last_updated"`
}
