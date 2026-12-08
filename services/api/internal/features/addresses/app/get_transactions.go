package app

import (
	"context"
	"strings"

	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/domain"
)

// GetTransactionsUseCase handles getting address transactions.
type GetTransactionsUseCase struct {
	repo AddressRepository
}

// NewGetTransactionsUseCase creates a new GetTransactionsUseCase.
func NewGetTransactionsUseCase(repo AddressRepository) *GetTransactionsUseCase {
	return &GetTransactionsUseCase{repo: repo}
}

// GetTransactionsInput represents input for GetTransactions use case.
type GetTransactionsInput struct {
	Address string
	Limit   int
	Offset  int
}

// GetTransactionsOutput represents output for GetTransactions use case.
type GetTransactionsOutput struct {
	Transactions []domain.AddressTransaction
	Total        int
}

// Execute gets transactions for an address.
func (uc *GetTransactionsUseCase) Execute(ctx context.Context, input GetTransactionsInput) (*GetTransactionsOutput, error) {
	// Reject stealth addresses
	if strings.HasPrefix(input.Address, "qs:") || strings.HasPrefix(input.Address, "qstest:") {
		return nil, domain.ErrStealthAddress
	}

	if input.Limit <= 0 {
		input.Limit = 20
	}
	if input.Limit > 100 {
		input.Limit = 100
	}

	address := normalizeAddress(input.Address)
	txs, total, err := uc.repo.GetTransactions(ctx, address, input.Limit, input.Offset)
	if err != nil {
		return nil, err
	}

	return &GetTransactionsOutput{
		Transactions: txs,
		Total:        total,
	}, nil
}

// GetTransactionCountUseCase handles getting address transaction count.
type GetTransactionCountUseCase struct {
	repo AddressRepository
}

// NewGetTransactionCountUseCase creates a new GetTransactionCountUseCase.
func NewGetTransactionCountUseCase(repo AddressRepository) *GetTransactionCountUseCase {
	return &GetTransactionCountUseCase{repo: repo}
}

// Execute gets transaction count for an address.
func (uc *GetTransactionCountUseCase) Execute(ctx context.Context, address string) (int, error) {
	if strings.HasPrefix(address, "qs:") || strings.HasPrefix(address, "qstest:") {
		return 0, domain.ErrStealthAddress
	}

	address = normalizeAddress(address)
	return uc.repo.GetTransactionCount(ctx, address)
}
