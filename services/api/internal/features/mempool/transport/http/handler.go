package http

import (
	"net/http"
	"strconv"

	"github.com/go-chi/chi/v5"

	"github.com/qaspa-org/qaspa/services/api/internal/features/mempool/app"
	"github.com/qaspa-org/qaspa/services/api/internal/platform/httpserver"
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
)

// Handler handles HTTP requests for mempool.
type Handler struct {
	getMempool *app.GetMempoolUseCase
}

// NewHandler creates a new mempool HTTP handler.
func NewHandler(getMempool *app.GetMempoolUseCase) *Handler {
	return &Handler{
		getMempool: getMempool,
	}
}

// RegisterRoutes registers mempool routes.
// Note: fee-estimate is handled by /info/fee-estimate for unified access
func (h *Handler) RegisterRoutes(r chi.Router) {
	r.Get("/mempool/transactions", h.GetTransactions)
	r.Get("/mempool/size", h.GetSize)
}

// GetTransactions handles GET /mempool/transactions.
func (h *Handler) GetTransactions(w http.ResponseWriter, r *http.Request) {
	ctx := r.Context()

	// Parse query parameters
	limit := 100
	if l := r.URL.Query().Get("limit"); l != "" {
		if parsed, err := strconv.Atoi(l); err == nil && parsed > 0 && parsed <= 1000 {
			limit = parsed
		}
	}

	sortBy := r.URL.Query().Get("sort")
	switch sortBy {
	case "fee_rate", "fee", "amount":
		// Valid sort options
	default:
		sortBy = "fee_rate"
	}

	order := r.URL.Query().Get("order")
	switch order {
	case "asc", "desc":
		// Valid order options
	default:
		order = "desc"
	}

	info, err := h.getMempool.Execute(ctx, limit, sortBy, order)
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	// Convert to DTO
	dto := MempoolInfoDTO{
		Size:         info.Size,
		TotalFees:    types.Sompi(info.TotalFees),
		Transactions: make([]MempoolTransactionDTO, len(info.Transactions)),
		LastUpdated:  info.LastUpdated,
	}

	for i, tx := range info.Transactions {
		dto.Transactions[i] = MempoolTransactionDTO{
			TxID:         tx.TxID,
			Fee:          types.Sompi(tx.Fee),
			Mass:         tx.Mass,
			FeeRate:      tx.FeeRate,
			InputsCount:  tx.InputsCount,
			OutputsCount: tx.OutputsCount,
			TotalAmount:  types.Sompi(tx.TotalAmount),
			IsOrphan:     tx.IsOrphan,
			ReceivedAt:   tx.ReceivedAt,
		}
	}

	httpserver.JSON(w, http.StatusOK, dto)
}

// GetSize handles GET /mempool/size.
func (h *Handler) GetSize(w http.ResponseWriter, r *http.Request) {
	ctx := r.Context()

	info, err := h.getMempool.Execute(ctx, 1, "", "")
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	httpserver.JSON(w, http.StatusOK, map[string]int{
		"size": info.Size,
	})
}
