package http

import (
	"context"
	"fmt"
	"net/http"
	"time"

	"github.com/go-chi/chi/v5"
	"go.uber.org/zap"

	"github.com/qaspa-org/qaspa/services/api/internal/features/info/app"
	"github.com/qaspa-org/qaspa/services/api/internal/platform/httpserver"
)

// FeeEstimateResult represents fee estimation data.
// Defined locally to avoid cross-feature dependency on mempool/domain.
type FeeEstimateResult struct {
	Low         float64
	Normal      float64
	High        float64
	MempoolSize int
	LastUpdated time.Time
}

// FeeEstimator provides fee estimation from mempool.
// Optional dependency - when nil, sensible defaults are used.
type FeeEstimator interface {
	Execute(ctx context.Context) (*FeeEstimateResult, error)
}

// Handler handles HTTP requests for info.
type Handler struct {
	getBlockDAG   *app.GetBlockDAGUseCase
	getCoinSupply *app.GetCoinSupplyUseCase
	getNetwork    *app.GetNetworkUseCase
	getHashRate   *app.GetHashRateUseCase
	feeEstimator  FeeEstimator
	logger        *zap.Logger
}

// NewHandler creates a new info HTTP handler.
// feeEstimator and getHashRate are optional - pass nil if kaspad is not connected.
func NewHandler(
	getBlockDAG *app.GetBlockDAGUseCase,
	getCoinSupply *app.GetCoinSupplyUseCase,
	getNetwork *app.GetNetworkUseCase,
	getHashRate *app.GetHashRateUseCase,
	feeEstimator FeeEstimator,
	logger *zap.Logger,
) *Handler {
	return &Handler{
		getBlockDAG:   getBlockDAG,
		getCoinSupply: getCoinSupply,
		getNetwork:    getNetwork,
		getHashRate:   getHashRate,
		feeEstimator:  feeEstimator,
		logger:        logger,
	}
}

// RegisterRoutes registers info routes.
func (h *Handler) RegisterRoutes(r chi.Router) {
	r.Get("/info/blockdag", h.GetBlockDAG)
	r.Get("/info/coinsupply", h.GetCoinSupply)
	r.Get("/info/coinsupply/circulating", h.GetCirculatingSupply)
	r.Get("/info/coinsupply/total", h.GetTotalSupply)
	r.Get("/info/network", h.GetNetwork)
	r.Get("/info/halving", h.GetHalving)
	r.Get("/info/blockreward", h.GetBlockReward)
	r.Get("/info/market-data", h.GetMarketData)
	r.Get("/info/fee-estimate", h.GetFeeEstimate)
	r.Get("/info/hashrate", h.GetHashRate)
}

// GetFeeEstimate handles GET /info/fee-estimate.
// Returns real mempool-based estimates if kaspad is connected,
// otherwise returns sensible defaults for Kaspa-style networks.
func (h *Handler) GetFeeEstimate(w http.ResponseWriter, r *http.Request) {
	// Try mempool-based estimation if available
	if h.feeEstimator != nil {
		estimate, err := h.feeEstimator.Execute(r.Context())
		if err != nil {
			h.logger.Warn("Fee estimation from mempool failed, using defaults",
				zap.Error(err))
			// Fall through to defaults
		} else {
			dto := FeeEstimateDTO{
				PriorityBucket: FeeEstimateBucketDTO{
					Low:    estimate.Low,
					Normal: estimate.Normal,
					High:   estimate.High,
				},
				MempoolSize: estimate.MempoolSize,
				LastUpdated: estimate.LastUpdated.Format(time.RFC3339),
			}
			httpserver.JSON(w, http.StatusOK, dto)
			return
		}
	}

	// Fallback: sensible defaults for Kaspa-style networks.
	// With ~10 blocks/second, mempool is almost always empty,
	// so minimum fee rate (1 sompi/gram) is almost always sufficient.
	dto := FeeEstimateDTO{
		PriorityBucket: FeeEstimateBucketDTO{
			Low:    1.0,
			Normal: 1.0,
			High:   1.0,
		},
		MempoolSize: 0,
		LastUpdated: time.Now().UTC().Format(time.RFC3339),
	}
	httpserver.JSON(w, http.StatusOK, dto)
}

// GetBlockDAG handles GET /info/blockdag.
func (h *Handler) GetBlockDAG(w http.ResponseWriter, r *http.Request) {
	info, err := h.getBlockDAG.Execute(r.Context())
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	dto := BlockDAGDTO{
		NetworkName:         info.NetworkName,
		BlockCount:          fmt.Sprintf("%d", info.BlockCount),
		HeaderCount:         fmt.Sprintf("%d", info.HeaderCount),
		TipHashes:           ensureStringSlice(info.TipHashes),
		Difficulty:          info.Difficulty,
		PastMedianTime:      fmt.Sprintf("%d", info.PastMedianTime),
		VirtualParentHashes: ensureStringSlice(info.VirtualParentHashes),
		PruningPointHash:    info.PruningPointHash,
		VirtualDAAScore:     fmt.Sprintf("%d", info.VirtualDAAScore),
	}

	httpserver.JSON(w, http.StatusOK, dto)
}

// GetCoinSupply handles GET /info/coinsupply.
func (h *Handler) GetCoinSupply(w http.ResponseWriter, r *http.Request) {
	supply, err := h.getCoinSupply.Execute(r.Context())
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	const sompiPerKAS = 100000000
	dto := CoinSupplyDTO{
		MaxSompi:          fmt.Sprintf("%d", supply.MaxSompi),
		CirculatingSompi:  fmt.Sprintf("%d", supply.CirculatingSompi),
		MaxSupply:         int64(supply.MaxSompi / sompiPerKAS),
		CirculatingSupply: int64(supply.CirculatingSompi / sompiPerKAS),
	}

	httpserver.JSON(w, http.StatusOK, dto)
}

// GetCirculatingSupply handles GET /info/coinsupply/circulating.
func (h *Handler) GetCirculatingSupply(w http.ResponseWriter, r *http.Request) {
	supply, err := h.getCoinSupply.Execute(r.Context())
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	httpserver.PlainText(w, http.StatusOK, fmt.Sprintf("%d", supply.CirculatingSompi))
}

// GetTotalSupply handles GET /info/coinsupply/total.
func (h *Handler) GetTotalSupply(w http.ResponseWriter, r *http.Request) {
	supply, err := h.getCoinSupply.Execute(r.Context())
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	httpserver.PlainText(w, http.StatusOK, fmt.Sprintf("%d", supply.MaxSompi))
}

// GetNetwork handles GET /info/network.
func (h *Handler) GetNetwork(w http.ResponseWriter, r *http.Request) {
	info, err := h.getNetwork.Execute(r.Context())
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	dto := NetworkDTO{
		NetworkName:     info.NetworkName,
		ServerVersion:   info.ServerVersion,
		IsUtxoIndexed:   info.IsUtxoIndexed,
		IsSynced:        info.IsSynced,
		VirtualDAAScore: fmt.Sprintf("%d", info.VirtualDAAScore),
	}

	httpserver.JSON(w, http.StatusOK, dto)
}

// GetHalving handles GET /info/halving.
// TODO: Consider moving these network constants to config for easier testnet/mainnet switching:
// - deflationaryPhaseDAAScore, halvingInterval, initialReward
func (h *Handler) GetHalving(w http.ResponseWriter, r *http.Request) {
	// Get current DAA score
	blockdag, err := h.getBlockDAG.Execute(r.Context())
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	// Network emission constants (Kaspa/Qaspa)
	const deflationaryPhaseDAAScore uint64 = 15778800 // DAA score when deflationary phase started
	const halvingInterval uint64 = 31536000           // Halving interval (~1 year in seconds)
	const initialReward uint64 = 5000000000           // Initial block reward in sompi (50 KAS)

	currentDAAScore := blockdag.VirtualDAAScore
	var nextHalvingDAAScore uint64
	var currentReward uint64 = initialReward

	if currentDAAScore < deflationaryPhaseDAAScore {
		// Before deflationary phase
		nextHalvingDAAScore = deflationaryPhaseDAAScore
	} else {
		// Calculate current halving number
		elapsed := currentDAAScore - deflationaryPhaseDAAScore
		currentHalving := elapsed / halvingInterval
		nextHalvingDAAScore = deflationaryPhaseDAAScore + (currentHalving+1)*halvingInterval

		// Calculate current reward after halvings
		for i := uint64(0); i < currentHalving && i < 64; i++ {
			currentReward = currentReward / 2
			if currentReward < 1 {
				currentReward = 1
				break
			}
		}
	}

	// Calculate next halving amount (reward after next halving)
	nextHalvingAmount := currentReward / 2
	if nextHalvingAmount < 1 {
		nextHalvingAmount = 1
	}

	// DAA score is approximately 1 per second, estimate timestamp
	secondsUntilHalving := nextHalvingDAAScore - currentDAAScore
	nextHalvingTimestamp := uint64(0)
	nextHalvingDate := "N/A"

	if secondsUntilHalving > 0 && secondsUntilHalving < 315360000 { // < 10 years sanity check
		nowUnix := time.Now().Unix()
		nextHalvingTimestamp = uint64(nowUnix) + secondsUntilHalving
		nextHalvingTime := time.Unix(int64(nextHalvingTimestamp), 0)
		nextHalvingDate = nextHalvingTime.Format("Jan 2006")
	}

	dto := HalvingDTO{
		NextHalvingTimestamp: int64(nextHalvingTimestamp),
		NextHalvingDate:      nextHalvingDate,
		NextHalvingAmount:    float64(nextHalvingAmount) / 100000000, // Convert to KAS
	}

	httpserver.JSON(w, http.StatusOK, dto)
}

// GetBlockReward handles GET /info/blockreward.
func (h *Handler) GetBlockReward(w http.ResponseWriter, r *http.Request) {
	// Qaspa block reward - same as Kaspa initially 50 QAS
	// This is a simplified version - actual reward depends on DAA score
	supply, err := h.getCoinSupply.Execute(r.Context())
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	// Calculate approximate block reward based on emission schedule
	// Initial reward is 50 QAS (50 * 10^8 sompi)
	reward := uint64(5000000000) // 50 QAS in sompi

	// Halving every ~1 year (approximately every 31,536,000 seconds / 1 second per block)
	// Simplified: check circulating vs max and estimate current reward
	if supply.CirculatingSompi > 0 {
		// Very simplified halving estimation
		halvings := supply.CirculatingSompi / (supply.MaxSompi / 10)
		for i := uint64(0); i < halvings && i < 10; i++ {
			reward = reward / 2
		}
		if reward < 1 {
			reward = 1
		}
	}

	dto := BlockRewardDTO{
		BlockReward: fmt.Sprintf("%d", reward),
	}
	httpserver.JSON(w, http.StatusOK, dto)
}

// GetMarketData handles GET /info/market-data.
func (h *Handler) GetMarketData(w http.ResponseWriter, _ *http.Request) {
	// For testnet, return empty market data (no price data available)
	// In production, this would fetch from CoinGecko or similar
	// Available: false explicitly signals to frontend that data is unavailable (vs an error)
	dto := MarketDataDTO{
		Available:                false,
		CurrentPrice:             nil,
		PriceChangePercentage24h: nil,
		MarketCap:                nil,
		TotalVolume:              nil,
		CirculatingSupply:        nil,
	}
	httpserver.JSON(w, http.StatusOK, dto)
}

// GetHashRate handles GET /info/hashrate.
// Returns estimated network hash rate from kaspad.
func (h *Handler) GetHashRate(w http.ResponseWriter, r *http.Request) {
	if h.getHashRate == nil {
		dto := HashRateDTO{
			Available: false,
		}
		httpserver.JSON(w, http.StatusOK, dto)
		return
	}

	hashRateInfo, err := h.getHashRate.Execute(r.Context())
	if err != nil {
		h.logger.Warn("Failed to get network hash rate", zap.Error(err))
		dto := HashRateDTO{
			Available: false,
		}
		httpserver.JSON(w, http.StatusOK, dto)
		return
	}

	dto := HashRateDTO{
		Available:         true,
		HashRate:          hashRateInfo.HashRate,
		HashRateFormatted: formatHashRate(hashRateInfo.HashRate),
		Difficulty:        hashRateInfo.Difficulty,
		WindowSize:        hashRateInfo.WindowSize,
		LastUpdated:       time.Now().UTC().Format(time.RFC3339),
	}
	httpserver.JSON(w, http.StatusOK, dto)
}

// formatHashRate formats hash rate to human readable format.
func formatHashRate(hashRate uint64) string {
	const (
		kilo = 1000
		mega = kilo * 1000
		giga = mega * 1000
		tera = giga * 1000
		peta = tera * 1000
		exa  = peta * 1000
	)

	switch {
	case hashRate >= exa:
		return fmt.Sprintf("%.2f EH/s", float64(hashRate)/float64(exa))
	case hashRate >= peta:
		return fmt.Sprintf("%.2f PH/s", float64(hashRate)/float64(peta))
	case hashRate >= tera:
		return fmt.Sprintf("%.2f TH/s", float64(hashRate)/float64(tera))
	case hashRate >= giga:
		return fmt.Sprintf("%.2f GH/s", float64(hashRate)/float64(giga))
	case hashRate >= mega:
		return fmt.Sprintf("%.2f MH/s", float64(hashRate)/float64(mega))
	case hashRate >= kilo:
		return fmt.Sprintf("%.2f KH/s", float64(hashRate)/float64(kilo))
	default:
		return fmt.Sprintf("%d H/s", hashRate)
	}
}

func ensureStringSlice(s []string) []string {
	if s == nil {
		return []string{}
	}
	return s
}
