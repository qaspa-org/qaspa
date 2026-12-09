package app

import (
	"context"
	"errors"

	"github.com/qaspa-org/qaspa/services/api/internal/features/stealth/domain"
)

// ErrInvalidCursor indicates a malformed pagination cursor.
var ErrInvalidCursor = errors.New("invalid cursor format")

// StealthRepository defines the interface for stealth data access.
type StealthRepository interface {
	GetBlockViewTags(ctx context.Context, blockHash string) (*domain.ViewTagsResult, error)
	ScanByViewTag(ctx context.Context, viewTag uint8, fromDAAScore uint64, cursor string, limit int) (*ScanResult, error)
	ListOutputs(ctx context.Context, limit int, cursor string, unspentOnly bool, anchorHint string) (*ListResult, error)
	GetStats(ctx context.Context) (*StatsResult, error)
}

// ScanResult represents result of scanning by view tag.
type ScanResult struct {
	Outputs      []domain.StealthOutput
	LastDAAScore uint64
	HasMore      bool
	NextCursor   string
}

// ListResult represents result of listing stealth outputs.
type ListResult struct {
	Outputs    []domain.StealthOutput
	NextCursor string
}

// StatsResult represents aggregated stealth statistics.
type StatsResult struct {
	TotalOutputs      int64
	TotalUnspent      int64
	TotalAmountSompi  uint64
	UnspentAmountSompi uint64
}
