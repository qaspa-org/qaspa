package http

import (
	"encoding/json"
	"math"
	"strconv"
	"testing"

	"github.com/stretchr/testify/require"

	"github.com/qaspa-org/qaspa/services/api/internal/features/stats/domain"
)

func TestStatsVolumeSeparatesExactAmountFromChartApproximation(t *testing.T) {
	for _, amount := range []uint64{1<<53 - 1, 1<<53 + 1, math.MaxInt64} {
		encoded, err := json.Marshal(NetworkStatsToDTO(&domain.NetworkStats{TotalVolume: amount}))
		require.NoError(t, err)
		var body map[string]json.RawMessage
		require.NoError(t, json.Unmarshal(encoded, &body))
		require.JSONEq(t, strconv.Quote(strconv.FormatUint(amount, 10)), string(body["totalVolume"]))
		require.JSONEq(t, "true", string(body["totalVolumeKASApproximate"]))
	}
	history := MetricHistoryToDTO(&domain.MetricHistory{Metric: domain.MetricVolume,
		Data: []domain.MetricPoint{{Date: "2026-12-13", Value: float64(uint64(1<<53 + 1))}},
	})
	require.Equal(t, "sompi", history.ValueUnit)
	require.True(t, history.ValueApproximate)
	encoded, err := json.Marshal(history)
	require.NoError(t, err)
	var body map[string]json.RawMessage
	require.NoError(t, json.Unmarshal(encoded, &body))
	require.JSONEq(t, "true", string(body["valueApproximate"]))
	require.JSONEq(t, `"volume"`, string(body["metric"]))
	require.NotEmpty(t, body["data"])
}
