package app

import (
	"context"
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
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

// PQOnly is set at startup for a pq-devnet-1 deployment (ADDRESS_PROFILE=pq-devnet-1): only that profile's
// addresses are accepted, so a legacy-prefix address is rejected instead of answering with an unverifiable zero.
var PQOnly bool

// canonicalAddress validates an address and returns the form stored by the indexer. A pq-devnet-1 address is decoded
// strictly (Core corpus rules); legacy prefixes keep their previous handling on other profiles.
func canonicalAddress(raw string) (string, error) {
	if strings.HasPrefix(raw, "qs:") || strings.HasPrefix(raw, "qstest:") {
		return "", domain.ErrStealthAddress
	}
	if types.IsPQAddressCandidate(raw) {
		canonical, _, err := types.ParsePQAddress(raw)
		if err != nil {
			return "", domain.ErrInvalidAddress
		}
		return canonical, nil
	}
	if PQOnly || !addressRegex.MatchString(raw) {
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
