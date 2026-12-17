package postgres_test

import (
	"context"
	"fmt"
	"testing"
	"time"

	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
	"go.uber.org/zap"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/features/transactions/adapters/postgres"
	"github.com/qaspa-org/qaspa/services/api/internal/testutil"
)

// ===========================================================================
// GetCounts Integration Tests
// ===========================================================================

func TestRepository_PayloadBytes_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping integration test in short mode")
	}
	db := testutil.NewTestDB(t)
	defer db.Close(t)
	ctx := context.Background()
	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())
	for _, tc := range []struct {
		id        string
		payload   []byte
		hex       string
		available bool
	}{
		{"payload_binary", []byte{0, 255, 128, 65}, "00ff8041", true},
		{"payload_empty", []byte{}, "", true},
		{"payload_missing", nil, "", false},
	} {
		db.InsertTransaction(t, tc.id, time.Now().UnixMilli(), true)
		_, err := db.Pool.Exec(ctx, "UPDATE transactions SET payload = $1 WHERE transaction_id = $2", tc.payload, tc.id)
		require.NoError(t, err)
		one, err := repo.GetByID(ctx, tc.id, false)
		require.NoError(t, err)
		require.NotNil(t, one)
		assert.Equal(t, tc.hex, one.Payload)
		assert.Equal(t, tc.available, one.PayloadAvailable)
		batch, err := repo.GetByIDs(ctx, []string{tc.id})
		require.NoError(t, err)
		require.Len(t, batch, 1)
		assert.Equal(t, tc.hex, batch[0].Payload)
		assert.Equal(t, tc.available, batch[0].PayloadAvailable)
	}
}

func TestRepository_GetCounts_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping integration test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())

	t.Run("empty database returns zeros", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		counts, err := repo.GetCounts(context.Background())
		require.NoError(t, err)
		assert.Equal(t, int64(0), counts.Regular)
		assert.Equal(t, int64(0), counts.Coinbase)
	})

	t.Run("counts only coinbase when no inputs exist", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now().UnixMilli()

		// Insert 3 coinbase transactions (no inputs)
		for i := 0; i < 3; i++ {
			db.InsertTransaction(t, fmt.Sprintf("coinbase_%d", i), now, true)
		}

		counts, err := repo.GetCounts(context.Background())
		require.NoError(t, err)
		assert.Equal(t, int64(0), counts.Regular)
		assert.Equal(t, int64(3), counts.Coinbase)
	})

	t.Run("counts regular vs coinbase correctly", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now().UnixMilli()

		// Insert 3 regular transactions (with inputs)
		for i := 0; i < 3; i++ {
			db.InsertTransactionWithInputs(t, fmt.Sprintf("regular_%d", i), now, true, 1)
		}

		// Insert 2 coinbase transactions (without inputs)
		for i := 0; i < 2; i++ {
			db.InsertTransaction(t, fmt.Sprintf("coinbase_%d", i), now, true)
		}

		counts, err := repo.GetCounts(context.Background())
		require.NoError(t, err)
		assert.Equal(t, int64(3), counts.Regular)
		assert.Equal(t, int64(2), counts.Coinbase)
	})

	t.Run("excludes unaccepted transactions", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now().UnixMilli()

		// Insert accepted transactions
		db.InsertTransaction(t, "accepted_coinbase", now, true)
		db.InsertTransactionWithInputs(t, "accepted_regular", now, true, 1)

		// Insert unaccepted transactions (should be ignored)
		db.InsertTransaction(t, "unaccepted_coinbase", now, false)
		db.InsertTransactionWithInputs(t, "unaccepted_regular", now, false, 1)

		counts, err := repo.GetCounts(context.Background())
		require.NoError(t, err)
		assert.Equal(t, int64(1), counts.Regular)
		assert.Equal(t, int64(1), counts.Coinbase)
	})

	t.Run("transaction with multiple inputs still counts as one", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now().UnixMilli()

		// Insert 1 transaction with 5 inputs
		db.InsertTransactionWithInputs(t, "multi_input_tx", now, true, 5)

		counts, err := repo.GetCounts(context.Background())
		require.NoError(t, err)
		assert.Equal(t, int64(1), counts.Regular)
		assert.Equal(t, int64(0), counts.Coinbase)
	})

	t.Run("handles large number of transactions", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now().UnixMilli()

		// Insert 100 regular + 50 coinbase
		for i := 0; i < 100; i++ {
			db.InsertTransactionWithInputs(t, fmt.Sprintf("regular_%d", i), now, true, 1)
		}
		for i := 0; i < 50; i++ {
			db.InsertTransaction(t, fmt.Sprintf("coinbase_%d", i), now, true)
		}

		counts, err := repo.GetCounts(context.Background())
		require.NoError(t, err)
		assert.Equal(t, int64(100), counts.Regular)
		assert.Equal(t, int64(50), counts.Coinbase)
	})
}

// ===========================================================================
// GetCountsByDays Integration Tests
// ===========================================================================

func TestRepository_GetCountsByDays_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping integration test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())

	t.Run("empty database returns empty slice", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		results, err := repo.GetCountsByDays(context.Background(), 7)
		require.NoError(t, err)
		assert.Empty(t, results)
	})

	t.Run("returns correct date grouping", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now()
		yesterday := now.AddDate(0, 0, -1)
		twoDaysAgo := now.AddDate(0, 0, -2)

		// 5 txs today
		for i := 0; i < 5; i++ {
			db.InsertTransaction(t, fmt.Sprintf("today_%d", i), now.UnixMilli(), true)
		}

		// 3 txs yesterday
		for i := 0; i < 3; i++ {
			db.InsertTransaction(t, fmt.Sprintf("yesterday_%d", i), yesterday.UnixMilli(), true)
		}

		// 2 txs 2 days ago
		for i := 0; i < 2; i++ {
			db.InsertTransaction(t, fmt.Sprintf("2days_%d", i), twoDaysAgo.UnixMilli(), true)
		}

		results, err := repo.GetCountsByDays(context.Background(), 7)
		require.NoError(t, err)
		require.Len(t, results, 3)

		// Verify order is ASC by date
		assert.LessOrEqual(t, results[0].Date, results[1].Date)
		assert.LessOrEqual(t, results[1].Date, results[2].Date)

		// Sum up all transactions
		total := int64(0)
		for _, r := range results {
			total += r.Regular + r.Coinbase
		}
		assert.Equal(t, int64(10), total)
	})

	t.Run("separates regular and coinbase correctly", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now().UnixMilli()

		// 3 regular + 2 coinbase today
		for i := 0; i < 3; i++ {
			db.InsertTransactionWithInputs(t, fmt.Sprintf("regular_%d", i), now, true, 1)
		}
		for i := 0; i < 2; i++ {
			db.InsertTransaction(t, fmt.Sprintf("coinbase_%d", i), now, true)
		}

		results, err := repo.GetCountsByDays(context.Background(), 7)
		require.NoError(t, err)
		require.Len(t, results, 1)

		assert.Equal(t, int64(3), results[0].Regular)
		assert.Equal(t, int64(2), results[0].Coinbase)
	})

	t.Run("excludes old data outside range", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		// Insert transaction 10 days ago
		oldTime := time.Now().AddDate(0, 0, -10)
		db.InsertTransaction(t, "old_tx", oldTime.UnixMilli(), true)

		// Insert transaction today
		db.InsertTransaction(t, "new_tx", time.Now().UnixMilli(), true)

		results, err := repo.GetCountsByDays(context.Background(), 7)
		require.NoError(t, err)
		require.Len(t, results, 1) // Only today's tx

		// Total should be 1, not 2
		assert.Equal(t, int64(1), results[0].Coinbase)
	})

	t.Run("excludes unaccepted transactions", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now().UnixMilli()

		db.InsertTransaction(t, "accepted", now, true)
		db.InsertTransaction(t, "unaccepted", now, false)

		results, err := repo.GetCountsByDays(context.Background(), 7)
		require.NoError(t, err)
		require.Len(t, results, 1)
		assert.Equal(t, int64(1), results[0].Coinbase)
	})

	t.Run("date format is correct YYYY-MM-DD", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now()
		db.InsertTransaction(t, "tx", now.UnixMilli(), true)

		results, err := repo.GetCountsByDays(context.Background(), 7)
		require.NoError(t, err)
		require.Len(t, results, 1)

		// Check date format matches YYYY-MM-DD
		expectedDate := now.Format("2006-01-02")
		assert.Equal(t, expectedDate, results[0].Date)
	})

	t.Run("timestamp is set correctly", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now()
		db.InsertTransaction(t, "tx", now.UnixMilli(), true)

		results, err := repo.GetCountsByDays(context.Background(), 7)
		require.NoError(t, err)
		require.Len(t, results, 1)

		// Timestamp should be start of the day
		assert.Greater(t, results[0].Timestamp, int64(0))
	})

	t.Run("respects days parameter", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now()

		// Insert transactions for the last 10 days
		for i := 0; i < 10; i++ {
			date := now.AddDate(0, 0, -i)
			db.InsertTransaction(t, fmt.Sprintf("tx_%d", i), date.UnixMilli(), true)
		}

		// Request only last 3 days
		results, err := repo.GetCountsByDays(context.Background(), 3)
		require.NoError(t, err)
		assert.LessOrEqual(t, len(results), 3)

		// Request last 30 days (should include all 10)
		results, err = repo.GetCountsByDays(context.Background(), 30)
		require.NoError(t, err)
		assert.Equal(t, 10, len(results))
	})

	t.Run("handles edge case of days=0", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now().UnixMilli()
		db.InsertTransaction(t, "tx", now, true)

		results, err := repo.GetCountsByDays(context.Background(), 0)
		require.NoError(t, err)
		assert.Empty(t, results)
	})

	t.Run("handles edge case of days=1", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now()
		db.InsertTransaction(t, "today_tx", now.UnixMilli(), true)
		db.InsertTransaction(t, "yesterday_tx", now.AddDate(0, 0, -1).UnixMilli(), true)

		results, err := repo.GetCountsByDays(context.Background(), 1)
		require.NoError(t, err)
		// Should include only today
		assert.LessOrEqual(t, len(results), 1)
	})
}

// ===========================================================================
// GetCountsByDate Integration Tests
// ===========================================================================

func TestRepository_GetCountsByDate_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping integration test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())

	t.Run("returns counts for specific date", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		targetDate := time.Date(2025, 6, 15, 12, 0, 0, 0, time.UTC)

		// Insert 2 regular + 3 coinbase for target date
		for i := 0; i < 2; i++ {
			db.InsertTransactionWithInputs(t, fmt.Sprintf("regular_%d", i), targetDate.UnixMilli(), true, 1)
		}
		for i := 0; i < 3; i++ {
			db.InsertTransaction(t, fmt.Sprintf("coinbase_%d", i), targetDate.UnixMilli(), true)
		}

		counts, err := repo.GetCountsByDate(context.Background(), "2025-06-15")
		require.NoError(t, err)
		assert.Equal(t, int64(2), counts.Regular)
		assert.Equal(t, int64(3), counts.Coinbase)
	})

	t.Run("returns zeros for date with no transactions", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		// Insert transaction for different date
		targetDate := time.Date(2025, 6, 15, 12, 0, 0, 0, time.UTC)
		db.InsertTransaction(t, "tx", targetDate.UnixMilli(), true)

		// Query for a different date
		counts, err := repo.GetCountsByDate(context.Background(), "2025-06-16")
		require.NoError(t, err)
		assert.Equal(t, int64(0), counts.Regular)
		assert.Equal(t, int64(0), counts.Coinbase)
	})

	t.Run("excludes unaccepted transactions", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		targetDate := time.Date(2025, 6, 15, 12, 0, 0, 0, time.UTC)

		db.InsertTransaction(t, "accepted", targetDate.UnixMilli(), true)
		db.InsertTransaction(t, "unaccepted", targetDate.UnixMilli(), false)

		counts, err := repo.GetCountsByDate(context.Background(), "2025-06-15")
		require.NoError(t, err)
		assert.Equal(t, int64(0), counts.Regular)
		assert.Equal(t, int64(1), counts.Coinbase)
	})

	t.Run("handles leap year date", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		leapDate := time.Date(2024, 2, 29, 12, 0, 0, 0, time.UTC)
		db.InsertTransaction(t, "leap_tx", leapDate.UnixMilli(), true)

		counts, err := repo.GetCountsByDate(context.Background(), "2024-02-29")
		require.NoError(t, err)
		assert.Equal(t, int64(1), counts.Coinbase)
	})

	t.Run("handles end of month", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		endOfMonth := time.Date(2025, 1, 31, 23, 59, 59, 0, time.UTC)
		db.InsertTransaction(t, "end_of_month_tx", endOfMonth.UnixMilli(), true)

		counts, err := repo.GetCountsByDate(context.Background(), "2025-01-31")
		require.NoError(t, err)
		assert.Equal(t, int64(1), counts.Coinbase)
	})

	t.Run("handles transactions at midnight boundary", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		// Transaction at 23:59:59 on Jan 15
		lateNight := time.Date(2025, 1, 15, 23, 59, 59, 0, time.UTC)
		db.InsertTransaction(t, "late_tx", lateNight.UnixMilli(), true)

		// Transaction at 00:00:01 on Jan 16
		earlyMorning := time.Date(2025, 1, 16, 0, 0, 1, 0, time.UTC)
		db.InsertTransaction(t, "early_tx", earlyMorning.UnixMilli(), true)

		// Query for Jan 15 should return only the late night tx
		counts15, err := repo.GetCountsByDate(context.Background(), "2025-01-15")
		require.NoError(t, err)
		assert.Equal(t, int64(1), counts15.Coinbase)

		// Query for Jan 16 should return only the early morning tx
		counts16, err := repo.GetCountsByDate(context.Background(), "2025-01-16")
		require.NoError(t, err)
		assert.Equal(t, int64(1), counts16.Coinbase)
	})
}

// ===========================================================================
// Context Cancellation Tests
// ===========================================================================

func TestRepository_ContextCancellation_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping integration test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())

	t.Run("GetCounts respects context cancellation", func(t *testing.T) {
		ctx, cancel := context.WithCancel(context.Background())
		cancel() // Cancel immediately

		_, err := repo.GetCounts(ctx)
		assert.Error(t, err)
	})

	t.Run("GetCountsByDays respects context cancellation", func(t *testing.T) {
		ctx, cancel := context.WithCancel(context.Background())
		cancel()

		_, err := repo.GetCountsByDays(ctx, 7)
		assert.Error(t, err)
	})

	t.Run("GetCountsByDate respects context cancellation", func(t *testing.T) {
		ctx, cancel := context.WithCancel(context.Background())
		cancel()

		_, err := repo.GetCountsByDate(ctx, "2025-01-15")
		assert.Error(t, err)
	})
}

// ===========================================================================
// Concurrent Access Tests
// ===========================================================================

func TestRepository_ConcurrentAccess_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping integration test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())

	t.Run("handles concurrent reads", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now().UnixMilli()
		for i := 0; i < 10; i++ {
			db.InsertTransaction(t, fmt.Sprintf("tx_%d", i), now, true)
		}

		// Run 10 concurrent reads
		done := make(chan bool, 10)
		for i := 0; i < 10; i++ {
			go func() {
				_, err := repo.GetCounts(context.Background())
				assert.NoError(t, err)
				done <- true
			}()
		}

		// Wait for all goroutines
		for i := 0; i < 10; i++ {
			<-done
		}
	})
}

// ===========================================================================
// Benchmark Tests
// ===========================================================================

func BenchmarkRepository_GetCounts_Integration(b *testing.B) {
	if testing.Short() {
		b.Skip("Skipping integration benchmark in short mode")
	}

	t := &testing.T{}
	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())

	// Insert test data
	now := time.Now().UnixMilli()
	for i := 0; i < 1000; i++ {
		db.InsertTransaction(t, fmt.Sprintf("tx_%d", i), now, true)
	}

	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		_, _ = repo.GetCounts(context.Background())
	}
}

func BenchmarkRepository_GetCountsByDays_Integration(b *testing.B) {
	if testing.Short() {
		b.Skip("Skipping integration benchmark in short mode")
	}

	t := &testing.T{}
	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())

	// Insert test data spread over 30 days
	now := time.Now()
	for i := 0; i < 30; i++ {
		date := now.AddDate(0, 0, -i)
		for j := 0; j < 100; j++ {
			db.InsertTransaction(t, fmt.Sprintf("tx_%d_%d", i, j), date.UnixMilli(), true)
		}
	}

	b.ResetTimer()
	for i := 0; i < b.N; i++ {
		_, _ = repo.GetCountsByDays(context.Background(), 30)
	}
}

// A transaction included in several blocks lists its block hashes in hash order, for single and batched lookups,
// regardless of the order the links were written in.
func TestRepository_BlockHashesOrder_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping integration test in short mode")
	}
	db := testutil.NewTestDB(t)
	defer db.Close(t)
	ctx := context.Background()
	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())

	hashA := "a000000000000000000000000000000000000000000000000000000000000000"
	hashB := "b000000000000000000000000000000000000000000000000000000000000000"
	hashC := "c000000000000000000000000000000000000000000000000000000000000000"
	for _, h := range []string{hashC, hashA, hashB} {
		db.InsertBlock(t, h, 100, 100)
	}
	txMulti := "1100000000000000000000000000000000000000000000000000000000000000"
	txSingle := "2200000000000000000000000000000000000000000000000000000000000000"
	db.InsertTransaction(t, txMulti, time.Now().UnixMilli(), true)
	db.InsertTransaction(t, txSingle, time.Now().UnixMilli(), true)
	db.InsertBlockTransaction(t, hashC, txMulti)
	db.InsertBlockTransaction(t, hashB, txSingle)
	db.InsertBlockTransaction(t, hashA, txMulti)
	db.InsertBlockTransaction(t, hashB, txMulti)

	one, err := repo.GetByID(ctx, txMulti, false)
	require.NoError(t, err)
	require.NotNil(t, one)
	assert.Equal(t, []string{hashA, hashB, hashC}, one.BlockHashes)

	batch, err := repo.GetByIDs(ctx, []string{txSingle, txMulti})
	require.NoError(t, err)
	require.Len(t, batch, 2)
	assert.Equal(t, txSingle, batch[0].TransactionID)
	assert.Equal(t, []string{hashB}, batch[0].BlockHashes)
	assert.Equal(t, txMulti, batch[1].TransactionID)
	assert.Equal(t, []string{hashA, hashB, hashC}, batch[1].BlockHashes)
}
