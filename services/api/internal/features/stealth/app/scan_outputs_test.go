package app_test

import (
	"context"
	"errors"
	"testing"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/mock"
	"github.com/stretchr/testify/require"

	"github.com/qaspa-org/qaspa/services/api/internal/features/stealth/app"
	"github.com/qaspa-org/qaspa/services/api/internal/features/stealth/domain"
)

// mockStealthRepo is a mock implementation of StealthRepository
type mockStealthRepo struct {
	mock.Mock
}

func (m *mockStealthRepo) GetBlockViewTags(ctx context.Context, blockHash string) (*domain.ViewTagsResult, error) {
	args := m.Called(ctx, blockHash)
	if args.Get(0) == nil {
		return nil, args.Error(1)
	}
	return args.Get(0).(*domain.ViewTagsResult), args.Error(1)
}

func (m *mockStealthRepo) ScanByViewTag(ctx context.Context, viewTag uint8, fromDAAScore uint64, cursor string, limit int) (*app.ScanResult, error) {
	args := m.Called(ctx, viewTag, fromDAAScore, cursor, limit)
	if args.Get(0) == nil {
		return nil, args.Error(1)
	}
	return args.Get(0).(*app.ScanResult), args.Error(1)
}

func (m *mockStealthRepo) ListOutputs(ctx context.Context, limit int, cursor string, unspentOnly bool, anchorHint string) (*app.ListResult, error) {
	args := m.Called(ctx, limit, cursor, unspentOnly, anchorHint)
	if args.Get(0) == nil {
		return nil, args.Error(1)
	}
	return args.Get(0).(*app.ListResult), args.Error(1)
}

func (m *mockStealthRepo) GetStats(ctx context.Context) (*app.StatsResult, error) {
	args := m.Called(ctx)
	if args.Get(0) == nil {
		return nil, args.Error(1)
	}
	return args.Get(0).(*app.StatsResult), args.Error(1)
}

func TestScanOutputsUseCase_Success(t *testing.T) {
	// Arrange
	repo := new(mockStealthRepo)
	uc := app.NewScanOutputsUseCase(repo)

	expectedResult := &app.ScanResult{
		Outputs: []domain.StealthOutput{
			{
				TransactionID:     "tx1",
				OutputIndex:       0,
				ViewTag:           42,
				EphemeralPubkey:   "02aaa...",
				DestinationPubkey: "03bbb...",
				Amount:            100000000,
				BlockDAAScore:     1000,
			},
			{
				TransactionID:     "tx2",
				OutputIndex:       1,
				ViewTag:           42,
				EphemeralPubkey:   "02ccc...",
				DestinationPubkey: "03ddd...",
				Amount:            200000000,
				BlockDAAScore:     1001,
			},
		},
		LastDAAScore: 1001,
		HasMore:      false,
	}

	repo.On("ScanByViewTag", mock.Anything, uint8(42), uint64(0), "", 1000).Return(expectedResult, nil)

	// Act
	result, err := uc.Execute(context.Background(), app.ScanOutputsInput{
		ViewTag:      42,
		FromDAAScore: 0,
		Limit:        0, // Should default to 1000
	})

	// Assert
	require.NoError(t, err)
	assert.Len(t, result.Outputs, 2)
	assert.Equal(t, uint8(42), result.Outputs[0].ViewTag)
	assert.Equal(t, uint64(1001), result.LastDAAScore)
	repo.AssertExpectations(t)
}

func TestScanOutputsUseCase_WithFromDAAScore(t *testing.T) {
	// Arrange
	repo := new(mockStealthRepo)
	uc := app.NewScanOutputsUseCase(repo)

	expectedResult := &app.ScanResult{
		Outputs: []domain.StealthOutput{
			{
				TransactionID: "tx3",
				OutputIndex:   0,
				ViewTag:       42,
				BlockDAAScore: 1500,
			},
		},
		LastDAAScore: 1500,
		HasMore:      true,
	}

	repo.On("ScanByViewTag", mock.Anything, uint8(42), uint64(1000), "", 100).Return(expectedResult, nil)

	// Act
	result, err := uc.Execute(context.Background(), app.ScanOutputsInput{
		ViewTag:      42,
		FromDAAScore: 1000,
		Limit:        100,
	})

	// Assert
	require.NoError(t, err)
	assert.Len(t, result.Outputs, 1)
	assert.True(t, result.HasMore)
	repo.AssertExpectations(t)
}

func TestScanOutputsUseCase_LimitCapped(t *testing.T) {
	// Arrange
	repo := new(mockStealthRepo)
	uc := app.NewScanOutputsUseCase(repo)

	expectedResult := &app.ScanResult{
		Outputs: []domain.StealthOutput{},
		HasMore: false,
	}

	// Limit should be capped at 10000
	repo.On("ScanByViewTag", mock.Anything, uint8(1), uint64(0), "", 10000).Return(expectedResult, nil)

	// Act
	result, err := uc.Execute(context.Background(), app.ScanOutputsInput{
		ViewTag:      1,
		FromDAAScore: 0,
		Limit:        50000, // Should be capped to 10000
	})

	// Assert
	require.NoError(t, err)
	assert.Empty(t, result.Outputs)
	repo.AssertExpectations(t)
}

func TestScanOutputsUseCase_RepositoryError(t *testing.T) {
	// Arrange
	repo := new(mockStealthRepo)
	uc := app.NewScanOutputsUseCase(repo)

	repo.On("ScanByViewTag", mock.Anything, uint8(42), uint64(0), "", 1000).Return(nil, errors.New("database error"))

	// Act
	_, err := uc.Execute(context.Background(), app.ScanOutputsInput{
		ViewTag: 42,
	})

	// Assert
	assert.Error(t, err)
	assert.Contains(t, err.Error(), "database error")
}

func TestScanOutputsUseCase_EmptyResult(t *testing.T) {
	// Arrange
	repo := new(mockStealthRepo)
	uc := app.NewScanOutputsUseCase(repo)

	expectedResult := &app.ScanResult{
		Outputs: []domain.StealthOutput{},
		HasMore: false,
	}

	repo.On("ScanByViewTag", mock.Anything, uint8(255), uint64(0), "", 1000).Return(expectedResult, nil)

	// Act
	result, err := uc.Execute(context.Background(), app.ScanOutputsInput{
		ViewTag: 255,
	})

	// Assert
	require.NoError(t, err)
	assert.Empty(t, result.Outputs)
	assert.False(t, result.HasMore)
}

func TestScanOutputsUseCase_ForwardsContinuationCursor(t *testing.T) {
	repo := new(mockStealthRepo)
	uc := app.NewScanOutputsUseCase(repo)
	want := &app.ScanResult{Outputs: []domain.StealthOutput{}, NextCursor: "next", HasMore: true}
	repo.On("ScanByViewTag", mock.Anything, uint8(42), uint64(1000), "cursor-1", 100).Return(want, nil)

	result, err := uc.Execute(context.Background(), app.ScanOutputsInput{
		ViewTag: 42, FromDAAScore: 1000, Cursor: "cursor-1", Limit: 100,
	})
	require.NoError(t, err)
	assert.Equal(t, "next", result.NextCursor)
	repo.AssertExpectations(t)
}
