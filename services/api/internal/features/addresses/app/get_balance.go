package app

import (
	"context"
	"regexp"
	"strings"

	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/domain"
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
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
	address, err := canonicalAddress(input.Address)
	if err != nil {
		return nil, err
	}

	balance, err := uc.repo.GetBalance(ctx, address)
	if err != nil {
		return nil, err
	}

	return balance, nil
}

// PQProfile is set once at startup from the validated ADDRESS_PROFILE. An exact
// named profile rejects foreign and legacy addresses before a repository read.
// Empty preserves the existing generic Services address behavior.
var PQProfile string

// canonicalAddress validates an address and returns the form stored by the indexer.
// Compact PQ addresses use the strict codec and the configured identity together.
func canonicalAddress(raw string) (string, error) {
	if strings.HasPrefix(raw, "qs:") || strings.HasPrefix(raw, "qstest:") {
		return "", domain.ErrStealthAddress
	}
	if types.IsPQAddressCandidate(raw) {
		canonical, _, err := types.ParsePQAddressForProfile(raw, PQProfile)
		if err != nil {
			return "", domain.ErrInvalidAddress
		}
		return canonical, nil
	}
	if PQProfile != "" || !addressRegex.MatchString(raw) {
		return "", domain.ErrInvalidAddress
	}
	address := normalizeAddress(raw)
	if !addressRegex.MatchString(address) {
		return "", domain.ErrInvalidAddress
	}
	return address, nil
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
