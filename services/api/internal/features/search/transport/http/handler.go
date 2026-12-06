package http

import (
	"errors"
	"fmt"
	"net/http"

	"github.com/go-chi/chi/v5"
	"go.uber.org/zap"

	"github.com/qaspa-org/qaspa/services/api/internal/features/search/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/search/domain"
	"github.com/qaspa-org/qaspa/services/api/internal/platform/httpserver"
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"

	blocksDomain "github.com/qaspa-org/qaspa/services/api/internal/features/blocks/domain"
	blocksHttp "github.com/qaspa-org/qaspa/services/api/internal/features/blocks/transport/http"
	txDomain "github.com/qaspa-org/qaspa/services/api/internal/features/transactions/domain"
	txHttp "github.com/qaspa-org/qaspa/services/api/internal/features/transactions/transport/http"
)

// Handler handles search HTTP requests.
type Handler struct {
	search *app.SearchUseCase
	logger *zap.Logger
}

// NewHandler creates a new search Handler.
func NewHandler(search *app.SearchUseCase, logger *zap.Logger) *Handler {
	if logger == nil {
		logger = zap.NewNop()
	}
	return &Handler{search: search, logger: logger}
}

// RegisterRoutes registers search routes.
func (h *Handler) RegisterRoutes(r chi.Router) {
	r.Get("/search", h.Search)
}

// Search handles universal search requests.
func (h *Handler) Search(w http.ResponseWriter, r *http.Request) {
	query := r.URL.Query().Get("q")

	result, err := h.search.Execute(r.Context(), app.SearchInput{Query: query})

	if errors.Is(err, domain.ErrQueryRequired) {
		httpserver.BadRequest(w, "Query parameter 'q' is required")
		return
	}
	if errors.Is(err, domain.ErrInvalidQueryFormat) {
		httpserver.BadRequest(w, "Invalid query format. Expected: block hash (64 hex), transaction ID, or address (kaspa:/qaspa:)")
		return
	}
	if errors.Is(err, domain.ErrStealthAddress) {
		httpserver.BadRequest(w, "Stealth addresses are not searchable")
		return
	}
	if errors.Is(err, domain.ErrNotFound) {
		httpserver.NotFound(w, "No results found for query")
		return
	}
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	dto, err := h.toDTO(result)
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}
	httpserver.JSON(w, http.StatusOK, dto)
}

func (h *Handler) toDTO(r *domain.SearchResult) (*SearchResultDTO, error) {
	dto := &SearchResultDTO{Type: string(r.Type)}

	switch r.Type {
	case domain.SearchResultBlock:
		block, ok := r.Block.(*blocksDomain.Block)
		if !ok {
			h.logger.Error("unexpected block type in search result",
				zap.String("type", fmt.Sprintf("%T", r.Block)))
			return nil, fmt.Errorf("internal error: unexpected block type")
		}
		dto.Block = blocksHttp.BlockToDTO(block)

	case domain.SearchResultTransaction:
		tx, ok := r.Transaction.(*txDomain.Transaction)
		if !ok {
			h.logger.Error("unexpected transaction type in search result",
				zap.String("type", fmt.Sprintf("%T", r.Transaction)))
			return nil, fmt.Errorf("internal error: unexpected transaction type")
		}
		dto.Transaction = txHttp.TransactionToDTO(tx)

	case domain.SearchResultAddress:
		if r.Address == nil {
			h.logger.Error("nil address in search result")
			return nil, fmt.Errorf("internal error: nil address")
		}
		dto.Address = &AddressInfoDTO{
			Address:          r.Address.Address,
			Balance:          types.Sompi(r.Address.Balance),
			TransactionCount: r.Address.TransactionCount,
		}
	}

	return dto, nil
}
