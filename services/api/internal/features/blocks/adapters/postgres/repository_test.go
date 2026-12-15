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
	"github.com/qaspa-org/qaspa/services/api/internal/features/blocks/adapters/postgres"
	"github.com/qaspa-org/qaspa/services/api/internal/features/blocks/domain"
	"github.com/qaspa-org/qaspa/services/api/internal/testutil"
)

// =============================================================================
// GetByHash Tests
// =============================================================================

func TestRepository_GetByHash_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping integration test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())

	t.Run("returns block with all fields", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		hash := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		timestamp := time.Now().UnixMilli()
		db.InsertBlockWithDetails(t, hash, 1000, 500, timestamp, true)

		block, err := repo.GetByHash(context.Background(), hash)

		require.NoError(t, err)
		require.NotNil(t, block)
		assert.Equal(t, hash, block.Hash)
		assert.Equal(t, uint64(1000), block.DAAScore)
		assert.Equal(t, uint64(500), block.BlueScore)
		assert.True(t, block.IsChainBlock)
	})

	t.Run("returns nil for non-existent hash", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		block, err := repo.GetByHash(context.Background(), "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb")

		require.NoError(t, err)
		assert.Nil(t, block)
	})

	t.Run("includes parent hashes", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		hash := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		parent1 := "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
		parent2 := "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"

		db.InsertBlockWithDetails(t, hash, 1000, 500, time.Now().UnixMilli(), true)
		db.InsertBlockParent(t, hash, parent1, 0)
		db.InsertBlockParent(t, hash, parent2, 1)

		block, err := repo.GetByHash(context.Background(), hash)

		require.NoError(t, err)
		require.NotNil(t, block)
		assert.Len(t, block.ParentHashes, 2)
		assert.Equal(t, parent1, block.ParentHashes[0])
		assert.Equal(t, parent2, block.ParentHashes[1])
	})

	t.Run("includes transaction IDs", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions", "block_parents", "transaction_blocks", "blocks")

		hash := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		tx1 := "tx1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		tx2 := "tx2_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"

		db.InsertBlockWithDetails(t, hash, 1000, 500, time.Now().UnixMilli(), true)
		db.InsertTransaction(t, tx1, time.Now().UnixMilli(), true)
		db.InsertTransaction(t, tx2, time.Now().UnixMilli(), true)
		db.InsertBlockTransaction(t, hash, tx1)
		db.InsertBlockTransaction(t, hash, tx2)

		block, err := repo.GetByHash(context.Background(), hash)

		require.NoError(t, err)
		require.NotNil(t, block)
		assert.Len(t, block.TransactionIDs, 2)
	})

	t.Run("returns block without parents or transactions", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		hash := "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"
		db.InsertBlockWithDetails(t, hash, 2000, 1000, time.Now().UnixMilli(), true)

		block, err := repo.GetByHash(context.Background(), hash)

		require.NoError(t, err)
		require.NotNil(t, block)
		assert.Empty(t, block.ParentHashes)
		assert.Empty(t, block.TransactionIDs)
	})
}

// =============================================================================
// ListRecent Tests
// =============================================================================

func TestRepository_ListRecent_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping integration test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())

	t.Run("returns blocks ordered by daa_score DESC", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		now := time.Now().UnixMilli()
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000001", 100, 50, now, true)
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000002", 300, 150, now, true)
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000003", 200, 100, now, true)

		blocks, err := repo.ListRecent(context.Background(), 10, 0)

		require.NoError(t, err)
		require.Len(t, blocks, 3)
		assert.Equal(t, uint64(300), blocks[0].DAAScore)
		assert.Equal(t, uint64(200), blocks[1].DAAScore)
		assert.Equal(t, uint64(100), blocks[2].DAAScore)
	})

	t.Run("respects limit parameter", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		now := time.Now().UnixMilli()
		for i := 0; i < 10; i++ {
			hash := fmt.Sprintf("aaaa0000000000000000000000000000000000000000000000000000000000%02d", i)
			db.InsertBlockWithDetails(t, hash, uint64(100+i), uint64(50+i), now, true)
		}

		blocks, err := repo.ListRecent(context.Background(), 3, 0)

		require.NoError(t, err)
		assert.Len(t, blocks, 3)
	})

	t.Run("respects offset parameter", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		now := time.Now().UnixMilli()
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000001", 300, 150, now, true)
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000002", 200, 100, now, true)
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000003", 100, 50, now, true)

		blocks, err := repo.ListRecent(context.Background(), 10, 1)

		require.NoError(t, err)
		require.Len(t, blocks, 2)
		assert.Equal(t, uint64(200), blocks[0].DAAScore)
		assert.Equal(t, uint64(100), blocks[1].DAAScore)
	})

	t.Run("returns empty slice for empty db", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		blocks, err := repo.ListRecent(context.Background(), 10, 0)

		require.NoError(t, err)
		assert.Empty(t, blocks)
	})

	t.Run("includes transaction IDs for each block", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions", "block_parents", "transaction_blocks", "blocks")

		now := time.Now().UnixMilli()
		hash := "aaaa000000000000000000000000000000000000000000000000000000000001"
		tx1 := "tx1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"

		db.InsertBlockWithDetails(t, hash, 1000, 500, now, true)
		db.InsertTransaction(t, tx1, now, true)
		db.InsertBlockTransaction(t, hash, tx1)

		blocks, err := repo.ListRecent(context.Background(), 10, 0)

		require.NoError(t, err)
		require.Len(t, blocks, 1)
		assert.Len(t, blocks[0].TransactionIDs, 1)
	})
}

// =============================================================================
// ListAfterHash Tests
// =============================================================================

func TestRepository_ListAfterHash_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping integration test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())

	t.Run("returns blocks after given hash", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		now := time.Now().UnixMilli()
		lowHash := "aaaa000000000000000000000000000000000000000000000000000000000001"

		db.InsertBlockWithDetails(t, lowHash, 100, 50, now, true)
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000002", 200, 100, now, true)
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000003", 300, 150, now, true)

		blocks, err := repo.ListAfterHash(context.Background(), lowHash, 10)

		require.NoError(t, err)
		require.Len(t, blocks, 2)
		assert.Equal(t, uint64(200), blocks[0].DAAScore)
		assert.Equal(t, uint64(300), blocks[1].DAAScore)
	})

	t.Run("returns nil for non-existent hash", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		blocks, err := repo.ListAfterHash(context.Background(), "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb", 10)

		require.NoError(t, err)
		assert.Nil(t, blocks)
	})

	t.Run("orders by daa_score ASC", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		now := time.Now().UnixMilli()
		lowHash := "aaaa000000000000000000000000000000000000000000000000000000000001"

		db.InsertBlockWithDetails(t, lowHash, 100, 50, now, true)
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000002", 300, 150, now, true)
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000003", 200, 100, now, true)
		db.InsertBlockWithDetails(t, "aaaa000000000000000000000000000000000000000000000000000000000004", 400, 200, now, true)

		blocks, err := repo.ListAfterHash(context.Background(), lowHash, 10)

		require.NoError(t, err)
		require.Len(t, blocks, 3)
		assert.Equal(t, uint64(200), blocks[0].DAAScore)
		assert.Equal(t, uint64(300), blocks[1].DAAScore)
		assert.Equal(t, uint64(400), blocks[2].DAAScore)
	})

	t.Run("respects limit parameter", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		now := time.Now().UnixMilli()
		lowHash := "aaaa000000000000000000000000000000000000000000000000000000000001"

		db.InsertBlockWithDetails(t, lowHash, 100, 50, now, true)
		for i := 2; i <= 10; i++ {
			hash := fmt.Sprintf("aaaa0000000000000000000000000000000000000000000000000000000000%02d", i)
			db.InsertBlockWithDetails(t, hash, uint64(100*i), uint64(50*i), now, true)
		}

		blocks, err := repo.ListAfterHash(context.Background(), lowHash, 3)

		require.NoError(t, err)
		assert.Len(t, blocks, 3)
	})
}

// =============================================================================
// GetParentHashes Tests
// =============================================================================

func TestRepository_GetParentHashes_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping integration test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())

	t.Run("returns parent hashes in order", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		hash := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		parent1 := "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
		parent2 := "cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
		parent3 := "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"

		db.InsertBlockWithDetails(t, hash, 1000, 500, time.Now().UnixMilli(), true)
		db.InsertBlockParent(t, hash, parent1, 0)
		db.InsertBlockParent(t, hash, parent2, 1)
		db.InsertBlockParent(t, hash, parent3, 2)

		parents, err := repo.GetParentHashes(context.Background(), hash)

		require.NoError(t, err)
		require.Len(t, parents, 3)
		assert.Equal(t, parent1, parents[0])
		assert.Equal(t, parent2, parents[1])
		assert.Equal(t, parent3, parents[2])
	})

	t.Run("returns empty for block without parents", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		hash := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		db.InsertBlockWithDetails(t, hash, 1000, 500, time.Now().UnixMilli(), true)

		parents, err := repo.GetParentHashes(context.Background(), hash)

		require.NoError(t, err)
		assert.Empty(t, parents)
	})

	t.Run("returns empty for non-existent block", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		parents, err := repo.GetParentHashes(context.Background(), "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")

		require.NoError(t, err)
		assert.Empty(t, parents)
	})
}

// =============================================================================
// GetTransactionIDs Tests
// =============================================================================

func TestRepository_GetTransactionIDs_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping integration test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())

	t.Run("returns all transaction IDs", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions", "block_parents", "transaction_blocks", "blocks")

		hash := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		tx1 := "tx1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		tx2 := "tx2_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		tx3 := "tx3_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"

		db.InsertBlockWithDetails(t, hash, 1000, 500, time.Now().UnixMilli(), true)
		db.InsertTransaction(t, tx1, time.Now().UnixMilli(), true)
		db.InsertTransaction(t, tx2, time.Now().UnixMilli(), true)
		db.InsertTransaction(t, tx3, time.Now().UnixMilli(), true)
		db.InsertBlockTransaction(t, hash, tx1)
		db.InsertBlockTransaction(t, hash, tx2)
		db.InsertBlockTransaction(t, hash, tx3)

		txIDs, err := repo.GetTransactionIDs(context.Background(), hash)

		require.NoError(t, err)
		assert.Len(t, txIDs, 3)
	})

	t.Run("returns empty for block without transactions", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions", "block_parents", "transaction_blocks", "blocks")

		hash := "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
		db.InsertBlockWithDetails(t, hash, 1000, 500, time.Now().UnixMilli(), true)

		txIDs, err := repo.GetTransactionIDs(context.Background(), hash)

		require.NoError(t, err)
		assert.Empty(t, txIDs)
	})

	t.Run("returns empty for non-existent block", func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions", "block_parents", "transaction_blocks", "blocks")

		txIDs, err := repo.GetTransactionIDs(context.Background(), "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")

		require.NoError(t, err)
		assert.Empty(t, txIDs)
	})
}

// =============================================================================
// Edge Cases and Performance Tests
// =============================================================================

func TestRepository_LargeBlockList_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping integration test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())

	t.Run("handles 100 blocks efficiently", func(t *testing.T) {
		db.Truncate(t, "block_parents", "transaction_blocks", "blocks")

		now := time.Now().UnixMilli()
		for i := 0; i < 100; i++ {
			hash := "aaaa0000000000000000000000000000000000000000000000000000000000" + fmt.Sprintf("%02x", i)
			db.InsertBlockWithDetails(t, hash, uint64(i), uint64(i/2), now, true)
		}

		start := time.Now()
		blocks, err := repo.ListRecent(context.Background(), 100, 0)
		elapsed := time.Since(start)

		require.NoError(t, err)
		assert.Len(t, blocks, 100)
		assert.Less(t, elapsed, 5*time.Second, "Query took too long")
	})
}

// =============================================================================
// Deterministic Order Tests
// =============================================================================

// Blocks that share a score, parents at the same level and a block's transactions come back in hash order, not in
// whatever order the rows happen to sit on disk. Rows are inserted in reverse of the expected order so that a query
// without an explicit tie-breaker would return them the wrong way round.
func TestRepository_DeterministicOrder_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("Skipping integration test in short mode")
	}

	db := testutil.NewTestDB(t)
	defer db.Close(t)

	repo := postgres.NewRepository(sqlcdb.New(db.Pool), zap.NewNop())
	ctx := context.Background()

	hashA := "a000000000000000000000000000000000000000000000000000000000000000"
	hashB := "b000000000000000000000000000000000000000000000000000000000000000"
	hashC := "c000000000000000000000000000000000000000000000000000000000000000"
	low := "0100000000000000000000000000000000000000000000000000000000000000"
	high := "ff00000000000000000000000000000000000000000000000000000000000000"

	hashesOf := func(blocks []*domain.Block) []string {
		out := make([]string, len(blocks))
		for i, b := range blocks {
			out[i] = b.Hash
		}
		return out
	}

	// low (daa 100) < three blocks tied at daa/blue 200 < high (daa 300); ties inserted as b, c, a.
	seed := func(t *testing.T) {
		db.Truncate(t, "tx_inputs", "transactions", "block_parents", "transaction_blocks", "blocks")
		now := time.Now().UnixMilli()
		db.InsertBlockWithDetails(t, low, 100, 100, now, true)
		db.InsertBlockWithDetails(t, hashB, 200, 200, now, false)
		db.InsertBlockWithDetails(t, hashC, 200, 200, now, false)
		db.InsertBlockWithDetails(t, hashA, 200, 200, now, true)
		db.InsertBlockWithDetails(t, high, 300, 300, now, true)
	}

	t.Run("ListRecent breaks daa_score ties by hash DESC across pages", func(t *testing.T) {
		seed(t)

		all, err := repo.ListRecent(ctx, 10, 0)
		require.NoError(t, err)
		assert.Equal(t, []string{high, hashC, hashB, hashA, low}, hashesOf(all))

		var paged []string
		for offset := 0; offset < 5; offset += 2 {
			page, err := repo.ListRecent(ctx, 2, offset)
			require.NoError(t, err)
			paged = append(paged, hashesOf(page)...)
		}
		assert.Equal(t, hashesOf(all), paged)
	})

	t.Run("ListAfterHash breaks daa_score ties by hash ASC", func(t *testing.T) {
		seed(t)

		blocks, err := repo.ListAfterHash(ctx, low, 10)
		require.NoError(t, err)
		assert.Equal(t, []string{hashA, hashB, hashC, high}, hashesOf(blocks))

		// The LIMIT boundary falls inside the tie group: the first two by hash, not two arbitrary ones.
		blocks, err = repo.ListAfterHash(ctx, low, 2)
		require.NoError(t, err)
		assert.Equal(t, []string{hashA, hashB}, hashesOf(blocks))
	})

	t.Run("ListAfterHash paging from a tied lowHash returns the rest of its tie group", func(t *testing.T) {
		seed(t)

		// Each page's last hash is the next lowHash. With `daa_score > low` alone, paging from
		// hashA would skip hashB and hashC (same DAA score) and jump to high.
		blocks, err := repo.ListAfterHash(ctx, hashA, 10)
		require.NoError(t, err)
		assert.Equal(t, []string{hashB, hashC, high}, hashesOf(blocks))

		var walked []string
		cursor := low
		for i := 0; i < 10; i++ {
			page, err := repo.ListAfterHash(ctx, cursor, 1)
			require.NoError(t, err)
			if len(page) == 0 {
				break
			}
			walked = append(walked, page[0].Hash)
			cursor = page[0].Hash
		}
		assert.Equal(t, []string{hashA, hashB, hashC, high}, walked, "a one-per-page walk visits every block once")
	})

	t.Run("ListFromBlueScore breaks blue_score ties by hash ASC", func(t *testing.T) {
		seed(t)

		blocks, err := repo.ListFromBlueScore(ctx, 200, 10)
		require.NoError(t, err)
		assert.Equal(t, []string{hashA, hashB, hashC, high}, hashesOf(blocks))

		blocks, err = repo.ListFromBlueScore(ctx, 200, 2)
		require.NoError(t, err)
		assert.Equal(t, []string{hashA, hashB}, hashesOf(blocks))
	})

	t.Run("parents at the same level are ordered by hash", func(t *testing.T) {
		seed(t)
		db.InsertBlockParent(t, high, hashC, 0)
		db.InsertBlockParent(t, high, low, 1)
		db.InsertBlockParent(t, high, hashA, 0)
		db.InsertBlockParent(t, high, hashB, 0)

		parents, err := repo.GetParentHashes(ctx, high)
		require.NoError(t, err)
		assert.Equal(t, []string{hashA, hashB, hashC, low}, parents)
	})

	t.Run("transaction IDs are ordered per block, single and batched", func(t *testing.T) {
		seed(t)
		tx1 := "1100000000000000000000000000000000000000000000000000000000000000"
		tx2 := "2200000000000000000000000000000000000000000000000000000000000000"
		tx3 := "3300000000000000000000000000000000000000000000000000000000000000"
		now := time.Now().UnixMilli()
		for _, tx := range []string{tx3, tx1, tx2} {
			db.InsertTransaction(t, tx, now, true)
		}
		// tx2 is in two blocks; links are inserted out of order.
		db.InsertBlockTransaction(t, hashA, tx3)
		db.InsertBlockTransaction(t, hashB, tx2)
		db.InsertBlockTransaction(t, hashA, tx2)
		db.InsertBlockTransaction(t, hashA, tx1)

		ids, err := repo.GetTransactionIDs(ctx, hashA)
		require.NoError(t, err)
		assert.Equal(t, []string{tx1, tx2, tx3}, ids)

		block, err := repo.GetByHash(ctx, hashA)
		require.NoError(t, err)
		require.NotNil(t, block)
		assert.Equal(t, []string{tx1, tx2, tx3}, block.TransactionIDs)

		blocks, err := repo.ListFromBlueScore(ctx, 200, 10)
		require.NoError(t, err)
		require.Equal(t, []string{hashA, hashB, hashC, high}, hashesOf(blocks))
		assert.Equal(t, []string{tx1, tx2, tx3}, blocks[0].TransactionIDs)
		assert.Equal(t, []string{tx2}, blocks[1].TransactionIDs)
		assert.Empty(t, blocks[2].TransactionIDs)
	})
}
