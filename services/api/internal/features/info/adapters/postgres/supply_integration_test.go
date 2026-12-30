package postgres

import (
	"context"
	"testing"

	"github.com/stretchr/testify/require"

	"github.com/qaspa-org/qaspa/services/api/internal/testutil"
)

// The kept sum (migration 007) must follow every way the indexer changes the UTXO set.
func TestIndexedSupply_Integration(t *testing.T) {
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
		supply, err := repo.GetCoinSupply(ctx)
		require.NoError(t, err)
		require.EqualValues(t, want, supply.CirculatingSompi)
		stored, err := repo.q.GetCirculatingSompi(ctx)
		require.NoError(t, err)
		require.EqualValues(t, want, stored)
	}
	exec := func(sql string, args ...any) {
		t.Helper()
		_, err := db.Pool.Exec(ctx, sql, args...)
		require.NoError(t, err)
	}
	// the indexer's write (accept_transactions.rs): outputs that are there already are skipped
	const insert = `INSERT INTO utxos (transaction_id, output_index, address, amount, script_public_key, script_type,
			block_daa_score)
		SELECT h, 0, 'address', a, '\x00', (enum_range(NULL::script_type))[1], 1
		FROM unnest($1::text[], $2::bigint[]) AS u(h, a) ON CONFLICT DO NOTHING`

	check(0)
	exec(insert, []string{"a", "b", "c"}, []int64{1, 20, 300})
	check(321)
	exec(insert, []string{"a", "b", "c"}, []int64{1, 20, 300}) // all of them again
	check(321)
	exec(insert, []string{"c", "d"}, []int64{300, 4000}) // a part of them again
	check(4321)

	// spent: the indexer deletes with a join, some of the outputs are unknown
	exec(`WITH s AS (SELECT unnest($1::text[]) h, 0 i)
		DELETE FROM utxos u USING s WHERE u.transaction_id = s.h AND u.output_index = s.i`, []string{"b", "unknown"})
	check(4301)
	// blocks left the selected chain (remove_chain_blocks.rs)
	exec(`DELETE FROM utxos WHERE transaction_id = ANY($1)`, []string{"a"})
	check(4300)
	exec(`DELETE FROM utxos WHERE transaction_id = ANY($1)`, []string{"unknown"})
	check(4300)

	exec(`UPDATE utxos SET address = 'other'`)
	check(4300)
	exec(`UPDATE utxos SET amount = amount - 100`)
	check(4100)

	tx, err := db.Pool.Begin(ctx)
	require.NoError(t, err)
	_, err = tx.Exec(ctx, insert, []string{"e"}, []int64{50000})
	require.NoError(t, err)
	require.NoError(t, tx.Rollback(ctx))
	check(4100)

	db.Truncate(t, "utxos")
	check(0)
	exec(insert, []string{"a"}, []int64{7})
	check(7)

	// proof that the total is read and the table is not added up
	exec(`UPDATE indexed_supply SET total_sompi = 42`)
	supply, err := repo.GetCoinSupply(ctx)
	require.NoError(t, err)
	require.EqualValues(t, 42, supply.CirculatingSompi)

	// schema 6 does not keep the total
	exec(`DROP TRIGGER sum_inserted_utxos ON utxos; DROP TRIGGER sum_updated_utxos ON utxos;
		DROP TRIGGER sum_deleted_utxos ON utxos; DROP TRIGGER sum_truncated_utxos ON utxos; DROP TABLE indexed_supply`)
	check(7)
}
