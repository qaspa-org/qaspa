package app

import (
	"context"
	"regexp"
	"strings"

	"github.com/qaspa-org/qaspa/services/api/internal/features/search/domain"
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
)

var (
	// hashRegex matches 64 hex characters (block hash or transaction ID).
	hashRegex = regexp.MustCompile(`^[a-fA-F0-9]{64}$`)

	// addressRegex validates address format (prefix + bech32 chars).
	// Kaspa addresses: prefix:q + 61-63 bech32 chars (standard mainnet length)
	addressRegex = regexp.MustCompile(`^(kaspa|kaspatest|kaspadev|qaspa|qaspatest|qaspadev):q[a-z0-9]{61,63}$`)
)

// SearchUseCase handles universal search functionality.
type SearchUseCase struct {
	blocks         BlockSearcher
	txs            TransactionSearcher
	addrs          AddressSearcher
	addressProfile string
}

// NewSearchUseCase creates a new SearchUseCase.
func NewSearchUseCase(blocks BlockSearcher, txs TransactionSearcher, addrs AddressSearcher, addressProfile string) *SearchUseCase {
	return &SearchUseCase{
		blocks:         blocks,
		txs:            txs,
		addrs:          addrs,
		addressProfile: addressProfile,
	}
}

// SearchInput represents input for search use case.
type SearchInput struct {
	Query string
}

// Execute performs a search based on the query type.
func (uc *SearchUseCase) Execute(ctx context.Context, input SearchInput) (*domain.SearchResult, error) {
	query := strings.TrimSpace(input.Query)
	if query == "" {
		return nil, domain.ErrQueryRequired
	}

	// Stealth addresses are not supported
	if strings.HasPrefix(query, "qs:") || strings.HasPrefix(query, "qstest:") {
		return nil, domain.ErrStealthAddress
	}

	// 64 hex characters = block hash or transaction ID
	if hashRegex.MatchString(query) {
		return uc.searchByHash(ctx, strings.ToLower(query))
	}

	// Compact PQ addresses require both a valid codec and the configured profile.
	if types.IsPQAddressCandidate(query) {
		canonical, _, err := types.ParsePQAddressForProfile(query, uc.addressProfile)
		if err != nil {
			return nil, domain.ErrInvalidQueryFormat
		}
		return uc.searchByAddress(ctx, canonical)
	}
	if uc.addressProfile != "" {
		return nil, domain.ErrInvalidQueryFormat
	}

	// Check if it's an address (normalize to lowercase for bech32 compatibility)
	queryLower := strings.ToLower(query)
	if addressRegex.MatchString(queryLower) {
		return uc.searchByAddress(ctx, queryLower)
	}

	return nil, domain.ErrInvalidQueryFormat
}

func (uc *SearchUseCase) searchByHash(ctx context.Context, hash string) (*domain.SearchResult, error) {
	// Check block first (faster - PRIMARY KEY lookup)
	exists, err := uc.blocks.ExistsByHash(ctx, hash)
	if err != nil {
		return nil, err
	}
	if exists {
		block, err := uc.blocks.GetByHash(ctx, hash)
		if err != nil {
			return nil, err
		}
		return &domain.SearchResult{
			Type:  domain.SearchResultBlock,
			Block: block,
		}, nil
	}

	// Then check transaction
	exists, err = uc.txs.ExistsByID(ctx, hash)
	if err != nil {
		return nil, err
	}
	if exists {
		tx, err := uc.txs.GetByID(ctx, hash)
		if err != nil {
			return nil, err
		}
		return &domain.SearchResult{
			Type:        domain.SearchResultTransaction,
			Transaction: tx,
		}, nil
	}

	return nil, domain.ErrNotFound
}

func (uc *SearchUseCase) searchByAddress(ctx context.Context, addr string) (*domain.SearchResult, error) {
	// Normalize address prefix (qaspa -> kaspa)
	normalized := normalizeAddress(addr)

	hasActivity, err := uc.addrs.HasActivity(ctx, normalized)
	if err != nil {
		return nil, err
	}
	if !hasActivity {
		return nil, domain.ErrNotFound
	}

	balance, err := uc.addrs.GetBalance(ctx, normalized)
	if err != nil {
		return nil, err
	}

	txCount, err := uc.addrs.GetTransactionCount(ctx, normalized)
	if err != nil {
		return nil, err
	}

	return &domain.SearchResult{
		Type: domain.SearchResultAddress,
		Address: &domain.AddressInfo{
			Address:          normalized,
			Balance:          balance,
			TransactionCount: txCount,
		},
	}, nil
}

func normalizeAddress(addr string) string {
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
