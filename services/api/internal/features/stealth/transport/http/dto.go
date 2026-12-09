package http

import (
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
	"github.com/qaspa-org/qaspa/services/api/internal/features/stealth/domain"
)

// ViewTagDTO represents view tag output DTO (snake_case for API).
type ViewTagDTO struct {
	TransactionID     string `json:"transaction_id"`
	OutputIndex       int    `json:"output_index"`
	ViewTag           uint8  `json:"view_tag"`
	EphemeralPubkey   string `json:"ephemeral_pubkey"`
	DestinationPubkey string `json:"destination_pubkey"`
	Amount            types.Sompi `json:"amount"`
	IsCoinbase        bool   `json:"is_coinbase"`
	AnchorHint        string `json:"anchor_hint,omitempty"`
}

// ViewTagListDTO represents GET /blocks/:hash/view-tags response.
type ViewTagListDTO struct {
	BlockHash      string       `json:"block_hash"`
	BlockDAAScore  uint64       `json:"block_daa_score"`
	StealthOutputs []ViewTagDTO `json:"stealth_outputs"`
	TotalCount     int          `json:"total_count"`
}

// ViewTagsToDTO converts domain ViewTagOutputs to DTOs.
func ViewTagsToDTO(outputs []domain.ViewTagOutput) []ViewTagDTO {
	dtos := make([]ViewTagDTO, len(outputs))
	for i, o := range outputs {
		dtos[i] = ViewTagDTO{
			TransactionID:     o.TransactionID,
			OutputIndex:       o.OutputIndex,
			ViewTag:           o.ViewTag,
			EphemeralPubkey:   o.EphemeralPubkey,
			DestinationPubkey: o.DestinationPubkey,
			Amount:            types.Sompi(o.Amount),
			IsCoinbase:        o.IsCoinbase,
			AnchorHint:        o.AnchorHint,
		}
	}
	return dtos
}

// StealthOutputDTO represents stealth output DTO (snake_case for API).
type StealthOutputDTO struct {
	TransactionID     string `json:"transaction_id"`
	OutputIndex       int    `json:"output_index"`
	ViewTag           uint8  `json:"view_tag"`
	EphemeralPubkey   string `json:"ephemeral_pubkey"`
	DestinationPubkey string `json:"destination_pubkey"`
	Amount            types.Sompi `json:"amount"`
	BlockHash         string `json:"block_hash"`
	BlockDAAScore     uint64 `json:"block_daa_score"`
	BlockTime         int64  `json:"block_time"`
	AnchorHint        string `json:"anchor_hint,omitempty"`
	IsCoinbase        bool   `json:"is_coinbase"`
	IsSpent           bool   `json:"is_spent"`
}

// StealthOutputListDTO represents GET /stealth/outputs response.
type StealthOutputListDTO struct {
	Outputs    []StealthOutputDTO `json:"outputs"`
	NextCursor string             `json:"next_cursor,omitempty"`
}

// StealthOutputsToDTO converts domain StealthOutputs to DTOs.
func StealthOutputsToDTO(outputs []domain.StealthOutput) []StealthOutputDTO {
	dtos := make([]StealthOutputDTO, len(outputs))
	for i, o := range outputs {
		anchorHint := ""
		if o.AnchorHint != nil {
			anchorHint = *o.AnchorHint
		}
		dtos[i] = StealthOutputDTO{
			TransactionID:     o.TransactionID,
			OutputIndex:       o.OutputIndex,
			ViewTag:           o.ViewTag,
			EphemeralPubkey:   o.EphemeralPubkey,
			DestinationPubkey: o.DestinationPubkey,
			Amount:            types.Sompi(o.Amount),
			BlockHash:         o.BlockHash,
			BlockDAAScore:     o.BlockDAAScore,
			BlockTime:         o.BlockTime,
			AnchorHint:        anchorHint,
			IsCoinbase:        o.IsCoinbase,
			IsSpent:           o.IsSpent,
		}
	}
	return dtos
}

// ScanResultDTO represents GET /stealth/scan response.
type ScanResultDTO struct {
	Outputs      []StealthOutputDTO `json:"outputs"`
	LastDAAScore uint64             `json:"last_daa_score"`
	HasMore      bool               `json:"has_more"`
	NextCursor   string             `json:"next_cursor,omitempty"`
}

// StatsDTO represents GET /stealth/stats response.
type StatsDTO struct {
	TotalOutputs       int64  `json:"total_outputs"`
	TotalUnspent       int64  `json:"total_unspent"`
	TotalAmountSompi   types.Sompi `json:"total_amount_sompi"`
	UnspentAmountSompi types.Sompi `json:"unspent_amount_sompi"`
}
