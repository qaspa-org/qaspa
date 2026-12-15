package http

import (
	"errors"
	"fmt"
	"net/http"
	"regexp"
	"time"

	"github.com/go-chi/chi/v5"

	"github.com/qaspa-org/qaspa/services/api/internal/features/stats/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/stats/domain"
	"github.com/qaspa-org/qaspa/services/api/internal/platform/httpserver"
)

var dateRegex = regexp.MustCompile(`^\d{4}-\d{2}-\d{2}$`)

// Handler handles stats HTTP requests.
type Handler struct {
	getNetworkStats *app.GetNetworkStatsUseCase
	getHistory      *app.GetHistoryUseCase
}

// NewHandler creates a new stats Handler.
func NewHandler(getNetworkStats *app.GetNetworkStatsUseCase, getHistory *app.GetHistoryUseCase) *Handler {
	return &Handler{
		getNetworkStats: getNetworkStats,
		getHistory:      getHistory,
	}
}

// RegisterRoutes registers stats routes.
func (h *Handler) RegisterRoutes(r chi.Router) {
	r.Get("/stats/network", h.GetNetworkStats)
	r.Get("/stats/history", h.GetHistory)
}

// GetNetworkStats handles network statistics requests.
func (h *Handler) GetNetworkStats(w http.ResponseWriter, r *http.Request) {
	from, to, err := parsePeriodOrDates(r)
	if err != nil {
		httpserver.BadRequest(w, err.Error())
		return
	}

	stats, err := h.getNetworkStats.Execute(r.Context(), app.GetNetworkStatsInput{
		From: from,
		To:   to,
	})

	if errors.Is(err, domain.ErrInvalidDateFormat) {
		httpserver.BadRequest(w, "Invalid date format, expected YYYY-MM-DD")
		return
	}
	if errors.Is(err, domain.ErrInvalidDateRange) {
		httpserver.BadRequest(w, "Invalid date range: 'from' must be before or equal to 'to'")
		return
	}
	if errors.Is(err, domain.ErrDateRangeTooLong) {
		httpserver.BadRequest(w, "Date range exceeds maximum of 90 days")
		return
	}
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	httpserver.JSON(w, http.StatusOK, NetworkStatsToDTO(stats))
}

// GetHistory handles metric history requests.
func (h *Handler) GetHistory(w http.ResponseWriter, r *http.Request) {
	metric := r.URL.Query().Get("metric")
	if metric == "" {
		httpserver.BadRequest(w, "Parameter 'metric' is required (tps, volume, active_addresses)")
		return
	}

	from, to, err := parsePeriodOrDates(r)
	if err != nil {
		httpserver.BadRequest(w, err.Error())
		return
	}

	history, err := h.getHistory.Execute(r.Context(), app.GetHistoryInput{
		Metric: metric,
		From:   from,
		To:     to,
	})

	if errors.Is(err, domain.ErrInvalidMetric) {
		httpserver.BadRequest(w, "Invalid metric. Allowed: tps, volume, active_addresses")
		return
	}
	if errors.Is(err, domain.ErrInvalidDateFormat) {
		httpserver.BadRequest(w, "Invalid date format, expected YYYY-MM-DD")
		return
	}
	if errors.Is(err, domain.ErrInvalidDateRange) {
		httpserver.BadRequest(w, "Invalid date range: 'from' must be before or equal to 'to'")
		return
	}
	if errors.Is(err, domain.ErrDateRangeTooLong) {
		httpserver.BadRequest(w, "Date range exceeds maximum of 90 days")
		return
	}
	if err != nil {
		httpserver.InternalError(w, err)
		return
	}

	httpserver.JSON(w, http.StatusOK, MetricHistoryToDTO(history))
}

// parsePeriodOrDates parses period shortcut or from/to dates.
func parsePeriodOrDates(r *http.Request) (from, to string, err error) {
	period := r.URL.Query().Get("period")
	fromParam := r.URL.Query().Get("from")
	toParam := r.URL.Query().Get("to")

	// If period is specified, calculate from/to
	if period != "" {
		now := time.Now().UTC()
		to = now.Format("2006-01-02")

		switch period {
		case "24h", "1d":
			from = now.AddDate(0, 0, -1).Format("2006-01-02")
		case "7d":
			from = now.AddDate(0, 0, -7).Format("2006-01-02")
		case "30d":
			from = now.AddDate(0, 0, -30).Format("2006-01-02")
		case "90d":
			from = now.AddDate(0, 0, -90).Format("2006-01-02")
		default:
			return "", "", fmt.Errorf("invalid period: %s (allowed: 24h, 7d, 30d, 90d)", period)
		}
		return from, to, nil
	}

	// Otherwise use from/to
	if fromParam == "" || toParam == "" {
		return "", "", fmt.Errorf("either 'period' or both 'from' and 'to' required")
	}
	if !dateRegex.MatchString(fromParam) || !dateRegex.MatchString(toParam) {
		return "", "", fmt.Errorf("invalid date format, expected YYYY-MM-DD")
	}

	return fromParam, toParam, nil
}
