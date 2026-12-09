package domain

// BlockDAGInfo represents block DAG information.
type BlockDAGInfo struct {
	NetworkName          string
	BlockCount           uint64
	HeaderCount          uint64
	TipHashes            []string
	Difficulty           float64
	PastMedianTime       int64
	VirtualParentHashes  []string
	PruningPointHash     string
	VirtualDAAScore      uint64
}

// CoinSupply represents coin supply information.
type CoinSupply struct {
	MaxSompi              uint64
	CirculatingSompi      uint64
}

// NetworkInfo represents network information.
type NetworkInfo struct {
	NetworkName    string
	ServerVersion  string
	IsUtxoIndexed  bool
	IsSynced       bool
	VirtualDAAScore uint64
}

// HashRate represents network hash rate information.
type HashRate struct {
	HashRate    uint64
	Difficulty  float64
	WindowSize  uint32
}
