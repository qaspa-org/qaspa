package http

import (
	"errors"
	"net/http"
	"strconv"

	"github.com/go-chi/chi/v5"

	"github.com/qaspa-org/qaspa/services/api/internal/features/stealth/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/stealth/domain"
	"github.com/qaspa-org/qaspa/services/api/internal/platform/httpserver"
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
)

// Handler handles HTTP requests for stealth.
type Handler struct {
	getViewTags *app.GetViewTagsUseCase
	scanOutputs *app.ScanOutputsUseCase
	listOutputs *app.ListOutputsUseCase
	getStats    *app.GetStatsUseCase
}

// NewHandler creates a new stealth HTTP handler.
func NewHandler(
	getViewTags *app.GetViewTagsUseCase,
	scanOutputs *app.ScanOutputsUseCase,
	listOutputs *app.ListOutputsUseCase,
	getStats *app.GetStatsUseCase,
) *Handler {
	return &Handler{
		getViewTags: getViewTags,
		scanOutputs: scanOutputs,
		listOutputs: listOutputs,
		getStats:    getStats,
	}
}

// RegisterRoutes registers stealth routes.
func (h *Handler) RegisterRoutes(r chi.Router) {
	r.Get("/blocks/{hash}/view-tags", h.GetBlockViewTags)
	r.Get("/stealth/outputs", h.ListOutputs)
	r.Get("/stealth/scan", h.ScanOutputs)
	r.Get("/stealth/stats", h.GetStats)
}

// GetBlockViewTags handles GET /blocks/{hash}/view-tags.
func (h *Handler) GetBlockViewTags(w http.ResponseWriter, r *http.Request) {
	blockHash := chi.URLParam(r, "hash")

	result, err := h.getViewTags.Execute(r.Context(), app.GetViewTagsInput{
		BlockHash: blockHash,
	})

	if errors.Is(err, domain.ErrInvalidBlockHash) {
		httpserver.BadRequest(w, "Invalid block hash")
		return
	}
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	httpserver.JSON(w, http.StatusOK, ViewTagListDTO{
		BlockHash:      blockHash,
		BlockDAAScore:  result.BlockDAAScore,
		StealthOutputs: ViewTagsToDTO(result.Outputs),
		TotalCount:     len(result.Outputs),
	})
}

// ScanOutputs handles GET /stealth/scan.
func (h *Handler) ScanOutputs(w http.ResponseWriter, r *http.Request) {
	viewTagStr := r.URL.Query().Get("view_tag")
	if viewTagStr == "" {
		httpserver.BadRequest(w, "view_tag parameter is required")
		return
	}

	viewTag, err := strconv.ParseUint(viewTagStr, 10, 8)
	if err != nil || viewTag > 255 {
		httpserver.BadRequest(w, "view_tag must be 0-255")
		return
	}

	fromDAAScore := uint64(0)
	if fromStr := r.URL.Query().Get("from_daa"); fromStr != "" {
		parsed, err := strconv.ParseInt(fromStr, 10, 64)
		if err != nil || parsed < 0 {
			httpserver.BadRequest(w, "from_daa must be a non-negative signed 64-bit integer")
			return
		}
		fromDAAScore = uint64(parsed)
	}

	const maxLimit = 10000
	limit := 1000
	if limitStr := r.URL.Query().Get("limit"); limitStr != "" {
		l, err := strconv.Atoi(limitStr)
		if err != nil {
			httpserver.BadRequest(w, "limit must be a valid integer")
			return
		}
		if l <= 0 {
			httpserver.BadRequest(w, "limit must be greater than 0")
			return
		}
		limit = l
		if limit > maxLimit {
			limit = maxLimit
		}
	}

	cursor := r.URL.Query().Get("cursor")
	result, err := h.scanOutputs.Execute(r.Context(), app.ScanOutputsInput{
		ViewTag:      uint8(viewTag),
		FromDAAScore: fromDAAScore,
		Cursor:       cursor,
		Limit:        limit,
	})

	if errors.Is(err, app.ErrInvalidCursor) {
		httpserver.BadRequest(w, "Invalid cursor format")
		return
	}
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	// Convert outputs to DTOs
	outputs := make([]StealthOutputDTO, len(result.Outputs))
	for i, o := range result.Outputs {
		anchorHint := ""
		if o.AnchorHint != nil {
			anchorHint = *o.AnchorHint
		}
		outputs[i] = StealthOutputDTO{
			TransactionID:     o.TransactionID,
			OutputIndex:       o.OutputIndex,
			ViewTag:           o.ViewTag,
			EphemeralPubkey:   o.EphemeralPubkey,
			DestinationPubkey: o.DestinationPubkey,
			Amount:            types.Sompi(o.Amount),
			BlockHash:         o.BlockHash,
			BlockDAAScore:     o.BlockDAAScore,
			BlockTime:         o.BlockTime,
			AnchorHint:        anchorHint,
			IsCoinbase:        o.IsCoinbase,
			IsSpent:           o.IsSpent,
		}
	}

	httpserver.JSON(w, http.StatusOK, ScanResultDTO{
		Outputs:      outputs,
		LastDAAScore: result.LastDAAScore,
		HasMore:      result.HasMore,
		NextCursor:   result.NextCursor,
	})
}

// ListOutputs handles GET /stealth/outputs.
func (h *Handler) ListOutputs(w http.ResponseWriter, r *http.Request) {
	const maxLimit = 1000 // Aligned with use case limit
	limit := 100
	if limitStr := r.URL.Query().Get("limit"); limitStr != "" {
		if l, err := strconv.Atoi(limitStr); err == nil && l > 0 {
			limit = l
			if limit > maxLimit {
				limit = maxLimit
			}
		}
	}

	cursor := r.URL.Query().Get("cursor")
	unspentOnly := r.URL.Query().Get("unspent_only") == "true"
	anchorHint := r.URL.Query().Get("anchor")

	result, err := h.listOutputs.Execute(r.Context(), app.ListOutputsInput{
		Limit:       limit,
		Cursor:      cursor,
		UnspentOnly: unspentOnly,
		AnchorHint:  anchorHint,
	})

	if errors.Is(err, app.ErrInvalidCursor) {
		httpserver.BadRequest(w, "Invalid cursor format")
		return
	}
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	httpserver.JSON(w, http.StatusOK, StealthOutputListDTO{
		Outputs:    StealthOutputsToDTO(result.Outputs),
		NextCursor: result.NextCursor,
	})
}

// GetStats handles GET /stealth/stats.
func (h *Handler) GetStats(w http.ResponseWriter, r *http.Request) {
	result, err := h.getStats.Execute(r.Context())
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	httpserver.JSON(w, http.StatusOK, StatsDTO{
		TotalOutputs:       result.TotalOutputs,
		TotalUnspent:       result.TotalUnspent,
		TotalAmountSompi:   types.Sompi(result.TotalAmountSompi),
		UnspentAmountSompi: types.Sompi(result.UnspentAmountSompi),
	})
}
