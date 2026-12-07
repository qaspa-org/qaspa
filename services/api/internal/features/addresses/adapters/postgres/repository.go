package postgres

import (
	"context"
	"fmt"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/domain"
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
)

// Repository implements AddressRepository using sqlc.
type Repository struct {
	q *sqlcdb.Queries
}

// NewRepository creates a new PostgreSQL address repository.
func NewRepository(q *sqlcdb.Queries) *Repository {
	return &Repository{q: q}
}

var _ app.AddressRepository = (*Repository)(nil)

// GetBalance retrieves balance for an address.
func (r *Repository) GetBalance(ctx context.Context, address string) (*domain.Balance, error) {
	balance, err := r.q.GetAddressBalance(ctx, address)
	if err != nil {
		return nil, err
	}

	sompi, err := types.SompiFromInt64(balance)
	if err != nil {
		return nil, fmt.Errorf("balance for %s: %w", address, err)
	}

	return &domain.Balance{
		Address: address,
		Balance: uint64(sompi),
	}, nil
}

// GetBalances retrieves balances for multiple addresses.
func (r *Repository) GetBalances(ctx context.Context, addresses []string) ([]*domain.Balance, error) {
	if len(addresses) == 0 {
		return []*domain.Balance{}, nil
	}

	rows, err := r.q.GetAddressBalances(ctx, addresses)
	if err != nil {
		return nil, err
	}

	// Create a map to store balances by address
	balanceMap := make(map[string]uint64, len(rows))
	for _, row := range rows {
		sompi, err := types.SompiFromInt64(row.Balance)
		if err != nil {
			return nil, fmt.Errorf("balance for %s: %w", row.Address, err)
		}
		balanceMap[row.Address] = uint64(sompi)
	}

	// Return balances in the same order as input, with 0 for missing addresses
	balances := make([]*domain.Balance, len(addresses))
	for i, addr := range addresses {
		balances[i] = &domain.Balance{
			Address: addr,
			Balance: balanceMap[addr], // Will be 0 if not found
		}
	}

	return balances, nil
}

// GetUTXOs retrieves UTXOs for an address.
func (r *Repository) GetUTXOs(ctx context.Context, address string, limit, offset int) ([]domain.UTXO, int, error) {
	// Get total count
	total, err := r.q.CountAddressUTXOs(ctx, address)
	if err != nil {
		return nil, 0, err
	}

	// Get UTXOs
	rows, err := r.q.GetAddressUTXOs(ctx, sqlcdb.GetAddressUTXOsParams{
		Address: address,
		Limit:   int32(limit),
		Offset:  int32(offset),
	})
	if err != nil {
		return nil, 0, err
	}

	utxos := make([]domain.UTXO, len(rows))
	for i, row := range rows {
		utxos[i] = domain.UTXO{
			TransactionID: row.TransactionID,
			Index:         int(row.OutputIndex),
			Amount:        row.Amount,
			ScriptType:    row.ScriptType,
			Script:        row.ScriptPublicKey,
			ScriptVersion: uint16(row.ScriptVersion),
			IsCoinbase:    row.IsCoinbase,
			BlockDAAScore: uint64(row.BlockDaaScore),
		}
	}

	return utxos, int(total), nil
}

// GetTransactions retrieves transactions for an address.
func (r *Repository) GetTransactions(ctx context.Context, address string, limit, offset int) ([]domain.AddressTransaction, int, error) {
	// Get total count
	total, err := r.q.CountAddressTransactions(ctx, address)
	if err != nil {
		return nil, 0, err
	}

	// Get transactions
	rows, err := r.q.GetAddressTransactions(ctx, sqlcdb.GetAddressTransactionsParams{
		Address: address,
		Limit:   int32(limit),
		Offset:  int32(offset),
	})
	if err != nil {
		return nil, 0, err
	}

	txs := make([]domain.AddressTransaction, len(rows))
	for i, row := range rows {
		txs[i] = domain.AddressTransaction{
			TransactionID: row.TransactionID,
			BlockDAAScore: uint64(row.BlockDaaScore),
			BlockTime:     row.BlockTime,
			Received:      uint64(row.Received),
			Spent:         uint64(row.Spent),
		}
	}

	return txs, int(total), nil
}

// GetTransactionCount returns the count of transactions for an address.
func (r *Repository) GetTransactionCount(ctx context.Context, address string) (int, error) {
	count, err := r.q.GetAddressTransactionCount(ctx, address)
	return int(count), err
}

// TopAddress represents an address with its balance for ranking.
type TopAddress struct {
	Address string
	Amount  uint64
}

// GetTopAddresses returns top addresses by balance.
func (r *Repository) GetTopAddresses(ctx context.Context, limit int) ([]TopAddress, error) {
	// Enforce maximum limit
	const maxLimit = 10000
	if limit <= 0 {
		limit = 100
	} else if limit > maxLimit {
		limit = maxLimit
	}

	rows, err := r.q.GetTopAddresses(ctx, int32(limit))
	if err != nil {
		return nil, err
	}

	addresses := make([]TopAddress, len(rows))
	for i, row := range rows {
		sompi, err := types.SompiFromInt64(row.TotalAmount)
		if err != nil {
			return nil, fmt.Errorf("top address %s: %w", row.Address, err)
		}
		addresses[i] = TopAddress{
			Address: row.Address,
			Amount:  uint64(sompi),
		}
	}

	return addresses, nil
}

// AddressDistributionTier represents a tier in address distribution.
type AddressDistributionTier struct {
	Tier   int
	Count  int
	Amount uint64
}

// AddressName represents an address with a label/name.
type AddressName struct {
	Address string
	Name    string
}

// GetAddressNames returns known address names/labels.
// Returns empty array since address_names table doesn't exist yet.
func (r *Repository) GetAddressNames(ctx context.Context) ([]AddressName, error) {
	// Table doesn't exist in current schema, return empty array
	return []AddressName{}, nil
}

// GetAddressDistribution returns address distribution by balance tiers.
func (r *Repository) GetAddressDistribution(ctx context.Context) ([]AddressDistributionTier, error) {
	const sompiPerKAS int64 = 100000000

	rows, err := r.q.GetAddressDistribution(ctx, sqlcdb.GetAddressDistributionParams{
		Tier1: sompiPerKAS,         // < 1 KAS
		Tier2: 100 * sompiPerKAS,   // < 100 KAS
		Tier3: 10000 * sompiPerKAS, // < 10000 KAS
	})
	if err != nil {
		return nil, err
	}

	// Initialize all 4 tiers
	tiers := make([]AddressDistributionTier, 4)
	for _, row := range rows {
		tier := int(row.Tier)
		if tier >= 0 && tier < 4 {
			sompi, err := types.SompiFromInt64(row.TotalAmount)
			if err != nil {
				return nil, fmt.Errorf("distribution tier %d: %w", tier, err)
			}
			tiers[tier] = AddressDistributionTier{
				Tier:   tier,
				Count:  int(row.Count),
				Amount: uint64(sompi),
			}
		}
	}

	return tiers, nil
}
