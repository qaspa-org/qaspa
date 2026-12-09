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
func (r *Repository) ScanByViewTag(ctx context.Context, viewTag uint8, fromDAAScore uint64, cursor string, limit int) (*app.ScanResult, error) {
	queryLimit := int32(limit + 1)
	outputs := make([]domain.StealthOutput, 0, queryLimit)

	if cursor == "" {
		rows, err := r.q.ScanByViewTag(ctx, sqlcdb.ScanByViewTagParams{
			ViewTag:       int16(viewTag),
			BlockDaaScore: int64(fromDAAScore),
			Limit:         queryLimit,
		})
		if err != nil {
			return nil, err
		}
		for _, row := range rows {
			outputs = append(outputs, mapScanRow(row))
		}
	} else {
		cursorDAAScore, cursorTxID, cursorOutputIndex, err := decodeScanCursor(cursor)
		if err != nil {
			return nil, err
		}
		rows, err := r.q.ScanByViewTagWithCursor(ctx, sqlcdb.ScanByViewTagWithCursorParams{
			ViewTag:              int16(viewTag),
			BlockDaaScore:        int64(fromDAAScore),
			CursorBlockDaaScore:  int64(cursorDAAScore),
			CursorTransactionID: cursorTxID,
			CursorOutputIndex:   cursorOutputIndex,
			Limit:               queryLimit,
		})
		if err != nil {
			return nil, err
		}
		for _, row := range rows {
			outputs = append(outputs, mapScanCursorRow(row))
		}
	}

	hasMore := len(outputs) > limit
	if hasMore {
		outputs = outputs[:limit]
	}

	var lastDAAScore uint64
	nextCursor := ""
	if len(outputs) > 0 {
		last := outputs[len(outputs)-1]
		lastDAAScore = last.BlockDAAScore
		if hasMore {
			nextCursor = encodeOutputCursor(last)
		}
	}

	return &app.ScanResult{
		Outputs:      outputs,
		LastDAAScore: lastDAAScore,
		HasMore:      hasMore,
		NextCursor:   nextCursor,
	}, nil
}

// ListOutputs lists stealth outputs with cursor-based pagination.
func (r *Repository) ListOutputs(ctx context.Context, limit int, cursor string, unspentOnly bool, anchorHint string) (*app.ListResult, error) {
	var cursorDAAScore uint64
	var cursorTxID string
	var cursorOutputIndex int32
	hasCursor := false

	if cursor != "" {
		var err error
		cursorDAAScore, cursorTxID, cursorOutputIndex, err = decodeOutputCursor(cursor)
		if err != nil {
			return nil, err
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
			OutputIndex:   cursorOutputIndex,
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
			OutputIndex:   cursorOutputIndex,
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
			OutputIndex:   cursorOutputIndex,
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
			OutputIndex:   cursorOutputIndex,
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

	outputs, nextCursor := paginateOutputs(outputs, limit)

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

func mapScanCursorRow(row *sqlcdb.ScanByViewTagWithCursorRow) domain.StealthOutput {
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


// encodeOutputCursor produces a stable keyset cursor for the full output ordering.
func encodeOutputCursor(output domain.StealthOutput) string {
	cursorData := fmt.Sprintf("%d:%s:%d", output.BlockDAAScore, output.TransactionID, output.OutputIndex)
	return base64.StdEncoding.EncodeToString([]byte(cursorData))
}

// decodeOutputCursor accepts the legacy two-field cursor and the current output-index cursor.
// Legacy cursors retain their previous "after this transaction" behavior.
func decodeOutputCursor(cursor string) (uint64, string, int32, error) {
	decoded, err := base64.StdEncoding.DecodeString(cursor)
	if err != nil {
		return 0, "", 0, fmt.Errorf("%w: base64 decode failed", app.ErrInvalidCursor)
	}
	parts := strings.Split(string(decoded), ":")
	if len(parts) != 2 && len(parts) != 3 {
		return 0, "", 0, fmt.Errorf("%w: expected format daa_score:tx_id[:output_index]", app.ErrInvalidCursor)
	}
	score, err := strconv.ParseUint(parts[0], 10, 64)
	if err != nil || score > uint64(1<<63-1) {
		return 0, "", 0, fmt.Errorf("%w: invalid daa_score", app.ErrInvalidCursor)
	}
	if parts[1] == "" {
		return 0, "", 0, fmt.Errorf("%w: empty transaction_id", app.ErrInvalidCursor)
	}
	outputIndex := int32(1<<31 - 1)
	if len(parts) == 3 {
		parsedIndex, err := strconv.ParseInt(parts[2], 10, 32)
		if err != nil || parsedIndex < 0 {
			return 0, "", 0, fmt.Errorf("%w: invalid output_index", app.ErrInvalidCursor)
		}
		outputIndex = int32(parsedIndex)
	}
	return score, parts[1], outputIndex, nil
}


// decodeScanCursor requires the full DAA/transaction/output key; a legacy list cursor cannot safely continue a scan.
func decodeScanCursor(cursor string) (uint64, string, int32, error) {
	decoded, err := base64.StdEncoding.DecodeString(cursor)
	if err != nil {
		return 0, "", 0, fmt.Errorf("%w: base64 decode failed", app.ErrInvalidCursor)
	}
	if strings.Count(string(decoded), ":") != 2 {
		return 0, "", 0, fmt.Errorf("%w: scan cursor must include output_index", app.ErrInvalidCursor)
	}
	return decodeOutputCursor(cursor)
}

// paginateOutputs returns a next cursor only when the limit+1 query proves another page exists.
func paginateOutputs(outputs []domain.StealthOutput, limit int) ([]domain.StealthOutput, string) {
	if limit <= 0 || len(outputs) <= limit {
		return outputs, ""
	}
	page := outputs[:limit]
	return page, encodeOutputCursor(page[len(page)-1])
}
