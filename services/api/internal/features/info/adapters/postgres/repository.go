package postgres

import (
	"context"
	"errors"
	"fmt"

	"github.com/jackc/pgx/v5"
	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/features/info/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/info/domain"
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
)

// Repository implements InfoRepository using sqlc.
type Repository struct {
	q *sqlcdb.Queries
}

// NewRepository creates a new info repository.
func NewRepository(q *sqlcdb.Queries) *Repository {
	return &Repository{q: q}
}

var _ app.InfoRepository = (*Repository)(nil)

// GetBlockDAGInfo retrieves indexed block observations. Readiness belongs to /ready.
func (r *Repository) GetBlockDAGInfo(ctx context.Context) (*domain.BlockDAGInfo, error) {
	info := &domain.BlockDAGInfo{}

	// Get block count
	count, err := r.q.GetBlockCount(ctx)
	if err != nil {
		return nil, err
	}
	info.BlockCount = uint64(count)

	// Get latest indexed selected-chain block metadata
	chainBlock, err := r.q.GetLatestChainBlock(ctx)
	if err != nil && !errors.Is(err, pgx.ErrNoRows) {
		return nil, err
	}
	if err == nil {
		if chainBlock.DaaScore < 0 {
			return nil, fmt.Errorf("negative indexed chain DAA score")
		}
		info.IndexedChainBlockHash = chainBlock.Hash
		daa := uint64(chainBlock.DaaScore)
		info.IndexedChainDAAScore = &daa
		if chainBlock.Difficulty.Valid {
			info.Difficulty = chainBlock.Difficulty.Float64
		}
	}

	// Get pruning point
	pruningPoint, err := r.q.GetLatestPruningPoint(ctx)
	if err != nil && !errors.Is(err, pgx.ErrNoRows) {
		return nil, err
	}
	if err == nil && pruningPoint.Valid {
		info.PruningPointHash = pruningPoint.String
	}

	return info, nil
}

// GetCoinSupply retrieves coin supply information.
func (r *Repository) GetCoinSupply(ctx context.Context) (*domain.CoinSupply, error) {
	supply := &domain.CoinSupply{}

	circulating, err := r.q.GetCirculatingSompi(ctx)
	if err != nil {
		return nil, err
	}
	sompi, err := types.SompiFromInt64(circulating)
	if err != nil {
		return nil, fmt.Errorf("circulating sompi: %w", err)
	}
	supply.CirculatingSompi = uint64(sompi)

	return supply, nil
}

// The index alone cannot attest node identity, version or live synchronization.
// /ready owns the configured genesis, indexed coverage and verified node DAA checks.
func (r *Repository) GetNetworkInfo(_ context.Context) (*domain.NetworkInfo, error) {
	return nil, domain.ErrNetworkInfoNotFound
}
