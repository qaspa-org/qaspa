package http

import (
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
	"encoding/hex"
	"fmt"

	"github.com/qaspa-org/qaspa/services/api/internal/features/transactions/domain"
)

// TransactionDTO represents transaction response DTO (snake_case for API compatibility).
type TransactionDTO struct {
	SubnetworkID             string         `json:"subnetwork_id"`
	TransactionID            string         `json:"transaction_id"`
	Hash                     string         `json:"hash"`
	Mass                     string         `json:"mass"`
	Payload                  string         `json:"payload"`
	PayloadAvailable         bool           `json:"payload_available"`
	BlockHash                []string       `json:"block_hash"`
	BlockTime                int64          `json:"block_time"`
	IsAccepted               bool           `json:"is_accepted"`
	AcceptingBlockHash       *string        `json:"accepting_block_hash"`
	AcceptingBlockBlueScore  *uint64        `json:"accepting_block_blue_score"`
	AcceptingBlockTime       *int64         `json:"accepting_block_time"`
	Inputs                   []TxInputDTO   `json:"inputs"`
	Outputs                  []TxOutputDTO  `json:"outputs"`
}

// TxInputDTO represents transaction input DTO.
type TxInputDTO struct {
	TransactionID             string                  `json:"transaction_id"`
	Index                     int                     `json:"index"`
	PreviousOutpointHash      string                  `json:"previous_outpoint_hash"`
	PreviousOutpointIndex     string                  `json:"previous_outpoint_index"`
	PreviousOutpointResolved  *PreviousOutpointDTO    `json:"previous_outpoint_resolved,omitempty"`
	PreviousOutpointAddress   *string                 `json:"previous_outpoint_address,omitempty"`
	PreviousOutpointAmount    *types.Sompi                 `json:"previous_outpoint_amount,omitempty"`
	SignatureScript           string                  `json:"signature_script"`
	SigOpCount                string                  `json:"sig_op_count"`
}

// PreviousOutpointDTO represents resolved previous outpoint.
type PreviousOutpointDTO struct {
	TransactionID            string  `json:"transaction_id"`
	Index                    int     `json:"index"`
	Amount                   types.Sompi `json:"amount"`
	ScriptPublicKey          string  `json:"script_public_key"`
	ScriptVersion            uint16  `json:"script_version"`
	ScriptPublicKeyAddress   *string `json:"script_public_key_address"`
	ScriptPublicKeyType      string  `json:"script_public_key_type"`
	AcceptingBlockHash       *string `json:"accepting_block_hash,omitempty"`
}

// TxOutputDTO represents transaction output DTO.
type TxOutputDTO struct {
	TransactionID            string         `json:"transaction_id"`
	Index                    int            `json:"index"`
	Amount                   types.Sompi    `json:"amount"`
	ScriptPublicKey          string         `json:"script_public_key"`
	ScriptVersion            uint16         `json:"script_version"`
	ScriptPublicKeyAddress   *string        `json:"script_public_key_address"`
	ScriptPublicKeyType      string         `json:"script_public_key_type"`
	AcceptingBlockHash       *string        `json:"accepting_block_hash,omitempty"`
	// IsSpent is the indexed selected-chain state: an accepted transaction spends this output. A reorg that removes
	// the spender clears it (the indexer writer, services/indexer/rust, process_virtual_chain.rs).
	IsSpent                  bool           `json:"is_spent"`
	SpendingTransactionID    *string        `json:"spending_transaction_id,omitempty"`
	StealthData              *StealthDataDTO `json:"stealth_data,omitempty"`
}

// StealthDataDTO represents stealth output data.
type StealthDataDTO struct {
	ViewTag           int    `json:"view_tag"`
	EphemeralPubkey   string `json:"ephemeral_pubkey"`
	DestinationPubkey string `json:"destination_pubkey"`
	AnchorHint        string `json:"anchor_hint,omitempty"`
}

// TransactionCountDTO represents transaction count response.
type TransactionCountDTO struct {
	Total    int64 `json:"total"`
	Coinbase int64 `json:"coinbase"`
	Regular  int64 `json:"regular"`
}

// DailyTransactionCountDTO represents daily transaction count for history.
type DailyTransactionCountDTO struct {
	Date      string `json:"date"`
	Timestamp int64  `json:"timestamp"`
	Total     int64  `json:"total"`
	Regular   int64  `json:"regular"`
	Coinbase  int64  `json:"coinbase"`
}

// TransactionCountHistoryDTO represents transaction count history response.
type TransactionCountHistoryDTO struct {
	Counts []DailyTransactionCountDTO `json:"counts"`
	Days   int                        `json:"days"`
}

// TransactionToDTO converts domain Transaction to DTO.
func TransactionToDTO(tx *domain.Transaction) *TransactionDTO {
	inputs := make([]TxInputDTO, len(tx.Inputs))
	for i, in := range tx.Inputs {
		input := TxInputDTO{
			TransactionID:         tx.TransactionID,
			Index:                 i,
			PreviousOutpointHash:  in.PreviousOutpointHash,
			PreviousOutpointIndex: fmt.Sprintf("%d", in.PreviousOutpointIndex),
			SignatureScript:       hex.EncodeToString(in.SignatureScript),
			SigOpCount:            fmt.Sprintf("%d", in.SigOpCount),
		}

		if in.PreviousOutpointAddress != nil {
			input.PreviousOutpointAddress = in.PreviousOutpointAddress
		}
		if in.PreviousOutpointAmount != nil {
			amt := types.Sompi(*in.PreviousOutpointAmount)
			input.PreviousOutpointAmount = &amt
		}

		// Add resolved outpoint if available
		if in.PreviousOutpointAmount != nil {
			input.PreviousOutpointResolved = &PreviousOutpointDTO{
				TransactionID:          in.PreviousOutpointHash,
				Index:                  in.PreviousOutpointIndex,
				Amount:                 types.Sompi(*in.PreviousOutpointAmount),
				ScriptPublicKey:        hex.EncodeToString(in.PreviousOutpointScript),
				ScriptVersion:          in.PreviousOutpointScriptVersion,
				ScriptPublicKeyAddress: in.PreviousOutpointAddress,
				ScriptPublicKeyType:    in.PreviousOutpointScriptType,
			}
		}

		inputs[i] = input
	}

	outputs := make([]TxOutputDTO, len(tx.Outputs))
	for i, out := range tx.Outputs {
		output := TxOutputDTO{
			TransactionID:          tx.TransactionID,
			Index:                  i,
			Amount:                 types.Sompi(out.Amount),
			ScriptPublicKey:        hex.EncodeToString(out.ScriptPublicKey),
			ScriptVersion:          out.ScriptVersion,
			ScriptPublicKeyAddress: out.ScriptPublicKeyAddress,
			ScriptPublicKeyType:    out.ScriptType,
			AcceptingBlockHash:     tx.AcceptingBlockHash,
			IsSpent:                out.IsSpent,
			SpendingTransactionID:  out.SpendingTxID,
		}

		// Add stealth data if present
		if out.StealthData != nil {
			output.StealthData = &StealthDataDTO{
				ViewTag:           out.StealthData.ViewTag,
				EphemeralPubkey:   out.StealthData.EphemeralPubkey,
				DestinationPubkey: out.StealthData.DestinationPubkey,
				AnchorHint:        out.StealthData.AnchorHint,
			}
		}

		outputs[i] = output
	}

	blockHashes := tx.BlockHashes
	if blockHashes == nil {
		blockHashes = []string{}
	}

	dto := &TransactionDTO{
		SubnetworkID:     tx.SubnetworkID,
		TransactionID:    tx.TransactionID,
		Hash:             tx.Hash,
		Mass:             fmt.Sprintf("%d", tx.Mass),
		Payload:          tx.Payload,
		PayloadAvailable: tx.PayloadAvailable,
		BlockHash:        blockHashes,
		BlockTime:        tx.BlockTime.UnixMilli(),
		IsAccepted:       tx.IsAccepted,
		Inputs:           inputs,
		Outputs:          outputs,
	}

	if tx.AcceptingBlockHash != nil {
		dto.AcceptingBlockHash = tx.AcceptingBlockHash
	}
	if tx.AcceptingBlockBlueScore != nil {
		dto.AcceptingBlockBlueScore = tx.AcceptingBlockBlueScore
	}
	if tx.AcceptingBlockTime != nil {
		acceptingTime := tx.AcceptingBlockTime.UnixMilli()
		dto.AcceptingBlockTime = &acceptingTime
	}

	return dto
}
