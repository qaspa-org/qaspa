package http_test

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
	"go.uber.org/zap"

	infoHttp "github.com/qaspa-org/qaspa/services/api/internal/features/info/transport/http"
)

// mockFeeEstimator is a mock implementation of FeeEstimator
type mockFeeEstimator struct {
	result *infoHttp.FeeEstimateResult
	err    error
}

func (m *mockFeeEstimator) Execute(ctx context.Context) (*infoHttp.FeeEstimateResult, error) {
	return m.result, m.err
}

func TestGetFeeEstimate_WithEstimator_Success(t *testing.T) {
	// Arrange
	logger := zap.NewNop()
	estimator := &mockFeeEstimator{
		result: &infoHttp.FeeEstimateResult{
			Low:         1.0,
			Normal:      1.5,
			High:        2.0,
			MempoolSize: 42,
			LastUpdated: time.Date(2025, 1, 1, 12, 0, 0, 0, time.UTC),
		},
	}

	handler := infoHttp.NewHandler(nil, nil, nil, nil, estimator, logger)

	req := httptest.NewRequest(http.MethodGet, "/info/fee-estimate", nil)
	rec := httptest.NewRecorder()

	// Act
	handler.GetFeeEstimate(rec, req)

	// Assert
	require.Equal(t, http.StatusOK, rec.Code)

	var response infoHttp.FeeEstimateDTO
	err := json.NewDecoder(rec.Body).Decode(&response)
	require.NoError(t, err)

	assert.True(t, response.Available)
	assert.Equal(t, 1.0, response.PriorityBucket.Low)
	assert.Equal(t, 1.5, response.PriorityBucket.Normal)
	assert.Equal(t, 2.0, response.PriorityBucket.High)
	assert.Equal(t, 42, response.MempoolSize)
	assert.Equal(t, "2025-01-01T12:00:00Z", response.LastUpdated)
}

func TestGetFeeEstimate_UnavailableDoesNotInventRatesOrFreshness(t *testing.T) {
	for _, tc := range []struct {
		name      string
		estimator infoHttp.FeeEstimator
	}{
		{"no-estimator", nil},
		{"rpc-error", &mockFeeEstimator{err: errors.New("kaspad connection failed")}},
		{"no-result", &mockFeeEstimator{}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			handler := infoHttp.NewHandler(nil, nil, nil, nil, tc.estimator, zap.NewNop())
			rec := httptest.NewRecorder()
			handler.GetFeeEstimate(rec, httptest.NewRequest(http.MethodGet, "/info/fee-estimate", nil))
			require.Equal(t, http.StatusOK, rec.Code)
			require.JSONEq(t, `{"available":false,"reason":"fee-estimate-unavailable"}`, rec.Body.String())
		})
	}
}
