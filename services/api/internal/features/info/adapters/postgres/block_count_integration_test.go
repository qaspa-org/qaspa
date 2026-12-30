package postgres

import (
	"context"
	"testing"

	"github.com/stretchr/testify/require"

	"github.com/qaspa-org/qaspa/services/api/internal/testutil"
)

// The kept total (migration 006) must follow every way the indexer changes the blocks table.
func TestBlockCount_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("integration test")
	}
	db := testutil.NewTestDB(t)
	defer db.Close(t)
	ctx := context.Background()
	repo := NewRepository(db.Pool)

	// what the API reports and what is really stored
	check := func(want int) {
		t.Helper()
		dag, err := repo.GetBlockDAGInfo(ctx)
		require.NoError(t, err)
		require.EqualValues(t, want, dag.BlockCount)
		stored, err := repo.q.GetBlockCount(ctx)
		require.NoError(t, err)
		require.EqualValues(t, want, stored)
	}
	// the indexer's write: blocks seen before are updated in place, new ones are added
	const upsert = `INSERT INTO blocks (hash, version, daa_score, blue_score, blue_work, timestamp, hash_merkle_root,
			accepted_id_merkle_root, utxo_commitment, bits, nonce, is_chain_block)
		SELECT h, 1, 1, 1, 'abc', 1, 'merkle', 'accepted', 'utxo', 123, '456', true FROM unnest($1::text[]) AS h
		ON CONFLICT (hash) DO UPDATE SET daa_score = EXCLUDED.daa_score`
	write := func(hashes ...string) {
		t.Helper()
		_, err := db.Pool.Exec(ctx, upsert, hashes)
		require.NoError(t, err)
	}

	check(0)
	write("a", "b", "c")
	check(3)
	write("a", "b", "c") // all of them again
	check(3)
	write("b", "c", "d") // a part of them again
	check(4)

	tx, err := db.Pool.Begin(ctx)
	require.NoError(t, err)
	_, err = tx.Exec(ctx, upsert, []string{"e", "f"})
	require.NoError(t, err)
	require.NoError(t, tx.Rollback(ctx))
	check(4)

	_, err = db.Pool.Exec(ctx, `DELETE FROM blocks WHERE hash IN ('a', 'b', 'unknown')`)
	require.NoError(t, err)
	check(2)
	db.Truncate(t, "blocks")
	check(0)
	write("a")
	check(1)

	// proof that the total is read and the table is not counted
	_, err = db.Pool.Exec(ctx, `UPDATE indexed_block_count SET total = 42`)
	require.NoError(t, err)
	dag, err := repo.GetBlockDAGInfo(ctx)
	require.NoError(t, err)
	require.EqualValues(t, 42, dag.BlockCount)

	// schema 5 has no counter
	_, err = db.Pool.Exec(ctx, `DROP TRIGGER count_inserted_blocks ON blocks; DROP TRIGGER count_deleted_blocks ON blocks;
		DROP TRIGGER count_truncated_blocks ON blocks; DROP TABLE indexed_block_count`)
	require.NoError(t, err)
	check(1)
}
