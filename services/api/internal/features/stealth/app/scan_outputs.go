package app

import (
	"context"
)

// ScanOutputsUseCase handles scanning stealth outputs by view tag.
type ScanOutputsUseCase struct {
	repo StealthRepository
}

// NewScanOutputsUseCase creates a new ScanOutputsUseCase.
func NewScanOutputsUseCase(repo StealthRepository) *ScanOutputsUseCase {
	return &ScanOutputsUseCase{repo: repo}
}

// ScanOutputsInput represents input for ScanOutputs use case.
type ScanOutputsInput struct {
	ViewTag      uint8
	FromDAAScore uint64
	Cursor       string
	Limit        int
}

// Execute scans stealth outputs by view tag.
func (uc *ScanOutputsUseCase) Execute(ctx context.Context, input ScanOutputsInput) (*ScanResult, error) {
	if input.Limit <= 0 {
		input.Limit = 1000
	}
	if input.Limit > 10000 {
		input.Limit = 10000
	}

	return uc.repo.ScanByViewTag(ctx, input.ViewTag, input.FromDAAScore, input.Cursor, input.Limit)
}
