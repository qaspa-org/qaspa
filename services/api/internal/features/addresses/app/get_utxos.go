package app

import (
	"context"
	"strings"

	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/domain"
)

// GetUtxosUseCase handles getting address UTXOs.
type GetUtxosUseCase struct {
	repo AddressRepository
}

// NewGetUtxosUseCase creates a new GetUtxosUseCase.
func NewGetUtxosUseCase(repo AddressRepository) *GetUtxosUseCase {
	return &GetUtxosUseCase{repo: repo}
}

// GetUtxosInput represents input for GetUtxos use case.
type GetUtxosInput struct {
	Address string
	Limit   int
	Offset  int
}

// GetUtxosOutput represents output for GetUtxos use case.
type GetUtxosOutput struct {
	UTXOs []domain.UTXO
	Total int
}

// Execute gets UTXOs for an address.
func (uc *GetUtxosUseCase) Execute(ctx context.Context, input GetUtxosInput) (*GetUtxosOutput, error) {
	// Reject stealth addresses
	if strings.HasPrefix(input.Address, "qs:") || strings.HasPrefix(input.Address, "qstest:") {
		return nil, domain.ErrStealthAddress
	}

	if input.Limit <= 0 {
		input.Limit = 50
	}
	if input.Limit > 500 {
		input.Limit = 500
	}

	address := normalizeAddress(input.Address)
	utxos, total, err := uc.repo.GetUTXOs(ctx, address, input.Limit, input.Offset)
	if err != nil {
		return nil, err
	}

	return &GetUtxosOutput{
		UTXOs: utxos,
		Total: total,
	}, nil
}
