package postgres

import (
	"context"
	"errors"
	"math"
	"testing"

	"github.com/jackc/pgx/v5/pgconn"
	"github.com/stretchr/testify/require"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/shared/types"
	"github.com/qaspa-org/qaspa/services/api/internal/testutil"
)

// Synthetic adapter boundaries are not statements about valid consensus outputs.
func TestCoinSupplySQLRange_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("integration test")
	}
	db := testutil.NewTestDB(t)
	defer db.Close(t)
	ctx := context.Background()
	repo := NewRepository(sqlcdb.New(db.Pool))
	cases := []struct {
		name      string
		amounts   []int64
		want      uint64
		errorKind string
	}{
		{"empty", nil, 0, ""},
		{"above-js-safe-integer", []int64{1<<53, 1}, 1<<53 + 1, ""},
		{"sql-upper-bound", []int64{math.MaxInt64 - 1, 1}, math.MaxInt64, ""},
		{"sql-sum-overflow", []int64{math.MaxInt64, 1}, 0, "overflow"},
		{"negative-total", []int64{-1}, 0, "negative"},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			db.Truncate(t, "utxos")
			for i, amount := range tc.amounts {
				_, err := db.Pool.Exec(ctx, `INSERT INTO utxos
					(transaction_id, output_index, address, amount, script_public_key, script_type, block_daa_score)
					VALUES ('boundary', $1, 'boundary-address', $2, '\x00', 'pubkey', 0)`, i, amount)
				require.NoError(t, err)
			}
			supply, err := repo.GetCoinSupply(ctx)
			switch tc.errorKind {
			case "overflow":
				var pgErr *pgconn.PgError
				require.True(t, errors.As(err, &pgErr), "expected PostgreSQL range error: %v", err)
				require.Equal(t, "22003", pgErr.Code)
			case "negative":
				require.ErrorIs(t, err, types.ErrNegativeSompi)
			default:
				require.NoError(t, err)
				require.Equal(t, tc.want, supply.CirculatingSompi)
			}
		})
	}
}
