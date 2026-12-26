package http

import (
	"encoding/json"
	"errors"
	"net/http"
	"time"

	"github.com/go-chi/chi/v5"

	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/adapters/postgres"
	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/domain"
	"github.com/qaspa-org/qaspa/services/api/internal/platform/httpserver"
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
)

// Handler handles HTTP requests for addresses.
type Handler struct {
	getBalance     *app.GetBalanceUseCase
	searchBalances *app.SearchBalancesUseCase
	getUtxos       *app.GetUtxosUseCase
	getTxs         *app.GetTransactionsUseCase
	getTxCount     *app.GetTransactionCountUseCase
	repo           *postgres.Repository
}

// NewHandler creates a new addresses HTTP handler.
func NewHandler(
	getBalance *app.GetBalanceUseCase,
	searchBalances *app.SearchBalancesUseCase,
	getUtxos *app.GetUtxosUseCase,
	getTxs *app.GetTransactionsUseCase,
	getTxCount *app.GetTransactionCountUseCase,
	repo *postgres.Repository,
) *Handler {
	return &Handler{
		getBalance:     getBalance,
		searchBalances: searchBalances,
		getUtxos:       getUtxos,
		getTxs:         getTxs,
		getTxCount:     getTxCount,
		repo:           repo,
	}
}

// RegisterRoutes registers address routes.
func (h *Handler) RegisterRoutes(r chi.Router) {
	r.Get("/addresses/top", h.GetTopAddresses)
	r.Get("/addresses/distribution", h.GetDistribution)
	r.Get("/addresses/names", h.GetNames)
	r.Post("/addresses/balances", h.SearchBalances)
	r.Get("/addresses/{addr}/balance", h.GetBalance)
	r.Get("/addresses/{addr}/utxos", h.GetUTXOs)
	r.Get("/addresses/{addr}/full-transactions", h.GetTransactions)
	r.Get("/addresses/{addr}/transactions-count", h.GetTransactionCount)
}

// GetTopAddresses handles GET /addresses/top.
func (h *Handler) GetTopAddresses(w http.ResponseWriter, r *http.Request) {
	topAddresses, err := h.repo.GetTopAddresses(r.Context(), 1000)
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	ranking := make([]map[string]interface{}, len(topAddresses))
	for i, addr := range topAddresses {
		ranking[i] = map[string]interface{}{
			"rank":    i,
			"address": addr.Address,
			"amount":  types.Sompi(addr.Amount), // exact sompi, decimal string
		}
	}

	response := []map[string]interface{}{
		{
			"timestamp": time.Now().Unix(),
			"ranking":   ranking,
		},
	}
	httpserver.JSON(w, http.StatusOK, response)
}

// GetDistribution handles GET /addresses/distribution.
func (h *Handler) GetDistribution(w http.ResponseWriter, r *http.Request) {
	distribution, err := h.repo.GetAddressDistribution(r.Context())
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	tiers := make([]map[string]interface{}, len(distribution))
	for i, tier := range distribution {
		tiers[i] = map[string]interface{}{
			"tier":   tier.Tier,
			"count":  tier.Count,
			"amount": types.Sompi(tier.Amount),
		}
	}

	response := []map[string]interface{}{
		{
			"tiers":     tiers,
			"timestamp": time.Now().Unix(),
		},
	}
	httpserver.JSON(w, http.StatusOK, response)
}

// AddressNameDTO represents an address with a name/label.
type AddressNameDTO struct {
	Address string `json:"address"`
	Name    string `json:"name"`
}

// GetNames handles GET /addresses/names.
// Returns known address names/labels (e.g., exchange addresses, dev fund, etc.)
func (h *Handler) GetNames(w http.ResponseWriter, r *http.Request) {
	names, err := h.repo.GetAddressNames(r.Context())
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	dtos := make([]AddressNameDTO, len(names))
	for i, n := range names {
		dtos[i] = AddressNameDTO{
			Address: n.Address,
			Name:    n.Name,
		}
	}

	httpserver.JSON(w, http.StatusOK, dtos)
}

// SearchBalancesRequest represents the request body for bulk balance lookup.
type SearchBalancesRequest struct {
	Addresses []string `json:"addresses"`
}

// SearchBalances handles POST /addresses/balances.
func (h *Handler) SearchBalances(w http.ResponseWriter, r *http.Request) {
	var req SearchBalancesRequest
	if err := json.NewDecoder(r.Body).Decode(&req); err != nil {
		httpserver.BadRequest(w, "Invalid request body")
		return
	}

	balances, err := h.searchBalances.Execute(r.Context(), app.SearchBalancesInput{
		Addresses: req.Addresses,
	})

	if errors.Is(err, domain.ErrEmptyAddressList) {
		httpserver.BadRequest(w, "Addresses list cannot be empty")
		return
	}
	if errors.Is(err, domain.ErrTooManyAddresses) {
		httpserver.BadRequest(w, "Too many addresses, maximum 100 allowed")
		return
	}
	if errors.Is(err, domain.ErrStealthAddress) {
		httpserver.BadRequest(w, "Stealth addresses are not allowed in bulk requests")
		return
	}
	if errors.Is(err, domain.ErrInvalidAddress) {
		httpserver.BadRequest(w, "Invalid address in request")
		return
	}
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	dtos := make([]*BalanceDTO, len(balances))
	for i, b := range balances {
		dtos[i] = BalanceToDTO(b)
	}

	httpserver.JSON(w, http.StatusOK, dtos)
}

// GetBalance handles GET /addresses/{addr}/balance.
func (h *Handler) GetBalance(w http.ResponseWriter, r *http.Request) {
	addr := chi.URLParam(r, "addr")

	balance, err := h.getBalance.Execute(r.Context(), app.GetBalanceInput{
		Address: addr,
	})

	if errors.Is(err, domain.ErrStealthAddress) {
		httpserver.Forbidden(w, "Balance queries not available for stealth addresses")
		return
	}
	if errors.Is(err, domain.ErrInvalidAddress) {
		httpserver.BadRequest(w, "Invalid address")
		return
	}
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	httpserver.JSON(w, http.StatusOK, BalanceToDTO(balance))
}

// GetUTXOs handles GET /addresses/{addr}/utxos.
func (h *Handler) GetUTXOs(w http.ResponseWriter, r *http.Request) {
	addr := chi.URLParam(r, "addr")
	limit, offset := httpserver.ParsePagination(r, 50, 0)

	result, err := h.getUtxos.Execute(r.Context(), app.GetUtxosInput{
		Address: addr,
		Limit:   limit,
		Offset:  offset,
	})

	if errors.Is(err, domain.ErrStealthAddress) {
		httpserver.Forbidden(w, "UTXO queries not available for stealth addresses")
		return
	}
	if errors.Is(err, domain.ErrInvalidAddress) {
		httpserver.BadRequest(w, "Invalid address")
		return
	}
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	httpserver.JSON(w, http.StatusOK, UTXOListDTO{
		UTXOs: UTXOsToDTO(result.UTXOs),
		Total: result.Total,
	})
}

// GetTransactions handles GET /addresses/{addr}/full-transactions.
func (h *Handler) GetTransactions(w http.ResponseWriter, r *http.Request) {
	addr := chi.URLParam(r, "addr")
	limit, offset := httpserver.ParsePagination(r, 20, 0)

	result, err := h.getTxs.Execute(r.Context(), app.GetTransactionsInput{
		Address: addr,
		Limit:   limit,
		Offset:  offset,
	})

	if errors.Is(err, domain.ErrStealthAddress) {
		httpserver.Forbidden(w, "Transaction queries not available for stealth addresses")
		return
	}
	if errors.Is(err, domain.ErrInvalidAddress) {
		httpserver.BadRequest(w, "Invalid address")
		return
	}
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	httpserver.JSON(w, http.StatusOK, AddressTxListDTO{
		Transactions: AddressTxsToDTO(result.Transactions),
		Total:        result.Total,
	})
}

// GetTransactionCount handles GET /addresses/{addr}/transactions-count.
func (h *Handler) GetTransactionCount(w http.ResponseWriter, r *http.Request) {
	addr := chi.URLParam(r, "addr")

	count, err := h.getTxCount.Execute(r.Context(), addr)

	if errors.Is(err, domain.ErrStealthAddress) {
		httpserver.Forbidden(w, "Transaction count not available for stealth addresses")
		return
	}
	if errors.Is(err, domain.ErrInvalidAddress) {
		httpserver.BadRequest(w, "Invalid address")
		return
	}
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	limitExceeded := count >= MaxTransactionCountLimit
	httpserver.JSON(w, http.StatusOK, TransactionCountDTO{
		Total:         count,
		LimitExceeded: limitExceeded,
	})
}
