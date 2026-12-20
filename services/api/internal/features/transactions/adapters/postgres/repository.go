package postgres

import (
	"context"
	"encoding/hex"
	"errors"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgtype"
	"go.uber.org/zap"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/features/transactions/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/transactions/domain"
)

// Repository implements TransactionRepository using sqlc.
type Repository struct {
	q      *sqlcdb.Queries
	logger *zap.Logger
}

// NewRepository creates a new PostgreSQL transaction repository.
func NewRepository(q *sqlcdb.Queries, logger *zap.Logger) *Repository {
	if logger == nil {
		logger = zap.NewNop()
	}
	return &Repository{q: q, logger: logger}
}

var _ app.TransactionRepository = (*Repository)(nil)

// GetByID retrieves a transaction by ID.
func (r *Repository) GetByID(ctx context.Context, txID string, resolveInputs bool) (*domain.Transaction, error) {
	row, err := r.q.GetTransactionByID(ctx, txID)
	if errors.Is(err, pgx.ErrNoRows) {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}

	tx := r.mapTransactionRow(row.TransactionID, row.Hash, row.SubnetworkID, row.Mass,
		row.Payload, row.IsAccepted, row.AcceptingBlockHash, row.AcceptingBlockBlueScore, row.BlockTime)

	// Get block hashes (non-critical, log error and continue)
	blockHashes, blockHashErr := r.q.GetTransactionBlockHashes(ctx, txID)
	if blockHashErr != nil {
		r.logger.Warn("failed to get block hashes", zap.String("txID", txID), zap.Error(blockHashErr))
	} else {
		tx.BlockHashes = blockHashes
	}

	// Get inputs
	inputs, err := r.GetInputs(ctx, txID)
	if err != nil {
		return nil, err
	}
	tx.Inputs = inputs

	// Get outputs with stealth data
	outputs, err := r.GetOutputs(ctx, txID)
	if err != nil {
		return nil, err
	}
	tx.Outputs = outputs

	// Resolve previous outpoints if requested
	if resolveInputs {
		for i := range tx.Inputs {
			if ctx.Err() != nil {
				return nil, ctx.Err()
			}
			r.resolvePreviousOutpoint(ctx, &tx.Inputs[i])
		}
	}

	return tx, nil
}

// GetByIDs retrieves multiple transactions by their IDs using batch queries.
func (r *Repository) GetByIDs(ctx context.Context, txIDs []string) ([]*domain.Transaction, error) {
	if len(txIDs) == 0 {
		return []*domain.Transaction{}, nil
	}

	// 1. Batch fetch main transaction data
	rows, err := r.q.GetTransactionsByIDs(ctx, txIDs)
	if err != nil {
		return nil, err
	}

	if len(rows) == 0 {
		return []*domain.Transaction{}, nil
	}

	txMap := make(map[string]*domain.Transaction, len(rows))
	foundTxIDs := make([]string, 0, len(rows))

	for _, row := range rows {
		tx := r.mapTransactionRow(row.TransactionID, row.Hash, row.SubnetworkID, row.Mass,
			row.Payload, row.IsAccepted, row.AcceptingBlockHash, row.AcceptingBlockBlueScore, row.BlockTime)
		txMap[row.TransactionID] = tx
		foundTxIDs = append(foundTxIDs, row.TransactionID)
	}

	// 2. Batch fetch block hashes
	blockHashRows, err := r.q.GetTransactionsBlockHashes(ctx, foundTxIDs)
	if err != nil {
		r.logger.Warn("failed to batch get block hashes", zap.Error(err))
	} else {
		for _, h := range blockHashRows {
			if tx, ok := txMap[h.TransactionID]; ok {
				tx.BlockHashes = append(tx.BlockHashes, h.BlockHash)
			}
		}
	}

	// 3. Batch fetch inputs
	inputRows, err := r.q.GetTransactionsInputs(ctx, foundTxIDs)
	if err != nil {
		return nil, err
	}
	for _, row := range inputRows {
		if tx, ok := txMap[row.TransactionID]; ok {
			tx.Inputs = append(tx.Inputs, domain.TxInput{
				Index:                 int(row.InputIndex),
				PreviousOutpointHash:  row.PreviousOutpointHash,
				PreviousOutpointIndex: int(row.PreviousOutpointIndex),
				SignatureScript:       row.SignatureScript,
				SigOpCount:            int(row.SigOpCount),
			})
		}
	}

	// 4. Batch fetch outputs
	outputRows, err := r.q.GetTransactionsOutputs(ctx, foundTxIDs)
	if err != nil {
		return nil, err
	}
	for _, row := range outputRows {
		if tx, ok := txMap[row.TransactionID]; ok {
			output := r.mapOutputRow(row.OutputIndex, row.Amount, row.ScriptPublicKey, row.ScriptVersion,
				row.ScriptType, row.ScriptPublicKeyAddress, row.IsSpent, row.SpendingTxID, row.SpendingInputIndex,
				row.ViewTag, row.EphemeralPubkey, row.DestinationPubkey, row.AnchorHint)
			tx.Outputs = append(tx.Outputs, output)
		}
	}

	// Preserve original order from txIDs
	txs := make([]*domain.Transaction, 0, len(txIDs))
	for _, txID := range txIDs {
		if tx, ok := txMap[txID]; ok {
			txs = append(txs, tx)
		}
	}

	return txs, nil
}

// GetInputs retrieves transaction inputs.
func (r *Repository) GetInputs(ctx context.Context, txID string) ([]domain.TxInput, error) {
	rows, err := r.q.GetTransactionInputs(ctx, txID)
	if err != nil {
		return nil, err
	}

	inputs := make([]domain.TxInput, len(rows))
	for i, row := range rows {
		inputs[i] = domain.TxInput{
			Index:                 int(row.InputIndex),
			PreviousOutpointHash:  row.PreviousOutpointHash,
			PreviousOutpointIndex: int(row.PreviousOutpointIndex),
			SignatureScript:       row.SignatureScript,
			SigOpCount:            int(row.SigOpCount),
		}
	}

	return inputs, nil
}

// GetOutputs retrieves transaction outputs with stealth data if applicable.
func (r *Repository) GetOutputs(ctx context.Context, txID string) ([]domain.TxOutput, error) {
	rows, err := r.q.GetTransactionOutputs(ctx, txID)
	if err != nil {
		return nil, err
	}

	outputs := make([]domain.TxOutput, len(rows))
	for i, row := range rows {
		outputs[i] = r.mapOutputRow(row.OutputIndex, row.Amount, row.ScriptPublicKey, row.ScriptVersion,
			row.ScriptType, row.ScriptPublicKeyAddress, row.IsSpent, row.SpendingTxID, row.SpendingInputIndex,
			row.ViewTag, row.EphemeralPubkey, row.DestinationPubkey, row.AnchorHint)
	}

	return outputs, nil
}

func (r *Repository) resolvePreviousOutpoint(ctx context.Context, input *domain.TxInput) {
	row, err := r.q.ResolvePreviousOutpoint(ctx, sqlcdb.ResolvePreviousOutpointParams{
		TransactionID: input.PreviousOutpointHash,
		OutputIndex:   int32(input.PreviousOutpointIndex),
	})
	if err != nil {
		if !errors.Is(err, pgx.ErrNoRows) {
			r.logger.Warn("failed to resolve previous outpoint",
				zap.String("txID", input.PreviousOutpointHash),
				zap.Int("index", input.PreviousOutpointIndex),
				zap.Error(err))
		}
		return
	}
	input.PreviousOutpointAmount = &row.Amount
	input.PreviousOutpointScript = row.ScriptPublicKey
	input.PreviousOutpointScriptVersion = uint16(row.ScriptVersion)
	input.PreviousOutpointScriptType = row.ScriptType
	if row.ScriptPublicKeyAddress.Valid {
		input.PreviousOutpointAddress = &row.ScriptPublicKeyAddress.String
	}
}

// GetCount returns the total count of accepted transactions.
func (r *Repository) GetCount(ctx context.Context) (int64, error) {
	return r.q.GetAcceptedTransactionCount(ctx)
}

// GetCounts returns separate counts for regular and coinbase transactions.
func (r *Repository) GetCounts(ctx context.Context) (*app.TransactionCounts, error) {
	row, err := r.q.GetTransactionCounts(ctx)
	if err != nil {
		return nil, err
	}
	return &app.TransactionCounts{
		Regular:  row.RegularCount,
		Coinbase: row.CoinbaseCount,
	}, nil
}

// GetCountsByDate returns transaction counts for a specific date (YYYY-MM-DD format).
func (r *Repository) GetCountsByDate(ctx context.Context, date string) (*app.TransactionCounts, error) {
	// Parse date string to pgtype.Date
	t, err := time.Parse("2006-01-02", date)
	if err != nil {
		return nil, err
	}
	pgDate := pgtype.Date{Time: t, Valid: true}

	row, err := r.q.GetTransactionCountsByDate(ctx, pgDate)
	if err != nil {
		return nil, err
	}
	return &app.TransactionCounts{
		Regular:  row.RegularCount,
		Coinbase: row.CoinbaseCount,
	}, nil
}

// GetCountsByDays returns transaction counts grouped by day for the last N days.
func (r *Repository) GetCountsByDays(ctx context.Context, days int) ([]app.DailyTransactionCounts, error) {
	rows, err := r.q.GetTransactionCountsByDays(ctx, int32(days))
	if err != nil {
		return nil, err
	}

	results := make([]app.DailyTransactionCounts, len(rows))
	for i, row := range rows {
		results[i] = app.DailyTransactionCounts{
			Date:      row.Date.Time.Format("2006-01-02"),
			Timestamp: row.Date.Time.UnixMilli(),
			Regular:   row.RegularCount,
			Coinbase:  row.CoinbaseCount,
		}
	}

	return results, nil
}

// Helper functions

func (r *Repository) mapTransactionRow(
	txID, hash, subnetworkID string,
	mass int64,
	payload []byte,
	isAccepted bool,
	acceptingBlockHash pgtype.Text,
	acceptingBlockBlueScore, blockTime pgtype.Int8,
) *domain.Transaction {
	tx := &domain.Transaction{
		TransactionID:    txID,
		Hash:             hash,
		SubnetworkID:     subnetworkID,
		Mass:             uint64(mass),
		Payload:          hex.EncodeToString(payload),
		PayloadAvailable: payload != nil,
		IsAccepted:       isAccepted,
	}

	if acceptingBlockHash.Valid {
		tx.AcceptingBlockHash = &acceptingBlockHash.String
	}
	if acceptingBlockBlueScore.Valid {
		score := uint64(acceptingBlockBlueScore.Int64)
		tx.AcceptingBlockBlueScore = &score
	}
	if blockTime.Valid {
		tx.BlockTime = time.UnixMilli(blockTime.Int64)
		t := time.UnixMilli(blockTime.Int64)
		tx.AcceptingBlockTime = &t
	}

	return tx
}

func (r *Repository) mapOutputRow(
	outputIndex int32,
	amount uint64,
	scriptPublicKey []byte,
	scriptVersion int16,
	scriptType string,
	scriptPublicKeyAddress pgtype.Text,
	isSpent bool,
	spendingTxID pgtype.Text,
	spendingInputIndex pgtype.Int4,
	viewTag pgtype.Int2,
	ephemeralPubkey, destinationPubkey, anchorHint pgtype.Text,
) domain.TxOutput {
	output := domain.TxOutput{
		Index:           int(outputIndex),
		Amount:          amount,
		ScriptPublicKey: scriptPublicKey,
		ScriptVersion:   uint16(scriptVersion),
		ScriptType:      scriptType,
		IsSpent:         isSpent,
	}

	if scriptPublicKeyAddress.Valid {
		output.ScriptPublicKeyAddress = &scriptPublicKeyAddress.String
	}
	if spendingTxID.Valid {
		output.SpendingTxID = &spendingTxID.String
	}
	if spendingInputIndex.Valid {
		idx := int(spendingInputIndex.Int32)
		output.SpendingInputIndex = &idx
	}

	// Add stealth data if present
	if viewTag.Valid {
		output.StealthData = &domain.StealthData{
			ViewTag: int(viewTag.Int16),
		}
		if ephemeralPubkey.Valid {
			output.StealthData.EphemeralPubkey = ephemeralPubkey.String
		}
		if destinationPubkey.Valid {
			output.StealthData.DestinationPubkey = destinationPubkey.String
		}
		if anchorHint.Valid {
			output.StealthData.AnchorHint = anchorHint.String
		}
	}

	return output
}
