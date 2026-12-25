package http

// BlockDAGDTO contains indexed observations; it is not a virtual-state RPC response.
type BlockDAGDTO struct {
	NetworkName             string  `json:"networkName,omitempty"`
	Source                  string  `json:"source"`
	BlockCount              string  `json:"blockCount"`
	IndexedChainBlockHash   string  `json:"indexedChainBlockHash,omitempty"`
	IndexedChainDAAScore    *string `json:"indexedChainDaaScore,omitempty"`
	Difficulty              float64 `json:"difficulty,omitempty"`
	IndexedPruningPointHash string  `json:"indexedPruningPointHash,omitempty"`
	ReadinessEndpoint       string  `json:"readinessEndpoint"`
}

// CoinSupplyDTO represents coin supply response.
type CoinSupplyDTO struct {
	CirculatingSompi          string `json:"circulatingSompi"`
	CirculatingSupply         int64  `json:"circulatingSupply"`
	CirculatingSupplyRounding string `json:"circulatingSupplyRounding"`
	MaxSupplyAvailable        bool   `json:"maxSupplyAvailable"`
	Source                    string `json:"source"`
	ReadinessEndpoint         string `json:"readinessEndpoint"`
}

// UnavailableDTO does not replace unknown facts with zero or inherited defaults.
type UnavailableDTO struct {
	Available         bool   `json:"available"`
	Reason            string `json:"reason"`
	ReadinessEndpoint string `json:"readinessEndpoint,omitempty"`
}

// NetworkInfoDTO names the indexed binding without inventing live node status.
type NetworkInfoDTO struct {
	UnavailableDTO
	NetworkName string `json:"networkName,omitempty"`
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
	Available      bool                 `json:"available"`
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
