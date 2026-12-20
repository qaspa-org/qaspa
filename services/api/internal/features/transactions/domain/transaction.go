package domain

import "time"

// Transaction represents a blockchain transaction.
type Transaction struct {
	TransactionID           string
	Hash                    string
	Version                 uint16
	LockTime                uint64
	SubnetworkID            string
	Gas                     uint64
	Payload                 string // lowercase hex; empty when absent or known empty
	PayloadAvailable        bool   // distinguishes SQL NULL from a known empty payload
	Mass                    uint64
	IsAccepted              bool
	AcceptingBlockHash      *string
	AcceptingBlockBlueScore *uint64
	AcceptingBlockTime      *time.Time
	BlockTime               time.Time
	BlockHashes             []string
	Inputs                  []TxInput
	Outputs                 []TxOutput
}

// TxInput represents a transaction input.
type TxInput struct {
	Index                   int
	PreviousOutpointHash    string
	PreviousOutpointIndex   int
	SignatureScript         []byte
	SigOpCount              int
	Sequence                uint64
	PreviousOutpointAmount  *uint64
	PreviousOutpointAddress *string
	// set together with PreviousOutpointAmount when the previous output is indexed
	PreviousOutpointScript        []byte
	PreviousOutpointScriptVersion uint16
	PreviousOutpointScriptType    string
}

// TxOutput represents a transaction output.
type TxOutput struct {
	Index                  int
	Amount                 uint64
	ScriptPublicKey        []byte
	ScriptVersion          uint16
	ScriptType             string
	ScriptPublicKeyAddress *string
	IsSpent                bool
	SpendingTxID           *string
	SpendingInputIndex     *int
	StealthData            *StealthData
}

// StealthData represents stealth output data.
type StealthData struct {
	ViewTag           int
	EphemeralPubkey   string
	DestinationPubkey string
	AnchorHint        string
}

// IsCoinbase returns true if transaction is a coinbase.
func (t *Transaction) IsCoinbase() bool {
	return t.SubnetworkID == "0100000000000000000000000000000000000000"
}

// TotalInputAmount returns sum of all input amounts (if resolved).
func (t *Transaction) TotalInputAmount() uint64 {
	var total uint64
	for _, input := range t.Inputs {
		if input.PreviousOutpointAmount != nil {
			total += *input.PreviousOutpointAmount
		}
	}
	return total
}

// TotalOutputAmount returns sum of all output amounts.
func (t *Transaction) TotalOutputAmount() uint64 {
	var total uint64
	for _, output := range t.Outputs {
		total += output.Amount
	}
	return total
}
