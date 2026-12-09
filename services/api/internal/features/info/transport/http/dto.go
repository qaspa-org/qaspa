package http

// BlockDAGDTO represents block DAG response.
type BlockDAGDTO struct {
	NetworkName         string   `json:"networkName"`
	BlockCount          string   `json:"blockCount"`
	HeaderCount         string   `json:"headerCount"`
	TipHashes           []string `json:"tipHashes"`
	Difficulty          float64  `json:"difficulty"`
	PastMedianTime      string   `json:"pastMedianTime"`
	VirtualParentHashes []string `json:"virtualParentHashes"`
	PruningPointHash    string   `json:"pruningPointHash"`
	VirtualDAAScore     string   `json:"virtualDaaScore"`
}

// CoinSupplyDTO represents coin supply response.
type CoinSupplyDTO struct {
	MaxSompi          string `json:"maxSompi"`
	CirculatingSompi  string `json:"circulatingSompi"`
	MaxSupply         int64  `json:"maxSupply"`
	CirculatingSupply int64  `json:"circulatingSupply"`
}

// NetworkDTO represents network response.
type NetworkDTO struct {
	NetworkName     string  `json:"networkName"`
	ServerVersion   string  `json:"serverVersion"`
	IsUtxoIndexed   bool    `json:"isUtxoIndexed"`
	IsSynced        bool    `json:"isSynced"`
	VirtualDAAScore string  `json:"virtualDaaScore"`
	TPS             float64 `json:"tps,omitempty"`
	BPS             float64 `json:"bps,omitempty"`
	MempoolSize     int     `json:"mempoolSize,omitempty"`
	Difficulty      float64 `json:"difficulty,omitempty"`
	Hashrate        string  `json:"hashrate,omitempty"`
}

// HalvingDTO represents halving info response.
type HalvingDTO struct {
	NextHalvingTimestamp int64   `json:"nextHalvingTimestamp"`
	NextHalvingDate      string  `json:"nextHalvingDate"`
	NextHalvingAmount    float64 `json:"nextHalvingAmount"`
}

// BlockRewardDTO represents block reward response.
type BlockRewardDTO struct {
	BlockReward string `json:"blockreward"`
}

// MarketDataPriceDTO represents price in different currencies.
type MarketDataPriceDTO struct {
	USD *float64 `json:"usd,omitempty"`
}

// MarketDataDTO represents market data response (CoinGecko compatible format).
type MarketDataDTO struct {
	Available                bool                `json:"available"`
	CurrentPrice             *MarketDataPriceDTO `json:"current_price,omitempty"`
	PriceChangePercentage24h *float64            `json:"price_change_percentage_24h,omitempty"`
	MarketCap                *float64            `json:"market_cap,omitempty"`
	TotalVolume              *float64            `json:"total_volume,omitempty"`
	CirculatingSupply        *float64            `json:"circulating_supply,omitempty"`
}

// FeeEstimateBucketDTO represents fee rates for different priority levels.
type FeeEstimateBucketDTO struct {
	Low    float64 `json:"low"`
	Normal float64 `json:"normal"`
	High   float64 `json:"high"`
}

// FeeEstimateDTO represents fee estimate response.
type FeeEstimateDTO struct {
	PriorityBucket FeeEstimateBucketDTO `json:"priority_bucket"`
	MempoolSize    int                  `json:"mempool_size"`
	LastUpdated    string               `json:"last_updated"`
}

// HashRateDTO represents network hash rate response.
type HashRateDTO struct {
	Available         bool    `json:"available"`
	HashRate          uint64  `json:"hashrate,omitempty"`
	HashRateFormatted string  `json:"hashrate_formatted,omitempty"`
	Difficulty        float64 `json:"difficulty,omitempty"`
	WindowSize        uint32  `json:"window_size,omitempty"`
	LastUpdated       string  `json:"last_updated,omitempty"`
}
