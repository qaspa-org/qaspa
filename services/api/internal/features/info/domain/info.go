package domain

// BlockDAGInfo represents indexed observations, not the node's virtual state.
type BlockDAGInfo struct {
	NetworkName           string
	BlockCount            uint64
	IndexedChainBlockHash string
	IndexedChainDAAScore  *uint64
	Difficulty            float64
	PruningPointHash      string
}

// CoinSupply represents coin supply information.
type CoinSupply struct {
	CirculatingSompi uint64
}

// NetworkInfo represents network information.
type NetworkInfo struct {
	NetworkName     string
	ServerVersion   string
	IsUtxoIndexed   bool
	IsSynced        bool
	VirtualDAAScore uint64
}

// HashRate represents network hash rate information.
type HashRate struct {
	HashRate   uint64
	Difficulty float64
	WindowSize uint32
}
