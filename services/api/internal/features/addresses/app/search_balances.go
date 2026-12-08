package app

import (
	"context"
	"strings"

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
		// Reject stealth addresses
		if strings.HasPrefix(addr, "qs:") || strings.HasPrefix(addr, "qstest:") {
			return nil, domain.ErrStealthAddress
		}

		// Validate address format
		if !addressRegex.MatchString(addr) {
			return nil, domain.ErrInvalidAddress
		}

		// Normalize address prefix
		normalizedAddresses[i] = normalizeAddress(addr)
	}

	return uc.repo.GetBalances(ctx, normalizedAddresses)
}
