// Package blockcount reads the number of indexed blocks without counting them each time.
package blockcount

import (
	"context"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
)

// Read returns the exact number of indexed blocks: the total that the triggers of migration 006 keep, or a count of
// the whole table on an older schema, which this release still reads.
func Read(ctx context.Context, db sqlcdb.DBTX) (int64, error) {
	var hasCounter bool
	if err := db.QueryRow(ctx, "SELECT to_regclass('indexed_block_count') IS NOT NULL").Scan(&hasCounter); err != nil {
		return 0, err
	}
	if !hasCounter {
		return sqlcdb.New(db).GetBlockCount(ctx)
	}
	var total int64
	err := db.QueryRow(ctx, "SELECT total FROM indexed_block_count WHERE singleton").Scan(&total)
	return total, err
}
