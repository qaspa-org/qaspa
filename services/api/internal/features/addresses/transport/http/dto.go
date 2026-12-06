package http

import (
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/domain"
)

// BalanceDTO represents balance response.
type BalanceDTO struct {
	Address string `json:"address"`
	Balance types.Sompi `json:"balance"`
}

// BalanceToDTO converts domain Balance to DTO.
func BalanceToDTO(b *domain.Balance) *BalanceDTO {
	return &BalanceDTO{
		Address: b.Address,
		Balance: types.Sompi(b.Balance),
	}
}

// UTXODTO represents UTXO response.
type UTXODTO struct {
	Outpoint OutpointDTO `json:"outpoint"`
	UTXOEntry UTXOEntryDTO `json:"utxoEntry"`
}

// OutpointDTO represents outpoint reference.
type OutpointDTO struct {
	TransactionID string `json:"transactionId"`
	Index         int    `json:"index"`
}

// UTXOEntryDTO represents UTXO entry data.
type UTXOEntryDTO struct {
	Amount          types.Sompi `json:"amount"`
	ScriptPublicKey string `json:"scriptPublicKey"`
	BlockDAAScore   uint64 `json:"blockDaaScore"`
	IsCoinbase      bool   `json:"isCoinbase"`
}

// UTXOListDTO represents list of UTXOs.
type UTXOListDTO struct {
	UTXOs []UTXODTO `json:"utxos"`
	Total int       `json:"total"`
}

// UTXOsToDTO converts domain UTXOs to DTOs.
func UTXOsToDTO(utxos []domain.UTXO) []UTXODTO {
	dtos := make([]UTXODTO, len(utxos))
	for i, u := range utxos {
		dtos[i] = UTXODTO{
			Outpoint: OutpointDTO{
				TransactionID: u.TransactionID,
				Index:         u.Index,
			},
			UTXOEntry: UTXOEntryDTO{
				Amount:          types.Sompi(u.Amount),
				ScriptPublicKey: u.ScriptType,
				BlockDAAScore:   u.BlockDAAScore,
				IsCoinbase:      u.IsCoinbase,
			},
		}
	}
	return dtos
}

// AddressTxDTO represents address transaction response.
type AddressTxDTO struct {
	TransactionID string `json:"transactionId"`
	BlockDAAScore uint64 `json:"blockDaaScore"`
	BlockTime     int64  `json:"blockTime"`
	IsInput       bool   `json:"isInput"`
	Amount        types.Sompi `json:"amount"`
}

// AddressTxListDTO represents list of address transactions.
type AddressTxListDTO struct {
	Transactions []AddressTxDTO `json:"transactions"`
	Total        int            `json:"total"`
}

// AddressTxsToDTO converts domain AddressTransactions to DTOs.
func AddressTxsToDTO(txs []domain.AddressTransaction) []AddressTxDTO {
	dtos := make([]AddressTxDTO, len(txs))
	for i, t := range txs {
		dtos[i] = AddressTxDTO{
			TransactionID: t.TransactionID,
			BlockDAAScore: t.BlockDAAScore,
			BlockTime:     t.BlockTime,
			IsInput:       t.IsInput,
			Amount:        types.Sompi(t.Amount),
		}
	}
	return dtos
}

// TransactionCountDTO represents transaction count response.
type TransactionCountDTO struct {
	Total         int  `json:"total"`
	LimitExceeded bool `json:"limit_exceeded"`
}

// MaxTransactionCountLimit is the maximum count the API will accurately report.
const MaxTransactionCountLimit = 100000
