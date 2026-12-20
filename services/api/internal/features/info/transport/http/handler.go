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
// Optional dependency - when nil, estimates are unavailable.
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
// Returns mempool-based estimates when available; no synthetic empty-mempool fallback.
func (h *Handler) GetFeeEstimate(w http.ResponseWriter, r *http.Request) {
	// Try mempool-based estimation if available
	if h.feeEstimator != nil {
		estimate, err := h.feeEstimator.Execute(r.Context())
		if err != nil {
			h.logger.Warn("Fee estimation from mempool unavailable",
				zap.Error(err))
		} else if estimate != nil {
			dto := FeeEstimateDTO{
				Available: true,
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

	httpserver.JSON(w, http.StatusOK, UnavailableDTO{Reason: "fee-estimate-unavailable"})
}

// GetBlockDAG handles GET /info/blockdag.
func (h *Handler) GetBlockDAG(w http.ResponseWriter, r *http.Request) {
	info, err := h.getBlockDAG.Execute(r.Context())
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	dto := BlockDAGDTO{
		NetworkName:             info.NetworkName,
		Source:                  "index",
		BlockCount:              fmt.Sprintf("%d", info.BlockCount),
		IndexedChainBlockHash:   info.IndexedChainBlockHash,
		Difficulty:              info.Difficulty,
		IndexedPruningPointHash: info.PruningPointHash,
		ReadinessEndpoint:       "/ready",
	}
	if info.IndexedChainDAAScore != nil {
		daa := fmt.Sprintf("%d", *info.IndexedChainDAAScore)
		dto.IndexedChainDAAScore = &daa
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
		CirculatingSompi:          fmt.Sprintf("%d", supply.CirculatingSompi),
		CirculatingSupply:         int64(supply.CirculatingSompi / sompiPerKAS),
		CirculatingSupplyRounding: "floor-whole-coins",
		MaxSupplyAvailable:        false,
		Source:                    "indexed-utxos",
		ReadinessEndpoint:         "/ready",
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
// The transaction amount limit is not the selected network's total emission.
func (h *Handler) GetTotalSupply(w http.ResponseWriter, _ *http.Request) {
	httpserver.JSON(w, http.StatusOK, UnavailableDTO{Reason: "selected-network-total-emission-unavailable"})
}

// GetNetwork handles GET /info/network. The existing /ready contract owns
// configured chain identity, coverage and live node/index freshness.
func (h *Handler) GetNetwork(w http.ResponseWriter, r *http.Request) {
	dto := NetworkInfoDTO{UnavailableDTO: UnavailableDTO{
		Reason: "node-network-info-unavailable", ReadinessEndpoint: "/ready",
	}}
	if h.getNetwork != nil {
		info, err := h.getNetwork.Execute(r.Context())
		if err != nil {
			httpserver.InternalError(w, err)
			return
		}
		dto.NetworkName = info.NetworkName
	}
	httpserver.JSON(w, http.StatusOK, dto)
}

// GetHalving handles GET /info/halving. No duplicate Go emission calendar is maintained.
func (h *Handler) GetHalving(w http.ResponseWriter, _ *http.Request) {
	httpserver.JSON(w, http.StatusOK, UnavailableDTO{Reason: "selected-network-emission-calendar-unavailable"})
}

// GetBlockReward handles GET /info/blockreward. Circulating UTXOs cannot determine
// a block's subsidy or its DAG reward allocation.
func (h *Handler) GetBlockReward(w http.ResponseWriter, _ *http.Request) {
	httpserver.JSON(w, http.StatusOK, UnavailableDTO{Reason: "selected-network-block-reward-unavailable"})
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
