package postgres

import (
	"context"
	"errors"
	"fmt"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/features/info/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/info/domain"
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
)

// Repository implements InfoRepository using sqlc.
type Repository struct {
	db sqlcdb.DBTX
	q  *sqlcdb.Queries
}

// NewRepository creates a new info repository.
func NewRepository(db sqlcdb.DBTX) *Repository {
	return &Repository{db: db, q: sqlcdb.New(db)}
}

// networkName is the node network the index is bound to: vars.network_name, written by the indexer after it checked
// the node against its trusted profile, and the name GET /ready reports. Empty while the indexer has not bound the
// index yet (no row, or no vars table before the first migration); the API never substitutes a fixed name.
func (r *Repository) networkName(ctx context.Context) (string, error) {
	var name string
	err := r.db.QueryRow(ctx, `SELECT value FROM vars WHERE key = 'network_name'`).Scan(&name)
	var pgErr *pgconn.PgError
	if errors.Is(err, pgx.ErrNoRows) || errors.As(err, &pgErr) && pgErr.Code == "42P01" {
		return "", nil
	}
	if err != nil {
		return "", fmt.Errorf("network name: %w", err)
	}
	return name, nil
}

var _ app.InfoRepository = (*Repository)(nil)

// GetBlockDAGInfo retrieves block DAG information.
func (r *Repository) GetBlockDAGInfo(ctx context.Context) (*domain.BlockDAGInfo, error) {
	network, err := r.networkName(ctx)
	if err != nil {
		return nil, err
	}
	info := &domain.BlockDAGInfo{
		NetworkName: network,
		TipHashes:   []string{}, // Initialize to empty slice
	}

	// Get block count
	count, err := r.q.GetBlockCount(ctx)
	if err != nil {
		return nil, err
	}
	info.BlockCount = uint64(count)

	// Get tip hash and DAA score from latest chain block
	chainBlock, err := r.q.GetLatestChainBlock(ctx)
	if err != nil && !errors.Is(err, pgx.ErrNoRows) {
		return nil, err
	}
	if err == nil {
		info.TipHashes = []string{chainBlock.Hash}
		info.VirtualDAAScore = uint64(chainBlock.DaaScore)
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
	supply := &domain.CoinSupply{
		MaxSompi: 28_700_000_000_00000000, // 28.7 billion coins
	}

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

// GetNetworkInfo retrieves network information.
func (r *Repository) GetNetworkInfo(ctx context.Context) (*domain.NetworkInfo, error) {
	network, err := r.networkName(ctx)
	if err != nil {
		return nil, err
	}
	info := &domain.NetworkInfo{
		NetworkName:   network,
		ServerVersion: "1.0.0",
		IsUtxoIndexed: true,
		IsSynced:      true,
	}

	// Get latest DAA score
	maxDAAScore, err := r.q.GetMaxDAAScore(ctx)
	if err != nil && !errors.Is(err, pgx.ErrNoRows) {
		return nil, err
	}
	info.VirtualDAAScore = uint64(maxDAAScore)

	return info, nil
}
