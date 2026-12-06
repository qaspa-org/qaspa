package postgres

import (
	"context"
	"encoding/base64"
	"errors"
	"fmt"
	"strconv"
	"strings"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgtype"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/features/stealth/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/stealth/domain"
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
)

// Repository implements StealthRepository using sqlc.
type Repository struct {
	q *sqlcdb.Queries
}

// NewRepository creates a new PostgreSQL stealth repository.
func NewRepository(q *sqlcdb.Queries) *Repository {
	return &Repository{q: q}
}

var _ app.StealthRepository = (*Repository)(nil)

// GetBlockViewTags retrieves view tags for a block.
func (r *Repository) GetBlockViewTags(ctx context.Context, blockHash string) (*domain.ViewTagsResult, error) {
	// Get block DAA score
	blockDAAScore, err := r.q.GetBlockDAAScore(ctx, blockHash)
	if err != nil {
		if errors.Is(err, pgx.ErrNoRows) {
			return &domain.ViewTagsResult{
				Outputs:       []domain.ViewTagOutput{},
				BlockDAAScore: 0,
			}, nil
		}
		return nil, fmt.Errorf("failed to get block DAA score: %w", err)
	}

	rows, err := r.q.GetBlockViewTags(ctx, blockHash)
	if err != nil {
		return nil, err
	}

	outputs := make([]domain.ViewTagOutput, len(rows))
	for i, row := range rows {
		outputs[i] = domain.ViewTagOutput{
			TransactionID:     row.TransactionID,
			OutputIndex:       int(row.OutputIndex),
			ViewTag:           uint8(row.ViewTag),
			EphemeralPubkey:   row.EphemeralPubkey,
			DestinationPubkey: row.DestinationPubkey,
			Amount:            row.Amount,
			BlockDAAScore:     uint64(row.BlockDaaScore),
			IsCoinbase:        row.IsCoinbase,
			IsSpent:           row.IsSpent,
		}
		if row.AnchorHint.Valid {
			outputs[i].AnchorHint = row.AnchorHint.String
		}
	}

	return &domain.ViewTagsResult{
		Outputs:       outputs,
		BlockDAAScore: uint64(blockDAAScore),
	}, nil
}

// ScanByViewTag scans stealth outputs by view tag.
func (r *Repository) ScanByViewTag(ctx context.Context, viewTag uint8, fromDAAScore uint64, limit int) (*app.ScanResult, error) {
	// Request limit+1 to know if there's more
	rows, err := r.q.ScanByViewTag(ctx, sqlcdb.ScanByViewTagParams{
		ViewTag:       int16(viewTag),
		BlockDaaScore: int64(fromDAAScore),
		Limit:         int32(limit + 1),
	})
	if err != nil {
		return nil, err
	}

	outputs := make([]domain.StealthOutput, 0, len(rows))
	for _, row := range rows {
		outputs = append(outputs, mapScanRow(row))
	}

	hasMore := len(outputs) > limit
	if hasMore {
		outputs = outputs[:limit]
	}

	var lastDAAScore uint64
	if len(outputs) > 0 {
		lastDAAScore = outputs[len(outputs)-1].BlockDAAScore
	}

	return &app.ScanResult{
		Outputs:      outputs,
		LastDAAScore: lastDAAScore,
		HasMore:      hasMore,
	}, nil
}

// ListOutputs lists stealth outputs with cursor-based pagination.
func (r *Repository) ListOutputs(ctx context.Context, limit int, cursor string, unspentOnly bool, anchorHint string) (*app.ListResult, error) {
	var cursorDAAScore uint64
	var cursorTxID string
	hasCursor := false

	// Parse cursor (format: "daa_score:tx_id" base64 encoded)
	if cursor != "" {
		decoded, err := base64.StdEncoding.DecodeString(cursor)
		if err != nil {
			return nil, fmt.Errorf("%w: base64 decode failed", app.ErrInvalidCursor)
		}
		parts := strings.SplitN(string(decoded), ":", 2)
		if len(parts) != 2 {
			return nil, fmt.Errorf("%w: expected format daa_score:tx_id", app.ErrInvalidCursor)
		}
		parsedScore, err := strconv.ParseUint(parts[0], 10, 64)
		if err != nil {
			return nil, fmt.Errorf("%w: invalid daa_score", app.ErrInvalidCursor)
		}
		cursorDAAScore = parsedScore
		cursorTxID = parts[1]
		if cursorTxID == "" {
			return nil, fmt.Errorf("%w: empty transaction_id", app.ErrInvalidCursor)
		}
		hasCursor = true
	}

	queryLimit := int32(limit + 1)
	var outputs []domain.StealthOutput

	// Select appropriate query based on filter combination
	switch {
	case unspentOnly && anchorHint != "" && hasCursor:
		rows, err := r.q.ListStealthOutputsUnspentByAnchorWithCursor(ctx, sqlcdb.ListStealthOutputsUnspentByAnchorWithCursorParams{
			AnchorHint:    pgtype.Text{String: anchorHint, Valid: true},
			BlockDaaScore: int64(cursorDAAScore),
			TransactionID: cursorTxID,
			Limit:         queryLimit,
		})
		if err != nil {
			return nil, err
		}
		outputs = mapUnspentByAnchorWithCursorRows(rows)

	case unspentOnly && anchorHint != "":
		rows, err := r.q.ListStealthOutputsUnspentByAnchor(ctx, sqlcdb.ListStealthOutputsUnspentByAnchorParams{
			AnchorHint: pgtype.Text{String: anchorHint, Valid: true},
			Limit:      queryLimit,
		})
		if err != nil {
			return nil, err
		}
		outputs = mapUnspentByAnchorRows(rows)

	case unspentOnly && hasCursor:
		rows, err := r.q.ListStealthOutputsUnspentWithCursor(ctx, sqlcdb.ListStealthOutputsUnspentWithCursorParams{
			BlockDaaScore: int64(cursorDAAScore),
			TransactionID: cursorTxID,
			Limit:         queryLimit,
		})
		if err != nil {
			return nil, err
		}
		outputs = mapUnspentWithCursorRows(rows)

	case unspentOnly:
		rows, err := r.q.ListStealthOutputsUnspent(ctx, queryLimit)
		if err != nil {
			return nil, err
		}
		outputs = mapUnspentRows(rows)

	case anchorHint != "" && hasCursor:
		rows, err := r.q.ListStealthOutputsByAnchorWithCursor(ctx, sqlcdb.ListStealthOutputsByAnchorWithCursorParams{
			AnchorHint:    pgtype.Text{String: anchorHint, Valid: true},
			BlockDaaScore: int64(cursorDAAScore),
			TransactionID: cursorTxID,
			Limit:         queryLimit,
		})
		if err != nil {
			return nil, err
		}
		outputs = mapByAnchorWithCursorRows(rows)

	case anchorHint != "":
		rows, err := r.q.ListStealthOutputsByAnchor(ctx, sqlcdb.ListStealthOutputsByAnchorParams{
			AnchorHint: pgtype.Text{String: anchorHint, Valid: true},
			Limit:      queryLimit,
		})
		if err != nil {
			return nil, err
		}
		outputs = mapByAnchorRows(rows)

	case hasCursor:
		rows, err := r.q.ListStealthOutputsAllWithCursor(ctx, sqlcdb.ListStealthOutputsAllWithCursorParams{
			BlockDaaScore: int64(cursorDAAScore),
			TransactionID: cursorTxID,
			Limit:         queryLimit,
		})
		if err != nil {
			return nil, err
		}
		outputs = mapAllWithCursorRows(rows)

	default:
		rows, err := r.q.ListStealthOutputsAll(ctx, queryLimit)
		if err != nil {
			return nil, err
		}
		outputs = mapAllRows(rows)
	}

	var nextCursor string
	if limit > 0 && len(outputs) > limit {
		outputs = outputs[:limit]
	}
	if len(outputs) > 0 && limit > 0 && len(outputs) == limit {
		lastOutput := outputs[len(outputs)-1]
		cursorData := fmt.Sprintf("%d:%s", lastOutput.BlockDAAScore, lastOutput.TransactionID)
		nextCursor = base64.StdEncoding.EncodeToString([]byte(cursorData))
	}

	return &app.ListResult{
		Outputs:    outputs,
		NextCursor: nextCursor,
	}, nil
}

// GetStats retrieves aggregated stealth statistics.
func (r *Repository) GetStats(ctx context.Context) (*app.StatsResult, error) {
	row, err := r.q.GetStealthStats(ctx)
	if err != nil {
		return nil, err
	}

	totalAmount, err := types.SompiFromInt64(row.TotalAmount)
	if err != nil {
		return nil, fmt.Errorf("stealth total amount: %w", err)
	}
	unspentAmount, err := types.SompiFromInt64(row.UnspentAmount)
	if err != nil {
		return nil, fmt.Errorf("stealth unspent amount: %w", err)
	}

	return &app.StatsResult{
		TotalOutputs:       row.TotalOutputs,
		TotalUnspent:       row.TotalUnspent,
		TotalAmountSompi:   uint64(totalAmount),
		UnspentAmountSompi: uint64(unspentAmount),
	}, nil
}

// Helper functions to map sqlc rows to domain types

func mapScanRow(row *sqlcdb.ScanByViewTagRow) domain.StealthOutput {
	o := domain.StealthOutput{
		TransactionID:     row.TransactionID,
		OutputIndex:       int(row.OutputIndex),
		ViewTag:           uint8(row.ViewTag),
		EphemeralPubkey:   row.EphemeralPubkey,
		DestinationPubkey: row.DestinationPubkey,
		Amount:            row.Amount,
		BlockHash:         row.BlockHash,
		BlockDAAScore:     uint64(row.BlockDaaScore),
		BlockTime:         row.BlockTime,
		IsCoinbase:        row.IsCoinbase,
		IsSpent:           row.IsSpent,
	}
	if row.AnchorHint.Valid {
		o.AnchorHint = &row.AnchorHint.String
	}
	return o
}

func mapAllRows(rows []*sqlcdb.ListStealthOutputsAllRow) []domain.StealthOutput {
	outputs := make([]domain.StealthOutput, len(rows))
	for i, row := range rows {
		outputs[i] = domain.StealthOutput{
			TransactionID:     row.TransactionID,
			OutputIndex:       int(row.OutputIndex),
			ViewTag:           uint8(row.ViewTag),
			EphemeralPubkey:   row.EphemeralPubkey,
			DestinationPubkey: row.DestinationPubkey,
			Amount:            row.Amount,
			BlockHash:         row.BlockHash,
			BlockDAAScore:     uint64(row.BlockDaaScore),
			BlockTime:         row.BlockTime,
			IsCoinbase:        row.IsCoinbase,
			IsSpent:           row.IsSpent,
		}
		if row.AnchorHint.Valid {
			outputs[i].AnchorHint = &row.AnchorHint.String
		}
	}
	return outputs
}

func mapAllWithCursorRows(rows []*sqlcdb.ListStealthOutputsAllWithCursorRow) []domain.StealthOutput {
	outputs := make([]domain.StealthOutput, len(rows))
	for i, row := range rows {
		outputs[i] = domain.StealthOutput{
			TransactionID:     row.TransactionID,
			OutputIndex:       int(row.OutputIndex),
			ViewTag:           uint8(row.ViewTag),
			EphemeralPubkey:   row.EphemeralPubkey,
			DestinationPubkey: row.DestinationPubkey,
			Amount:            row.Amount,
			BlockHash:         row.BlockHash,
			BlockDAAScore:     uint64(row.BlockDaaScore),
			BlockTime:         row.BlockTime,
			IsCoinbase:        row.IsCoinbase,
			IsSpent:           row.IsSpent,
		}
		if row.AnchorHint.Valid {
			outputs[i].AnchorHint = &row.AnchorHint.String
		}
	}
	return outputs
}

func mapUnspentRows(rows []*sqlcdb.ListStealthOutputsUnspentRow) []domain.StealthOutput {
	outputs := make([]domain.StealthOutput, len(rows))
	for i, row := range rows {
		outputs[i] = domain.StealthOutput{
			TransactionID:     row.TransactionID,
			OutputIndex:       int(row.OutputIndex),
			ViewTag:           uint8(row.ViewTag),
			EphemeralPubkey:   row.EphemeralPubkey,
			DestinationPubkey: row.DestinationPubkey,
			Amount:            row.Amount,
			BlockHash:         row.BlockHash,
			BlockDAAScore:     uint64(row.BlockDaaScore),
			BlockTime:         row.BlockTime,
			IsCoinbase:        row.IsCoinbase,
			IsSpent:           row.IsSpent,
		}
		if row.AnchorHint.Valid {
			outputs[i].AnchorHint = &row.AnchorHint.String
		}
	}
	return outputs
}

func mapUnspentWithCursorRows(rows []*sqlcdb.ListStealthOutputsUnspentWithCursorRow) []domain.StealthOutput {
	outputs := make([]domain.StealthOutput, len(rows))
	for i, row := range rows {
		outputs[i] = domain.StealthOutput{
			TransactionID:     row.TransactionID,
			OutputIndex:       int(row.OutputIndex),
			ViewTag:           uint8(row.ViewTag),
			EphemeralPubkey:   row.EphemeralPubkey,
			DestinationPubkey: row.DestinationPubkey,
			Amount:            row.Amount,
			BlockHash:         row.BlockHash,
			BlockDAAScore:     uint64(row.BlockDaaScore),
			BlockTime:         row.BlockTime,
			IsCoinbase:        row.IsCoinbase,
			IsSpent:           row.IsSpent,
		}
		if row.AnchorHint.Valid {
			outputs[i].AnchorHint = &row.AnchorHint.String
		}
	}
	return outputs
}

func mapByAnchorRows(rows []*sqlcdb.ListStealthOutputsByAnchorRow) []domain.StealthOutput {
	outputs := make([]domain.StealthOutput, len(rows))
	for i, row := range rows {
		outputs[i] = domain.StealthOutput{
			TransactionID:     row.TransactionID,
			OutputIndex:       int(row.OutputIndex),
			ViewTag:           uint8(row.ViewTag),
			EphemeralPubkey:   row.EphemeralPubkey,
			DestinationPubkey: row.DestinationPubkey,
			Amount:            row.Amount,
			BlockHash:         row.BlockHash,
			BlockDAAScore:     uint64(row.BlockDaaScore),
			BlockTime:         row.BlockTime,
			IsCoinbase:        row.IsCoinbase,
			IsSpent:           row.IsSpent,
		}
		if row.AnchorHint.Valid {
			outputs[i].AnchorHint = &row.AnchorHint.String
		}
	}
	return outputs
}

func mapByAnchorWithCursorRows(rows []*sqlcdb.ListStealthOutputsByAnchorWithCursorRow) []domain.StealthOutput {
	outputs := make([]domain.StealthOutput, len(rows))
	for i, row := range rows {
		outputs[i] = domain.StealthOutput{
			TransactionID:     row.TransactionID,
			OutputIndex:       int(row.OutputIndex),
			ViewTag:           uint8(row.ViewTag),
			EphemeralPubkey:   row.EphemeralPubkey,
			DestinationPubkey: row.DestinationPubkey,
			Amount:            row.Amount,
			BlockHash:         row.BlockHash,
			BlockDAAScore:     uint64(row.BlockDaaScore),
			BlockTime:         row.BlockTime,
			IsCoinbase:        row.IsCoinbase,
			IsSpent:           row.IsSpent,
		}
		if row.AnchorHint.Valid {
			outputs[i].AnchorHint = &row.AnchorHint.String
		}
	}
	return outputs
}

func mapUnspentByAnchorRows(rows []*sqlcdb.ListStealthOutputsUnspentByAnchorRow) []domain.StealthOutput {
	outputs := make([]domain.StealthOutput, len(rows))
	for i, row := range rows {
		outputs[i] = domain.StealthOutput{
			TransactionID:     row.TransactionID,
			OutputIndex:       int(row.OutputIndex),
			ViewTag:           uint8(row.ViewTag),
			EphemeralPubkey:   row.EphemeralPubkey,
			DestinationPubkey: row.DestinationPubkey,
			Amount:            row.Amount,
			BlockHash:         row.BlockHash,
			BlockDAAScore:     uint64(row.BlockDaaScore),
			BlockTime:         row.BlockTime,
			IsCoinbase:        row.IsCoinbase,
			IsSpent:           row.IsSpent,
		}
		if row.AnchorHint.Valid {
			outputs[i].AnchorHint = &row.AnchorHint.String
		}
	}
	return outputs
}

func mapUnspentByAnchorWithCursorRows(rows []*sqlcdb.ListStealthOutputsUnspentByAnchorWithCursorRow) []domain.StealthOutput {
	outputs := make([]domain.StealthOutput, len(rows))
	for i, row := range rows {
		outputs[i] = domain.StealthOutput{
			TransactionID:     row.TransactionID,
			OutputIndex:       int(row.OutputIndex),
			ViewTag:           uint8(row.ViewTag),
			EphemeralPubkey:   row.EphemeralPubkey,
			DestinationPubkey: row.DestinationPubkey,
			Amount:            row.Amount,
			BlockHash:         row.BlockHash,
			BlockDAAScore:     uint64(row.BlockDaaScore),
			BlockTime:         row.BlockTime,
			IsCoinbase:        row.IsCoinbase,
			IsSpent:           row.IsSpent,
		}
		if row.AnchorHint.Valid {
			outputs[i].AnchorHint = &row.AnchorHint.String
		}
	}
	return outputs
}
