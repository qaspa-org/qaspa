package postgres

import (
	"context"
	"errors"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgtype"
	"go.uber.org/zap"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/features/blocks/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/blocks/domain"
)

// Repository implements BlockRepository using sqlc.
type Repository struct {
	q      *sqlcdb.Queries
	logger *zap.Logger
}

// NewRepository creates a new PostgreSQL block repository.
func NewRepository(q *sqlcdb.Queries, logger *zap.Logger) *Repository {
	if logger == nil {
		logger = zap.NewNop()
	}
	return &Repository{q: q, logger: logger}
}

// Ensure interface compliance.
var _ app.BlockRepository = (*Repository)(nil)

// GetByHash retrieves a block by its hash.
func (r *Repository) GetByHash(ctx context.Context, hash string) (*domain.Block, error) {
	row, err := r.q.GetBlockByHash(ctx, hash)
	if errors.Is(err, pgx.ErrNoRows) {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}

	b := &domain.Block{
		Hash:                 row.Hash,
		Version:              uint16(row.Version),
		DAAScore:             uint64(row.DaaScore),
		BlueScore:            uint64(row.BlueScore),
		BlueWork:             row.BlueWork,
		Timestamp:            time.UnixMilli(row.Timestamp),
		HashMerkleRoot:       row.HashMerkleRoot,
		AcceptedIDMerkleRoot: row.AcceptedIDMerkleRoot,
		UTXOCommitment:       row.UtxoCommitment,
		Bits:                 uint64(row.Bits),
		Nonce:                row.Nonce,
		IsChainBlock:         row.IsChainBlock,
	}

	// Handle nullable fields
	if row.Difficulty.Valid {
		b.Difficulty = row.Difficulty.Float64
	}
	if row.PruningPoint.Valid {
		b.PruningPoint = row.PruningPoint.String
	}
	if row.SelectedParentHash.Valid {
		b.SelectedParentHash = row.SelectedParentHash.String
	}
	if row.MinerAddress.Valid {
		b.MinerAddress = &row.MinerAddress.String
	}
	if row.MinerInfo.Valid {
		b.MinerInfo = &row.MinerInfo.String
	}
	if row.Color.Valid {
		b.Color = &row.Color.String
	}

	// Get parent hashes (non-critical, log error and continue)
	parentHashes, parentErr := r.q.GetBlockParentHashes(ctx, hash)
	if parentErr != nil {
		r.logger.Warn("failed to get parent hashes", zap.String("hash", hash), zap.Error(parentErr))
	} else {
		b.ParentHashes = parentHashes
	}

	// Get transaction IDs (non-critical, log error and continue)
	txIDs, txErr := r.q.GetBlockTransactionIDs(ctx, hash)
	if txErr != nil {
		r.logger.Warn("failed to get transaction IDs", zap.String("hash", hash), zap.Error(txErr))
	} else {
		b.TransactionIDs = txIDs
	}

	return b, nil
}

// ListRecent lists recent blocks with pagination.
func (r *Repository) ListRecent(ctx context.Context, limit, offset int) ([]*domain.Block, error) {
	rows, err := r.q.ListRecentBlocks(ctx, sqlcdb.ListRecentBlocksParams{
		Limit:  int32(limit),
		Offset: int32(offset),
	})
	if err != nil {
		return nil, err
	}

	blocks := make([]*domain.Block, len(rows))
	blockHashes := make([]string, len(rows))

	for i, row := range rows {
		blocks[i] = r.mapListRow(row.Hash, row.Version, row.DaaScore, row.BlueScore,
			row.BlueWork, row.Timestamp, row.IsChainBlock, row.Difficulty, row.MinerAddress)
		blockHashes[i] = row.Hash
	}

	// Batch fetch transaction IDs for all blocks
	r.fillTransactionIDs(ctx, blocks, blockHashes)

	return blocks, nil
}

// ListAfterHash lists blocks after a given hash (for lowHash pagination).
func (r *Repository) ListAfterHash(ctx context.Context, lowHash string, limit int) ([]*domain.Block, error) {
	// First get the DAA score of the lowHash block
	lowDAAScore, err := r.q.GetDAAScoreByHash(ctx, lowHash)
	if errors.Is(err, pgx.ErrNoRows) {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}

	rows, err := r.q.ListBlocksAfterDAAScore(ctx, sqlcdb.ListBlocksAfterDAAScoreParams{
		LowDaaScore: lowDAAScore,
		LowHash:     lowHash,
		RowLimit:    int32(limit),
	})
	if err != nil {
		return nil, err
	}

	blocks := make([]*domain.Block, len(rows))
	blockHashes := make([]string, len(rows))

	for i, row := range rows {
		blocks[i] = r.mapListRow(row.Hash, row.Version, row.DaaScore, row.BlueScore,
			row.BlueWork, row.Timestamp, row.IsChainBlock, row.Difficulty, row.MinerAddress)
		blockHashes[i] = row.Hash
	}

	// Batch fetch transaction IDs for all blocks
	r.fillTransactionIDs(ctx, blocks, blockHashes)

	return blocks, nil
}

// ListFromBlueScore lists blocks starting from a specific blue score.
func (r *Repository) ListFromBlueScore(ctx context.Context, blueScore uint64, limit int) ([]*domain.Block, error) {
	rows, err := r.q.ListBlocksFromBlueScore(ctx, sqlcdb.ListBlocksFromBlueScoreParams{
		BlueScore: int64(blueScore),
		Limit:     int32(limit),
	})
	if err != nil {
		return nil, err
	}

	blocks := make([]*domain.Block, len(rows))
	blockHashes := make([]string, len(rows))

	for i, row := range rows {
		blocks[i] = r.mapListRow(row.Hash, row.Version, row.DaaScore, row.BlueScore,
			row.BlueWork, row.Timestamp, row.IsChainBlock, row.Difficulty, row.MinerAddress)
		blockHashes[i] = row.Hash
	}

	// Batch fetch transaction IDs for all blocks
	r.fillTransactionIDs(ctx, blocks, blockHashes)

	return blocks, nil
}

// GetParentHashes retrieves parent hashes for a block.
func (r *Repository) GetParentHashes(ctx context.Context, blockHash string) ([]string, error) {
	return r.q.GetBlockParentHashes(ctx, blockHash)
}

// GetTransactionIDs retrieves transaction IDs for a block.
func (r *Repository) GetTransactionIDs(ctx context.Context, blockHash string) ([]string, error) {
	return r.q.GetBlockTransactionIDs(ctx, blockHash)
}

// mapListRow creates a domain.Block from list query row fields.
func (r *Repository) mapListRow(
	hash string, version int16, daaScore, blueScore int64,
	blueWork string, timestamp int64, isChainBlock bool,
	difficulty pgtype.Float8, minerAddress pgtype.Text,
) *domain.Block {
	b := &domain.Block{
		Hash:         hash,
		Version:      uint16(version),
		DAAScore:     uint64(daaScore),
		BlueScore:    uint64(blueScore),
		BlueWork:     blueWork,
		Timestamp:    time.UnixMilli(timestamp),
		IsChainBlock: isChainBlock,
	}

	if difficulty.Valid {
		b.Difficulty = difficulty.Float64
	}
	if minerAddress.Valid {
		b.MinerAddress = &minerAddress.String
	}

	return b
}

// fillTransactionIDs batch fetches transaction IDs and fills them into blocks.
func (r *Repository) fillTransactionIDs(ctx context.Context, blocks []*domain.Block, blockHashes []string) {
	if len(blockHashes) == 0 {
		return
	}

	txRows, err := r.q.GetBlocksTransactionIDs(ctx, blockHashes)
	if err != nil {
		r.logger.Debug("failed to batch get transaction IDs", zap.Error(err))
		return
	}

	// Group transaction IDs by block hash
	txIDsByBlock := make(map[string][]string, len(blocks))
	for _, row := range txRows {
		txIDsByBlock[row.BlockHash] = append(txIDsByBlock[row.BlockHash], row.TransactionID)
	}

	// Fill transaction IDs into blocks
	for _, b := range blocks {
		b.TransactionIDs = txIDsByBlock[b.Hash]
	}
}
