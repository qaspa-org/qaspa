package app

import (
	"context"

	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/domain"
)

// MaxBulkAddresses is the maximum number of addresses allowed in bulk requests.
const MaxBulkAddresses = 100

// SearchBalancesUseCase handles getting balances for multiple addresses.
type SearchBalancesUseCase struct {
	repo AddressRepository
}

// NewSearchBalancesUseCase creates a new SearchBalancesUseCase.
func NewSearchBalancesUseCase(repo AddressRepository) *SearchBalancesUseCase {
	return &SearchBalancesUseCase{repo: repo}
}

// SearchBalancesInput represents input for SearchBalances use case.
type SearchBalancesInput struct {
	Addresses []string
}

// Execute gets balances for multiple addresses.
func (uc *SearchBalancesUseCase) Execute(ctx context.Context, input SearchBalancesInput) ([]*domain.Balance, error) {
	// Validate count
	if len(input.Addresses) == 0 {
		return nil, domain.ErrEmptyAddressList
	}
	if len(input.Addresses) > MaxBulkAddresses {
		return nil, domain.ErrTooManyAddresses
	}

	// Validate and normalize addresses
	normalizedAddresses := make([]string, len(input.Addresses))
	for i, addr := range input.Addresses {
		address, err := canonicalAddress(addr)
		if err != nil {
			return nil, err
		}
		normalizedAddresses[i] = address
	}

	return uc.repo.GetBalances(ctx, normalizedAddresses)
}
