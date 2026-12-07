package http

import (
	"encoding/hex"

	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/domain"
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
)

// BalanceDTO represents balance response.
type BalanceDTO struct {
	Address string      `json:"address"`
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
	Outpoint  OutpointDTO  `json:"outpoint"`
	UTXOEntry UTXOEntryDTO `json:"utxoEntry"`
}

// OutpointDTO represents outpoint reference.
type OutpointDTO struct {
	TransactionID string `json:"transactionId"`
	Index         int    `json:"index"`
}

// UTXOEntryDTO represents UTXO entry data. scriptPublicKey has the node's shape (version + script hex); scriptType
// is the stored class label.
type UTXOEntryDTO struct {
	Amount          types.Sompi        `json:"amount"`
	ScriptPublicKey ScriptPublicKeyDTO `json:"scriptPublicKey"`
	ScriptType      string             `json:"scriptType"`
	BlockDAAScore   uint64             `json:"blockDaaScore"`
	IsCoinbase      bool               `json:"isCoinbase"`
}

// ScriptPublicKeyDTO is an output script: its version and its bytes as hex.
type ScriptPublicKeyDTO struct {
	Version         uint16 `json:"version"`
	ScriptPublicKey string `json:"scriptPublicKey"`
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
				ScriptPublicKey: ScriptPublicKeyDTO{Version: u.ScriptVersion, ScriptPublicKey: hex.EncodeToString(u.Script)},
				ScriptType:      u.ScriptType,
				BlockDAAScore:   u.BlockDAAScore,
				IsCoinbase:      u.IsCoinbase,
			},
		}
	}
	return dtos
}

// AddressTxDTO represents address transaction response.
type AddressTxDTO struct {
	TransactionID string      `json:"transactionId"`
	BlockDAAScore uint64      `json:"blockDaaScore"`
	BlockTime     int64       `json:"blockTime"`
	Received      types.Sompi `json:"received"` // paid to the address by this transaction
	Spent         types.Sompi `json:"spent"`    // the address's outputs spent by this transaction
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
			Received:      types.Sompi(t.Received),
			Spent:         types.Sompi(t.Spent),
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
