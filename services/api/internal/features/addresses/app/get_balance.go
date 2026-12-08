package app

import (
	"context"
	"regexp"
	"strings"

	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/domain"
)

// addressRegex validates basic address format (prefix + bech32 chars)
var addressRegex = regexp.MustCompile(`^(kaspa|kaspatest|kaspadev|qaspa|qaspatest|qaspadev):q[a-z0-9]{40,100}$`)

// GetBalanceUseCase handles getting address balance.
type GetBalanceUseCase struct {
	repo AddressRepository
}

// NewGetBalanceUseCase creates a new GetBalanceUseCase.
func NewGetBalanceUseCase(repo AddressRepository) *GetBalanceUseCase {
	return &GetBalanceUseCase{repo: repo}
}

// GetBalanceInput represents input for GetBalance use case.
type GetBalanceInput struct {
	Address string
}

// Execute gets balance for an address.
func (uc *GetBalanceUseCase) Execute(ctx context.Context, input GetBalanceInput) (*domain.Balance, error) {
	// Reject stealth addresses
	if strings.HasPrefix(input.Address, "qs:") || strings.HasPrefix(input.Address, "qstest:") {
		return nil, domain.ErrStealthAddress
	}

	// Validate address format
	if !addressRegex.MatchString(input.Address) {
		return nil, domain.ErrInvalidAddress
	}

	// Normalize address prefix (kaspa* -> kaspa, qaspa* -> kaspa)
	address := normalizeAddress(input.Address)

	// Validate address format after normalization to catch any edge cases
	if !addressRegex.MatchString(address) {
		return nil, domain.ErrInvalidAddress
	}

	balance, err := uc.repo.GetBalance(ctx, address)
	if err != nil {
		return nil, err
	}

	return balance, nil
}

func normalizeAddress(addr string) string {
	// Accept both kaspa and qaspa prefixes
	if strings.HasPrefix(addr, "qaspa:") {
		return "kaspa:" + strings.TrimPrefix(addr, "qaspa:")
	}
	if strings.HasPrefix(addr, "qaspatest:") {
		return "kaspatest:" + strings.TrimPrefix(addr, "qaspatest:")
	}
	if strings.HasPrefix(addr, "qaspadev:") {
		return "kaspadev:" + strings.TrimPrefix(addr, "qaspadev:")
	}
	return addr
}
