package postgres

import (
	"context"
	"fmt"
	"time"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/features/stats/domain"
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
)

// coinbaseSubnetworkID is excluded from regular transaction counts.
const coinbaseSubnetworkID = "0100000000000000000000000000000000000000"

// Repository provides stats data access using sqlc.
type Repository struct {
	q *sqlcdb.Queries
}

// NewRepository creates a new stats Repository.
func NewRepository(q *sqlcdb.Queries) *Repository {
	return &Repository{q: q}
}

// GetNetworkStats returns aggregated network statistics for a date range.
func (r *Repository) GetNetworkStats(ctx context.Context, from, to time.Time) (*domain.NetworkStats, error) {
	fromMs := from.UnixMilli()
	toMs := to.UnixMilli()

	stats := &domain.NetworkStats{From: from, To: to}

	// Transaction count
	txCount, err := r.q.GetTransactionCountInRange(ctx, sqlcdb.GetTransactionCountInRangeParams{
		FromTime:     fromMs,
		ToTime:       toMs,
		SubnetworkID: coinbaseSubnetworkID,
	})
	if err != nil {
		return nil, err
	}
	stats.TotalTxCount = txCount

	// TPS
	durationSec := to.Sub(from).Seconds()
	if durationSec > 0 {
		stats.TPS = float64(stats.TotalTxCount) / durationSec
	}

	// Volume
	volume, err := r.q.GetVolumeInRange(ctx, sqlcdb.GetVolumeInRangeParams{
		FromTime:     fromMs,
		ToTime:       toMs,
		SubnetworkID: coinbaseSubnetworkID,
	})
	if err != nil {
		return nil, err
	}
	totalVolume, err := types.SompiFromInt64(volume)
	if err != nil {
		return nil, fmt.Errorf("total volume: %w", err)
	}
	stats.TotalVolume = uint64(totalVolume)

	// Active addresses
	activeAddr, err := r.q.GetActiveAddressesInRange(ctx, sqlcdb.GetActiveAddressesInRangeParams{
		FromTime:     fromMs,
		ToTime:       toMs,
		SubnetworkID: coinbaseSubnetworkID,
	})
	if err != nil {
		return nil, err
	}
	stats.ActiveAddresses = int(activeAddr)

	// Block count
	blockCount, err := r.q.GetBlockCountInRange(ctx, sqlcdb.GetBlockCountInRangeParams{
		FromTime: fromMs,
		ToTime:   toMs,
	})
	if err != nil {
		return nil, err
	}
	stats.TotalBlockCount = blockCount

	return stats, nil
}

// GetTPSHistory returns daily TPS history.
func (r *Repository) GetTPSHistory(ctx context.Context, from, to time.Time) ([]domain.MetricPoint, error) {
	rows, err := r.q.GetTPSHistory(ctx, sqlcdb.GetTPSHistoryParams{
		FromTime:     from.UnixMilli(),
		ToTime:       to.UnixMilli(),
		SubnetworkID: coinbaseSubnetworkID,
	})
	if err != nil {
		return nil, err
	}

	points := make([]domain.MetricPoint, len(rows))
	for i, row := range rows {
		points[i] = domain.MetricPoint{
			Date:  row.Day.Time.Format("2006-01-02"),
			Value: row.Tps,
		}
	}

	if points == nil {
		points = []domain.MetricPoint{}
	}
	return points, nil
}

// GetVolumeHistory returns daily volume history.
func (r *Repository) GetVolumeHistory(ctx context.Context, from, to time.Time) ([]domain.MetricPoint, error) {
	rows, err := r.q.GetVolumeHistory(ctx, sqlcdb.GetVolumeHistoryParams{
		FromTime:     from.UnixMilli(),
		ToTime:       to.UnixMilli(),
		SubnetworkID: coinbaseSubnetworkID,
	})
	if err != nil {
		return nil, err
	}

	points := make([]domain.MetricPoint, len(rows))
	for i, row := range rows {
		points[i] = domain.MetricPoint{
			Date:  row.Day.Time.Format("2006-01-02"),
			Value: row.Volume,
		}
	}

	if points == nil {
		points = []domain.MetricPoint{}
	}
	return points, nil
}

// GetActiveAddressesHistory returns daily active addresses history.
func (r *Repository) GetActiveAddressesHistory(ctx context.Context, from, to time.Time) ([]domain.MetricPoint, error) {
	rows, err := r.q.GetActiveAddressesHistory(ctx, sqlcdb.GetActiveAddressesHistoryParams{
		FromTime:     from.UnixMilli(),
		ToTime:       to.UnixMilli(),
		SubnetworkID: coinbaseSubnetworkID,
	})
	if err != nil {
		return nil, err
	}

	points := make([]domain.MetricPoint, len(rows))
	for i, row := range rows {
		points[i] = domain.MetricPoint{
			Date:  row.Day.Time.Format("2006-01-02"),
			Value: row.ActiveCount,
		}
	}

	if points == nil {
		points = []domain.MetricPoint{}
	}
	return points, nil
}
