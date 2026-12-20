package app_test

import (
	"context"
	"encoding/json"
	"errors"
	"os"
	"strings"
	"testing"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/mock"
	"github.com/stretchr/testify/require"

	"github.com/qaspa-org/qaspa/services/api/internal/features/search/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/search/domain"
)

// mockBlockSearcher is a mock implementation of BlockSearcher
type mockBlockSearcher struct {
	mock.Mock
}

func (m *mockBlockSearcher) ExistsByHash(ctx context.Context, hash string) (bool, error) {
	args := m.Called(ctx, hash)
	return args.Bool(0), args.Error(1)
}

func (m *mockBlockSearcher) GetByHash(ctx context.Context, hash string) (interface{}, error) {
	args := m.Called(ctx, hash)
	return args.Get(0), args.Error(1)
}

// mockTxSearcher is a mock implementation of TransactionSearcher
type mockTxSearcher struct {
	mock.Mock
}

func (m *mockTxSearcher) ExistsByID(ctx context.Context, txID string) (bool, error) {
	args := m.Called(ctx, txID)
	return args.Bool(0), args.Error(1)
}

func (m *mockTxSearcher) GetByID(ctx context.Context, txID string) (interface{}, error) {
	args := m.Called(ctx, txID)
	return args.Get(0), args.Error(1)
}

// mockAddressSearcher is a mock implementation of AddressSearcher
type mockAddressSearcher struct {
	mock.Mock
}

func (m *mockAddressSearcher) HasActivity(ctx context.Context, address string) (bool, error) {
	args := m.Called(ctx, address)
	return args.Bool(0), args.Error(1)
}

func (m *mockAddressSearcher) GetBalance(ctx context.Context, address string) (uint64, error) {
	args := m.Called(ctx, address)
	return args.Get(0).(uint64), args.Error(1)
}

func (m *mockAddressSearcher) GetTransactionCount(ctx context.Context, address string) (int, error) {
	args := m.Called(ctx, address)
	return args.Int(0), args.Error(1)
}

func TestSearchUseCase_EmptyQuery(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	_, err := uc.Execute(context.Background(), app.SearchInput{Query: ""})
	assert.ErrorIs(t, err, domain.ErrQueryRequired)

	_, err = uc.Execute(context.Background(), app.SearchInput{Query: "   "})
	assert.ErrorIs(t, err, domain.ErrQueryRequired)
}

func TestSearchUseCase_StealthAddress(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	tests := []struct {
		name  string
		query string
	}{
		{"stealth qs:", "qs:abc123def456"},
		{"stealth qstest:", "qstest:abc123def456"},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			_, err := uc.Execute(context.Background(), app.SearchInput{Query: tt.query})
			assert.ErrorIs(t, err, domain.ErrStealthAddress)
		})
	}
}

func TestSearchUseCase_InvalidQueryFormat(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	tests := []struct {
		name  string
		query string
	}{
		{"random text", "hello world"},
		{"short hex", "abc123"},
		{"invalid address prefix", "btc:qzzzzz"},
		{"too long hex", "abcd1234567890abcd1234567890abcd1234567890abcd1234567890abcd12345678"},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			_, err := uc.Execute(context.Background(), app.SearchInput{Query: tt.query})
			assert.ErrorIs(t, err, domain.ErrInvalidQueryFormat)
		})
	}
}

func TestSearchUseCase_FindBlock(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	hash := "abcd1234567890abcd1234567890abcd1234567890abcd1234567890abcd1234"
	expectedBlock := struct{ Hash string }{Hash: hash}

	blocks.On("ExistsByHash", mock.Anything, hash).Return(true, nil)
	blocks.On("GetByHash", mock.Anything, hash).Return(expectedBlock, nil)

	result, err := uc.Execute(context.Background(), app.SearchInput{Query: hash})

	require.NoError(t, err)
	assert.Equal(t, domain.SearchResultBlock, result.Type)
	assert.Equal(t, expectedBlock, result.Block)
	blocks.AssertExpectations(t)
}

func TestSearchUseCase_FindBlockUpperCase(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	hashUpper := "ABCD1234567890ABCD1234567890ABCD1234567890ABCD1234567890ABCD1234"
	hashLower := "abcd1234567890abcd1234567890abcd1234567890abcd1234567890abcd1234"
	expectedBlock := struct{ Hash string }{Hash: hashLower}

	blocks.On("ExistsByHash", mock.Anything, hashLower).Return(true, nil)
	blocks.On("GetByHash", mock.Anything, hashLower).Return(expectedBlock, nil)

	result, err := uc.Execute(context.Background(), app.SearchInput{Query: hashUpper})

	require.NoError(t, err)
	assert.Equal(t, domain.SearchResultBlock, result.Type)
	blocks.AssertExpectations(t)
}

func TestSearchUseCase_FindTransaction(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	txID := "1234567890abcdef1234567890abcdef1234567890abcdef1234567890abcdef"
	expectedTx := struct{ ID string }{ID: txID}

	// Block not found
	blocks.On("ExistsByHash", mock.Anything, txID).Return(false, nil)
	// Transaction found
	txs.On("ExistsByID", mock.Anything, txID).Return(true, nil)
	txs.On("GetByID", mock.Anything, txID).Return(expectedTx, nil)

	result, err := uc.Execute(context.Background(), app.SearchInput{Query: txID})

	require.NoError(t, err)
	assert.Equal(t, domain.SearchResultTransaction, result.Type)
	assert.Equal(t, expectedTx, result.Transaction)
	blocks.AssertExpectations(t)
	txs.AssertExpectations(t)
}

func TestSearchUseCase_HashNotFound(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	hash := "0000000000000000000000000000000000000000000000000000000000000000"

	blocks.On("ExistsByHash", mock.Anything, hash).Return(false, nil)
	txs.On("ExistsByID", mock.Anything, hash).Return(false, nil)

	_, err := uc.Execute(context.Background(), app.SearchInput{Query: hash})

	assert.ErrorIs(t, err, domain.ErrNotFound)
}

func TestSearchUseCase_FindAddressKaspa(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	// Valid Kaspa address: kaspa:q + 62 chars (61-63 after q)
	address := "kaspa:qz0000000000000000000000000000000000000000000000000000000000000"

	addrs.On("HasActivity", mock.Anything, address).Return(true, nil)
	addrs.On("GetBalance", mock.Anything, address).Return(uint64(123456789), nil)
	addrs.On("GetTransactionCount", mock.Anything, address).Return(42, nil)

	result, err := uc.Execute(context.Background(), app.SearchInput{Query: address})

	require.NoError(t, err)
	assert.Equal(t, domain.SearchResultAddress, result.Type)
	assert.Equal(t, address, result.Address.Address)
	assert.Equal(t, uint64(123456789), result.Address.Balance)
	assert.Equal(t, 42, result.Address.TransactionCount)
	addrs.AssertExpectations(t)
}

func TestSearchUseCase_FindAddressQaspa_NormalizesToKaspa(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	// Valid addresses with 62 chars after q
	qaspaAddress := "qaspa:qz0000000000000000000000000000000000000000000000000000000000000"
	kaspaAddress := "kaspa:qz0000000000000000000000000000000000000000000000000000000000000"

	addrs.On("HasActivity", mock.Anything, kaspaAddress).Return(true, nil)
	addrs.On("GetBalance", mock.Anything, kaspaAddress).Return(uint64(100000000), nil)
	addrs.On("GetTransactionCount", mock.Anything, kaspaAddress).Return(10, nil)

	result, err := uc.Execute(context.Background(), app.SearchInput{Query: qaspaAddress})

	require.NoError(t, err)
	assert.Equal(t, domain.SearchResultAddress, result.Type)
	assert.Equal(t, kaspaAddress, result.Address.Address)
	addrs.AssertExpectations(t)
}

func TestSearchUseCase_FindAddressQaspatest_NormalizesToKaspatest(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	// Valid testnet addresses with 62 chars after q
	qaspaAddress := "qaspatest:qz0000000000000000000000000000000000000000000000000000000000000"
	kaspaAddress := "kaspatest:qz0000000000000000000000000000000000000000000000000000000000000"

	addrs.On("HasActivity", mock.Anything, kaspaAddress).Return(true, nil)
	addrs.On("GetBalance", mock.Anything, kaspaAddress).Return(uint64(50000000), nil)
	addrs.On("GetTransactionCount", mock.Anything, kaspaAddress).Return(5, nil)

	result, err := uc.Execute(context.Background(), app.SearchInput{Query: qaspaAddress})

	require.NoError(t, err)
	assert.Equal(t, domain.SearchResultAddress, result.Type)
	assert.Equal(t, kaspaAddress, result.Address.Address)
	addrs.AssertExpectations(t)
}

func TestSearchUseCase_FindAddressUpperCase(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	// Uppercase address should be normalized to lowercase
	addressUpper := "KASPA:QZ0000000000000000000000000000000000000000000000000000000000000"
	addressLower := "kaspa:qz0000000000000000000000000000000000000000000000000000000000000"

	addrs.On("HasActivity", mock.Anything, addressLower).Return(true, nil)
	addrs.On("GetBalance", mock.Anything, addressLower).Return(uint64(100000000), nil)
	addrs.On("GetTransactionCount", mock.Anything, addressLower).Return(10, nil)

	result, err := uc.Execute(context.Background(), app.SearchInput{Query: addressUpper})

	require.NoError(t, err)
	assert.Equal(t, domain.SearchResultAddress, result.Type)
	assert.Equal(t, addressLower, result.Address.Address)
	addrs.AssertExpectations(t)
}

func TestSearchUseCase_FindAddressMixedCase(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	// Mixed case address should be normalized to lowercase
	addressMixed := "Kaspa:Qz0000000000000000000000000000000000000000000000000000000000000"
	addressLower := "kaspa:qz0000000000000000000000000000000000000000000000000000000000000"

	addrs.On("HasActivity", mock.Anything, addressLower).Return(true, nil)
	addrs.On("GetBalance", mock.Anything, addressLower).Return(uint64(50000000), nil)
	addrs.On("GetTransactionCount", mock.Anything, addressLower).Return(5, nil)

	result, err := uc.Execute(context.Background(), app.SearchInput{Query: addressMixed})

	require.NoError(t, err)
	assert.Equal(t, domain.SearchResultAddress, result.Type)
	assert.Equal(t, addressLower, result.Address.Address)
	addrs.AssertExpectations(t)
}

func TestSearchUseCase_AddressNoActivity(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	// Valid address with 62 chars after q
	address := "kaspa:qz0000000000000000000000000000000000000000000000000000000000000"

	addrs.On("HasActivity", mock.Anything, address).Return(false, nil)

	_, err := uc.Execute(context.Background(), app.SearchInput{Query: address})

	assert.ErrorIs(t, err, domain.ErrNotFound)
}

func TestSearchUseCase_BlockSearchError(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	hash := "abcd1234567890abcd1234567890abcd1234567890abcd1234567890abcd1234"
	dbError := errors.New("database connection failed")

	blocks.On("ExistsByHash", mock.Anything, hash).Return(false, dbError)

	_, err := uc.Execute(context.Background(), app.SearchInput{Query: hash})

	assert.Error(t, err)
	assert.Contains(t, err.Error(), "database connection failed")
}

func TestSearchUseCase_AddressGetBalanceError(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	// Valid address with 62 chars after q
	address := "kaspa:qz0000000000000000000000000000000000000000000000000000000000000"

	addrs.On("HasActivity", mock.Anything, address).Return(true, nil)
	addrs.On("GetBalance", mock.Anything, address).Return(uint64(0), errors.New("balance query failed"))

	_, err := uc.Execute(context.Background(), app.SearchInput{Query: address})

	assert.Error(t, err)
	assert.Contains(t, err.Error(), "balance query failed")
}

// TestSearchUseCase_AddressLengthValidation tests that addresses with correct lengths are accepted
// Regex requires 61-63 chars after 'q', so total address format: prefix:q + [61-63 chars]
func TestSearchUseCase_AddressLengthValidation(t *testing.T) {
	blocks := new(mockBlockSearcher)
	txs := new(mockTxSearcher)
	addrs := new(mockAddressSearcher)
	uc := app.NewSearchUseCase(blocks, txs, addrs, "")

	// Generate addresses with specific lengths after 'q'
	// kaspa:q + N chars
	makeAddr := func(n int) string {
		chars := make([]byte, n)
		for i := range chars {
			chars[i] = '0'
		}
		return "kaspa:q" + string(chars)
	}

	tests := []struct {
		name    string
		address string
		valid   bool
	}{
		// Valid lengths (61-63 chars after q)
		{"61 chars after q - valid (min)", makeAddr(61), true},
		{"62 chars after q - valid", makeAddr(62), true},
		{"63 chars after q - valid (max)", makeAddr(63), true},
		// Invalid lengths
		{"60 chars after q - too short", makeAddr(60), false},
		{"59 chars after q - too short", makeAddr(59), false},
		{"64 chars after q - too long", makeAddr(64), false},
		{"65 chars after q - too long", makeAddr(65), false},
	}

	for _, tt := range tests {
		t.Run(tt.name, func(t *testing.T) {
			if tt.valid {
				addrs.On("HasActivity", mock.Anything, tt.address).Return(false, nil).Once()
			}

			_, err := uc.Execute(context.Background(), app.SearchInput{Query: tt.address})

			if tt.valid {
				// Valid format should reach HasActivity check and return ErrNotFound
				assert.ErrorIs(t, err, domain.ErrNotFound)
			} else {
				// Invalid format should return ErrInvalidQueryFormat
				assert.ErrorIs(t, err, domain.ErrInvalidQueryFormat)
			}
		})
	}
}

// Both exact-profile acceptance and foreign-profile refusal are exercised at the
// use-case boundary. Unexpected repository calls fail the mock immediately.
func TestSearchUseCase_ConfiguredPQProfile(t *testing.T) {
	raw, err := os.ReadFile("../../../../../../testing/fixtures/pq_address_profiles_v1.json")
	require.NoError(t, err)
	var vectors struct {
		Profiles []struct {
			Name      string                     `json:"profile"`
			Addresses []struct{ Address string } `json:"addresses"`
		} `json:"profiles"`
	}
	require.NoError(t, json.Unmarshal(raw, &vectors))
	require.Len(t, vectors.Profiles, 2)
	for _, expected := range vectors.Profiles {
		for _, sample := range vectors.Profiles {
			require.Len(t, sample.Addresses, 3)
			for _, address := range sample.Addresses {
				blocks := new(mockBlockSearcher)
				txs := new(mockTxSearcher)
				addrs := new(mockAddressSearcher)
				uc := app.NewSearchUseCase(blocks, txs, addrs, expected.Name)
				if sample.Name == expected.Name {
					addrs.On("HasActivity", mock.Anything, address.Address).Return(false, nil).Once()
				}
				_, err := uc.Execute(context.Background(), app.SearchInput{Query: strings.ToUpper(address.Address)})
				if sample.Name == expected.Name {
					assert.ErrorIs(t, err, domain.ErrNotFound)
				} else {
					assert.ErrorIs(t, err, domain.ErrInvalidQueryFormat)
					addrs.AssertNotCalled(t, "HasActivity", mock.Anything, mock.Anything)
				}
				addrs.AssertExpectations(t)
			}
		}
		for _, query := range []string{"kaspa:q" + strings.Repeat("q", 62), "qaspa:q" + strings.Repeat("q", 62)} {
			uc := app.NewSearchUseCase(nil, nil, nil, expected.Name)
			_, err := uc.Execute(context.Background(), app.SearchInput{Query: query})
			assert.ErrorIs(t, err, domain.ErrInvalidQueryFormat)
		}
	}
	// A future public proposal cannot be enabled by passing an arbitrary name.
	uc := app.NewSearchUseCase(nil, nil, nil, "pq-testnet-3")
	_, err = uc.Execute(context.Background(), app.SearchInput{Query: vectors.Profiles[0].Addresses[0].Address})
	assert.ErrorIs(t, err, domain.ErrInvalidQueryFormat)
}
