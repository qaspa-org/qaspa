package http_test

import (
	"context"
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"

	"github.com/go-chi/chi/v5"
	"github.com/jackc/pgx/v5/pgxpool"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
	"go.uber.org/zap"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/features/transactions/adapters/postgres"
	"github.com/qaspa-org/qaspa/services/api/internal/features/transactions/app"
	txHttp "github.com/qaspa-org/qaspa/services/api/internal/features/transactions/transport/http"
	"github.com/qaspa-org/qaspa/services/api/internal/testutil"
)

// ===========================================================================
// E2E Tests: Full Stack HTTP → UseCase → Repository → PostgreSQL
// ===========================================================================

func TestHandler_GetCount_E2E(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping E2E test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())
	getCountUC := app.NewGetTransactionCountUseCase(repo)
	handler := txHttp.NewHandler(nil, nil, getCountUC)

	router := chi.NewRouter()
	handler.RegisterRoutes(router)

	t.Run("full stack returns correct totals", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now().UnixMilli()

		// Insert 3 regular + 2 coinbase
		for i := 0; i < 3; i++ {
			db.InsertTransactionWithInputs(t, fmt.Sprintf("regular_%d", i), now, true, 1)
		}
		for i := 0; i < 2; i++ {
			db.InsertTransaction(t, fmt.Sprintf("coinbase_%d", i), now, true)
		}

		req := httptest.NewRequest(http.MethodGet, "/transactions/count", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response txHttp.TransactionCountDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		assert.Equal(t, int64(3), response.Regular)
		assert.Equal(t, int64(2), response.Coinbase)
		assert.Equal(t, int64(5), response.Total)
	})

	t.Run("empty database returns zeros", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		req := httptest.NewRequest(http.MethodGet, "/transactions/count", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response txHttp.TransactionCountDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		assert.Equal(t, int64(0), response.Regular)
		assert.Equal(t, int64(0), response.Coinbase)
		assert.Equal(t, int64(0), response.Total)
	})

	t.Run("unaccepted transactions are not counted", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now().UnixMilli()

		// Insert 2 accepted + 3 unaccepted
		db.InsertTransaction(t, "accepted_1", now, true)
		db.InsertTransaction(t, "accepted_2", now, true)
		db.InsertTransaction(t, "unaccepted_1", now, false)
		db.InsertTransaction(t, "unaccepted_2", now, false)
		db.InsertTransaction(t, "unaccepted_3", now, false)

		req := httptest.NewRequest(http.MethodGet, "/transactions/count", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response txHttp.TransactionCountDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		assert.Equal(t, int64(2), response.Total) // Only accepted
	})
}

func TestHandler_GetCountWithDays_E2E(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping E2E test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())
	getCountUC := app.NewGetTransactionCountUseCase(repo)
	handler := txHttp.NewHandler(nil, nil, getCountUC)

	router := chi.NewRouter()
	handler.RegisterRoutes(router)

	t.Run("returns daily counts for last 7 days", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now()

		// Insert transactions spread over last 5 days
		for i := 0; i < 5; i++ {
			date := now.AddDate(0, 0, -i)
			for j := 0; j < 3; j++ {
				db.InsertTransaction(t, fmt.Sprintf("tx_%d_%d", i, j), date.UnixMilli(), true)
			}
		}

		req := httptest.NewRequest(http.MethodGet, "/transactions/count?days=7", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response txHttp.TransactionCountHistoryDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		assert.Equal(t, 7, response.Days)
		assert.Len(t, response.Counts, 5) // Only 5 days have data

		// Verify each day has correct structure
		for _, day := range response.Counts {
			assert.NotEmpty(t, day.Date)
			assert.Greater(t, day.Timestamp, int64(0))
			assert.Equal(t, int64(3), day.Total)
		}
	})

	t.Run("returns empty counts for future range", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		// Insert only old transactions (30 days ago)
		oldDate := time.Now().AddDate(0, 0, -30)
		db.InsertTransaction(t, "old_tx", oldDate.UnixMilli(), true)

		req := httptest.NewRequest(http.MethodGet, "/transactions/count?days=7", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response txHttp.TransactionCountHistoryDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		assert.Equal(t, 7, response.Days)
		assert.Empty(t, response.Counts)
	})

	t.Run("separates regular and coinbase in daily counts", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now().UnixMilli()

		// Insert 4 regular + 2 coinbase for today
		for i := 0; i < 4; i++ {
			db.InsertTransactionWithInputs(t, fmt.Sprintf("regular_%d", i), now, true, 1)
		}
		for i := 0; i < 2; i++ {
			db.InsertTransaction(t, fmt.Sprintf("coinbase_%d", i), now, true)
		}

		req := httptest.NewRequest(http.MethodGet, "/transactions/count?days=1", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response txHttp.TransactionCountHistoryDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		require.Len(t, response.Counts, 1)
		assert.Equal(t, int64(4), response.Counts[0].Regular)
		assert.Equal(t, int64(2), response.Counts[0].Coinbase)
		assert.Equal(t, int64(6), response.Counts[0].Total)
	})

	t.Run("invalid days parameter returns 400", func(t *testing.T) {
		req := httptest.NewRequest(http.MethodGet, "/transactions/count?days=abc", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		assert.Equal(t, http.StatusBadRequest, rec.Code)
	})

	t.Run("negative days returns 400", func(t *testing.T) {
		req := httptest.NewRequest(http.MethodGet, "/transactions/count?days=-5", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		assert.Equal(t, http.StatusBadRequest, rec.Code)
	})

	t.Run("days exceeding max returns 400", func(t *testing.T) {
		req := httptest.NewRequest(http.MethodGet, "/transactions/count?days=400", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		assert.Equal(t, http.StatusBadRequest, rec.Code)
	})
}

func TestHandler_GetCountByDate_E2E(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping E2E test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())
	getCountUC := app.NewGetTransactionCountUseCase(repo)
	handler := txHttp.NewHandler(nil, nil, getCountUC)

	router := chi.NewRouter()
	handler.RegisterRoutes(router)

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

		req := httptest.NewRequest(http.MethodGet, "/transactions/count/2025-06-15", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response txHttp.TransactionCountDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		assert.Equal(t, int64(2), response.Regular)
		assert.Equal(t, int64(3), response.Coinbase)
		assert.Equal(t, int64(5), response.Total)
	})

	t.Run("counts the UTC day whatever the session time zone", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		config, err := pgxpool.ParseConfig(db.DSN)
		require.NoError(t, err)
		config.ConnConfig.RuntimeParams["timezone"] = "Pacific/Auckland" // 12 hours ahead of UTC in June
		pool, err := pgxpool.NewWithConfig(context.Background(), config)
		require.NoError(t, err)
		defer pool.Close()

		midnight := time.Date(2025, 6, 15, 0, 0, 0, 0, time.UTC).UnixMilli()
		const day = 24 * 60 * 60 * 1000
		for id, at := range map[string]int64{
			"before": midnight - 1, "first": midnight, "last": midnight + day - 1, "after": midnight + day,
		} {
			db.InsertTransaction(t, id, at, true)
		}

		repo := postgres.NewRepository(sqlcdb.New(pool), zap.NewNop())
		for date, want := range map[string]int64{"2025-06-14": 1, "2025-06-15": 2, "2025-06-16": 1} {
			counts, err := repo.GetCountsByDate(context.Background(), date)
			require.NoError(t, err)
			assert.Equal(t, want, counts.Regular+counts.Coinbase, date)
		}
	})

	t.Run("returns zeros for date with no transactions", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		req := httptest.NewRequest(http.MethodGet, "/transactions/count/2025-06-15", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response txHttp.TransactionCountDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		assert.Equal(t, int64(0), response.Regular)
		assert.Equal(t, int64(0), response.Coinbase)
		assert.Equal(t, int64(0), response.Total)
	})

	t.Run("invalid date format returns 400", func(t *testing.T) {
		req := httptest.NewRequest(http.MethodGet, "/transactions/count/15-06-2025", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		assert.Equal(t, http.StatusBadRequest, rec.Code)
	})

	t.Run("future date returns zeros", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		futureDate := time.Now().AddDate(1, 0, 0).Format("2006-01-02")

		req := httptest.NewRequest(http.MethodGet, "/transactions/count/"+futureDate, nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response txHttp.TransactionCountDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		assert.Equal(t, int64(0), response.Total)
	})
}

// ===========================================================================
// Response Format Tests
// ===========================================================================

func TestHandler_ResponseFormat_E2E(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping E2E test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())
	getCountUC := app.NewGetTransactionCountUseCase(repo)
	handler := txHttp.NewHandler(nil, nil, getCountUC)

	router := chi.NewRouter()
	handler.RegisterRoutes(router)

	t.Run("response has correct Content-Type header", func(t *testing.T) {
		req := httptest.NewRequest(http.MethodGet, "/transactions/count", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		assert.Contains(t, rec.Header().Get("Content-Type"), "application/json")
	})

	t.Run("total response contains all required fields", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		req := httptest.NewRequest(http.MethodGet, "/transactions/count", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		var raw map[string]interface{}
		err := json.NewDecoder(rec.Body).Decode(&raw)
		require.NoError(t, err)

		assert.Contains(t, raw, "total")
		assert.Contains(t, raw, "regular")
		assert.Contains(t, raw, "coinbase")
	})

	t.Run("history response contains all required fields", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now().UnixMilli()
		db.InsertTransaction(t, "tx", now, true)

		req := httptest.NewRequest(http.MethodGet, "/transactions/count?days=7", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		var raw map[string]interface{}
		err := json.NewDecoder(rec.Body).Decode(&raw)
		require.NoError(t, err)

		assert.Contains(t, raw, "days")
		assert.Contains(t, raw, "counts")

		counts := raw["counts"].([]interface{})
		require.Len(t, counts, 1)

		day := counts[0].(map[string]interface{})
		assert.Contains(t, day, "date")
		assert.Contains(t, day, "timestamp")
		assert.Contains(t, day, "total")
		assert.Contains(t, day, "regular")
		assert.Contains(t, day, "coinbase")
	})
}

// ===========================================================================
// Performance Tests
// ===========================================================================

func TestHandler_Performance_E2E(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping E2E performance test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())
	getCountUC := app.NewGetTransactionCountUseCase(repo)
	handler := txHttp.NewHandler(nil, nil, getCountUC)

	router := chi.NewRouter()
	handler.RegisterRoutes(router)

	t.Run("handles large dataset", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now()

		// Insert 1000 transactions spread over 30 days
		for i := 0; i < 30; i++ {
			date := now.AddDate(0, 0, -i)
			for j := 0; j < 33; j++ {
				db.InsertTransaction(t, fmt.Sprintf("tx_%d_%d", i, j), date.UnixMilli(), true)
			}
		}

		req := httptest.NewRequest(http.MethodGet, "/transactions/count?days=30", nil)
		rec := httptest.NewRecorder()

		start := time.Now()
		router.ServeHTTP(rec, req)
		elapsed := time.Since(start)

		require.Equal(t, http.StatusOK, rec.Code)
		assert.Less(t, elapsed, 5*time.Second) // Should complete within 5 seconds

		var response txHttp.TransactionCountHistoryDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		assert.Len(t, response.Counts, 30)
	})
}

// ===========================================================================
// Concurrent Request Tests
// ===========================================================================

func TestHandler_ConcurrentRequests_E2E(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping E2E concurrent test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())
	getCountUC := app.NewGetTransactionCountUseCase(repo)
	handler := txHttp.NewHandler(nil, nil, getCountUC)

	router := chi.NewRouter()
	handler.RegisterRoutes(router)

	t.Run("handles 20 concurrent requests", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions")

		now := time.Now().UnixMilli()
		for i := 0; i < 10; i++ {
			db.InsertTransaction(t, fmt.Sprintf("tx_%d", i), now, true)
		}

		done := make(chan bool, 20)
		for i := 0; i < 20; i++ {
			go func() {
				req := httptest.NewRequest(http.MethodGet, "/transactions/count", nil)
				rec := httptest.NewRecorder()

				router.ServeHTTP(rec, req)

				assert.Equal(t, http.StatusOK, rec.Code)
				done <- true
			}()
		}

		// Wait for all requests
		for i := 0; i < 20; i++ {
			select {
			case <-done:
			case <-time.After(10 * time.Second):
				t.Fatal("Timeout waiting for concurrent requests")
			}
		}
	})
}
