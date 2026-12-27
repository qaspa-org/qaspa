package http_test

import (
	"encoding/json"
	"fmt"
	"net/http"
	"net/http/httptest"
	"testing"
	"time"

	"github.com/go-chi/chi/v5"
	"github.com/stretchr/testify/assert"
	"github.com/stretchr/testify/require"
	"go.uber.org/zap"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/features/blocks/adapters/postgres"
	"github.com/qaspa-org/qaspa/services/api/internal/features/blocks/app"
	blocksHttp "github.com/qaspa-org/qaspa/services/api/internal/features/blocks/transport/http"
	"github.com/qaspa-org/qaspa/services/api/internal/testutil"
)

// =============================================================================
// E2E Tests: Full stack with real database
// =============================================================================

func TestHandler_GetBlock_E2E(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping E2E test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	logger := zap.NewNop()
	repo := postgres.NewRepository(sqlcdb.New(db.Pool), logger)
	getBlockUC := app.NewGetBlockUseCase(repo)
	listBlocksUC := app.NewListBlocksUseCase(repo)
	listFromBlueScoreUC := app.NewListFromBlueScoreUseCase(repo)
	handler := blocksHttp.NewHandler(getBlockUC, listBlocksUC, listFromBlueScoreUC)

	router := chi.NewRouter()
	handler.RegisterRoutes(router)

	t.Run("returns block with full data from database", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions", "block_parents", "transaction_blocks", "blocks")

		hash := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		parent1 := "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
		tx1 := "tx1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"

		db.InsertBlockWithDetails(t, hash, 1000, 500, time.Now().UnixMilli(), true)
		db.InsertBlockParent(t, hash, parent1, 0)
		db.InsertTransaction(t, tx1, time.Now().UnixMilli(), true)
		db.InsertBlockTransaction(t, hash, tx1)

		req := httptest.NewRequest(http.MethodGet, "/blocks/"+hash, nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response blocksHttp.BlockDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		assert.Equal(t, hash, response.VerboseData.Hash)
		assert.Equal(t, "1000", response.Header.DAAScore)
		assert.Len(t, response.Header.Parents, 1)
		assert.Len(t, response.Header.Parents[0].ParentHashes, 1)
		assert.Equal(t, parent1, response.Header.Parents[0].ParentHashes[0])
		assert.Len(t, response.VerboseData.TransactionIDs, 1)
	})

	t.Run("returns 404 for non-existent block", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		hash := "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
		req := httptest.NewRequest(http.MethodGet, "/blocks/"+hash, nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		assert.Equal(t, http.StatusNotFound, rec.Code)
	})

	t.Run("returns 400 for invalid hash", func(t *testing.T) {
		req := httptest.NewRequest(http.MethodGet, "/blocks/invalid-hash", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		assert.Equal(t, http.StatusBadRequest, rec.Code)
	})
}

func TestHandler_ListBlocks_E2E(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping E2E test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	logger := zap.NewNop()
	repo := postgres.NewRepository(sqlcdb.New(db.Pool), logger)
	getBlockUC := app.NewGetBlockUseCase(repo)
	listBlocksUC := app.NewListBlocksUseCase(repo)
	listFromBlueScoreUC := app.NewListFromBlueScoreUseCase(repo)
	handler := blocksHttp.NewHandler(getBlockUC, listBlocksUC, listFromBlueScoreUC)

	router := chi.NewRouter()
	handler.RegisterRoutes(router)

	t.Run("returns blocks ordered by DAA score DESC", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		now := time.Now().UnixMilli()
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000001", 100, 50, now, true)
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000002", 300, 150, now, true)
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000003", 200, 100, now, true)

		req := httptest.NewRequest(http.MethodGet, "/blocks", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response []*blocksHttp.BlockSummaryDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		require.Len(t, response, 3)
		assert.Equal(t, uint64(300), response[0].DAAScore)
		assert.Equal(t, uint64(200), response[1].DAAScore)
		assert.Equal(t, uint64(100), response[2].DAAScore)
	})

	t.Run("respects limit and offset parameters", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		now := time.Now().UnixMilli()
		for i := 0; i < 10; i++ {
			hash := fmt.Sprintf("aaaa0000000000000000000000000000000000000000000000000000000000%02d", i)
			db.InsertBlockWithDetails(t, hash, uint64(1000-i*10), uint64(500-i*5), now, true)
		}

		req := httptest.NewRequest(http.MethodGet, "/blocks?limit=3&offset=2", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response []*blocksHttp.BlockSummaryDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		assert.Len(t, response, 3)
		assert.Equal(t, uint64(980), response[0].DAAScore)
	})

	t.Run("returns empty array for empty database", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		req := httptest.NewRequest(http.MethodGet, "/blocks", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response []*blocksHttp.BlockSummaryDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		assert.Empty(t, response)
	})

	t.Run("lowHash pagination works correctly", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		now := time.Now().UnixMilli()
		lowHash := "aaaa000000000000000000000000000000000000000000000000000000000001"

		db.InsertBlockWithDetails(t, lowHash, 100, 50, now, true)
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000002", 200, 100, now, true)
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000003", 300, 150, now, true)

		req := httptest.NewRequest(http.MethodGet, "/blocks?lowHash="+lowHash, nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response []*blocksHttp.BlockSummaryDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		require.Len(t, response, 2)
		assert.Equal(t, uint64(200), response[0].DAAScore)
		assert.Equal(t, uint64(300), response[1].DAAScore)
	})

	t.Run("includes transaction count in summary", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions", "block_parents", "transaction_blocks", "blocks")

		now := time.Now().UnixMilli()
		hash := "aaaa000000000000000000000000000000000000000000000000000000000001"
		tx1 := "tx1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		tx2 := "tx2_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"

		db.InsertBlockWithDetails(t, hash, 1000, 500, now, true)
		db.InsertTransaction(t, tx1, now, true)
		db.InsertTransaction(t, tx2, now, true)
		db.InsertBlockTransaction(t, hash, tx1)
		db.InsertBlockTransaction(t, hash, tx2)

		req := httptest.NewRequest(http.MethodGet, "/blocks", nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response []*blocksHttp.BlockSummaryDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		require.Len(t, response, 1)
		assert.Equal(t, 2, response[0].TxCount)
	})
}

func TestHandler_BlockWithMultipleParents_E2E(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping E2E test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	logger := zap.NewNop()
	repo := postgres.NewRepository(sqlcdb.New(db.Pool), logger)
	getBlockUC := app.NewGetBlockUseCase(repo)
	listBlocksUC := app.NewListBlocksUseCase(repo)
	listFromBlueScoreUC := app.NewListFromBlueScoreUseCase(repo)
	handler := blocksHttp.NewHandler(getBlockUC, listBlocksUC, listFromBlueScoreUC)

	router := chi.NewRouter()
	handler.RegisterRoutes(router)

	t.Run("block with 3 parents returns all parents in order", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		hash := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		parent1 := "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
		parent2 := "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
		parent3 := "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"

		db.InsertBlockWithDetails(t, hash, 1000, 500, time.Now().UnixMilli(), true)
		db.InsertBlockParent(t, hash, parent1, 0)
		db.InsertBlockParent(t, hash, parent2, 0)
		db.InsertBlockParent(t, hash, parent3, 0)

		req := httptest.NewRequest(http.MethodGet, "/blocks/"+hash, nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response blocksHttp.BlockDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		require.Len(t, response.Header.Parents, 1)
		require.Len(t, response.Header.Parents[0].ParentHashes, 3)
		assert.Equal(t, parent1, response.Header.Parents[0].ParentHashes[0])
		assert.Equal(t, parent2, response.Header.Parents[0].ParentHashes[1])
		assert.Equal(t, parent3, response.Header.Parents[0].ParentHashes[2])
	})
}

func TestHandler_BlockWithManyTransactions_E2E(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping E2E test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	logger := zap.NewNop()
	repo := postgres.NewRepository(sqlcdb.New(db.Pool), logger)
	getBlockUC := app.NewGetBlockUseCase(repo)
	listBlocksUC := app.NewListBlocksUseCase(repo)
	listFromBlueScoreUC := app.NewListFromBlueScoreUseCase(repo)
	handler := blocksHttp.NewHandler(getBlockUC, listBlocksUC, listFromBlueScoreUC)

	router := chi.NewRouter()
	handler.RegisterRoutes(router)

	t.Run("block with 50 transactions returns all transaction IDs", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions", "block_parents", "transaction_blocks", "blocks")

		hash := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		now := time.Now().UnixMilli()

		db.InsertBlockWithDetails(t, hash, 1000, 500, now, true)

		for i := 0; i < 50; i++ {
			txID := "tx" + string(rune('a'+i/26)) + string(rune('a'+i%26)) + "_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
			db.InsertTransaction(t, txID, now, true)
			db.InsertBlockTransaction(t, hash, txID)
		}

		req := httptest.NewRequest(http.MethodGet, "/blocks/"+hash, nil)
		rec := httptest.NewRecorder()

		router.ServeHTTP(rec, req)

		require.Equal(t, http.StatusOK, rec.Code)

		var response blocksHttp.BlockDTO
		err := json.NewDecoder(rec.Body).Decode(&response)
		require.NoError(t, err)

		assert.Len(t, response.VerboseData.TransactionIDs, 50)
	})
}
