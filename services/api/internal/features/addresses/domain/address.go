package domain

// Balance represents an address balance.
type Balance struct {
	Address string
	Balance uint64
}

// UTXO represents an unspent transaction output.
type UTXO struct {
	TransactionID string
	Index         int
	Amount        uint64
	ScriptType    string
	Script        []byte
	ScriptVersion uint16
	IsCoinbase    bool
	BlockDAAScore uint64
}

// AddressTransaction represents a transaction for an address.
type AddressTransaction struct {
	TransactionID string
	BlockHash     string
	BlockDAAScore uint64
	BlockTime     int64
	Received      uint64 // sompi this transaction paid to the address
	Spent         uint64 // sompi of the address's outputs this transaction spent
}
