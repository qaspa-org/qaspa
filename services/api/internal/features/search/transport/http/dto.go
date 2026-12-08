package http

import (
	blocksHttp "github.com/qaspa-org/qaspa/services/api/internal/features/blocks/transport/http"
	txHttp "github.com/qaspa-org/qaspa/services/api/internal/features/transactions/transport/http"
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
)

// SearchResultDTO represents search result response.
type SearchResultDTO struct {
	Type        string                 `json:"type"`
	Block       *blocksHttp.BlockDTO   `json:"block,omitempty"`
	Transaction *txHttp.TransactionDTO `json:"transaction,omitempty"`
	Address     *AddressInfoDTO        `json:"address,omitempty"`
}

// AddressInfoDTO represents address information for search results.
type AddressInfoDTO struct {
	Address          string      `json:"address"`
	Balance          types.Sompi `json:"balance"`
	TransactionCount int         `json:"transactionCount"`
}
