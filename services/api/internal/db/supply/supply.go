// Package supply reads the sum of the UTXO set without adding it up each time.
package supply

import (
	"context"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
)

// Read returns the exact sum of the UTXO set in sompi: the total that the triggers of migration 007 keep, or a sum over
// the whole table on an older schema, which this release still reads.
func Read(ctx context.Context, db sqlcdb.DBTX) (int64, error) {
	var hasTotal bool
	if err := db.QueryRow(ctx, "SELECT to_regclass('indexed_supply') IS NOT NULL").Scan(&hasTotal); err != nil {
		return 0, err
	}
	if !hasTotal {
		return sqlcdb.New(db).GetCirculatingSompi(ctx)
	}
	var total int64
	err := db.QueryRow(ctx, "SELECT total_sompi::bigint FROM indexed_supply WHERE singleton").Scan(&total)
	return total, err
}
