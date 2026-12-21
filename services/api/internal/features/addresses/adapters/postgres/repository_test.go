package postgres

import (
	"context"
	"fmt"
	"testing"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/features/addresses/domain"
	"github.com/qaspa-org/qaspa/services/api/internal/testutil"
)

// Address history: one row per transaction with what the address received and spent in it; totals and pages count
// transactions, and rows at the same DAA score page in a stable order.
func TestGetTransactions_OneRowPerTransaction_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("integration test")
	}
	db := testutil.NewTestDB(t)
	defer db.Close(t)
	ctx := context.Background()
	const a = "qaspa-dev1addr"
	for _, r := range []struct {
		tx      string
		isInput bool
		amount  int64
		daa     int64
	}{
		{"aa", false, 500, 10},                        // reward
		{"bb", true, 500, 20}, {"bb", false, 120, 20}, // spend 500, change 120
		{"cc", false, 7, 20}, {"dd", false, 8, 20}, // same DAA score as bb
	} {
		if _, err := db.Pool.Exec(ctx, `INSERT INTO address_tx(address, transaction_id, is_input, amount, block_daa_score,
			block_time) VALUES ($1, $2, $3, $4, $5::bigint, $5::bigint * 1000)`, a, r.tx, r.isInput, r.amount, r.daa); err != nil {
			t.Fatal(err)
		}
	}
	repo := NewRepository(sqlcdb.New(db.Pool))

	all, total, err := repo.GetTransactions(ctx, a, 10, 0)
	if err != nil {
		t.Fatal(err)
	}
	want := []domain.AddressTransaction{
		{TransactionID: "bb", BlockDAAScore: 20, BlockTime: 20000, Received: 120, Spent: 500},
		{TransactionID: "cc", BlockDAAScore: 20, BlockTime: 20000, Received: 7},
		{TransactionID: "dd", BlockDAAScore: 20, BlockTime: 20000, Received: 8},
		{TransactionID: "aa", BlockDAAScore: 10, BlockTime: 10000, Received: 500},
	}
	if total != 4 || len(all) != len(want) {
		t.Fatalf("total %d rows %+v", total, all)
	}
	for i := range want {
		if all[i] != want[i] {
			t.Fatalf("row %d: got %+v want %+v", i, all[i], want[i])
		}
	}
	if n, _ := repo.GetTransactionCount(ctx, a); n != total {
		t.Fatalf("transactions-count %d != list total %d", n, total)
	}
	var paged []string
	for off := 0; off < 4; off += 2 {
		page, _, err := repo.GetTransactions(ctx, a, 2, off)
		if err != nil {
			t.Fatal(err)
		}
		for _, p := range page {
			paged = append(paged, p.TransactionID)
		}
	}
	if len(paged) != 4 || paged[0] != "bb" || paged[1] != "cc" || paged[2] != "dd" || paged[3] != "aa" {
		t.Fatalf("pages %v", paged)
	}
}

// Addresses with equal balances in the top list are ordered by address, so the cut at the limit is stable.
func TestGetTopAddresses_TieOrder_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("integration test")
	}
	db := testutil.NewTestDB(t)
	defer db.Close(t)
	ctx := context.Background()
	for i, r := range []struct {
		address string
		amount  int64
	}{
		{"qaspa-dev1c", 50}, {"qaspa-dev1a", 50}, {"qaspa-dev1z", 90}, {"qaspa-dev1b", 50},
	} {
		if _, err := db.Pool.Exec(ctx, `INSERT INTO utxos(transaction_id, output_index, address, amount,
			script_public_key, script_type, block_daa_score) VALUES ($1, 0, $2, $3, '\x00', 'pubkey', 1)`,
			fmt.Sprintf("tx%d", i), r.address, r.amount); err != nil {
			t.Fatal(err)
		}
	}
	repo := NewRepository(sqlcdb.New(db.Pool))

	top, err := repo.GetTopAddresses(ctx, 3)
	if err != nil {
		t.Fatal(err)
	}
	want := []TopAddress{{"qaspa-dev1z", 90}, {"qaspa-dev1a", 50}, {"qaspa-dev1b", 50}}
	if len(top) != len(want) {
		t.Fatalf("got %+v", top)
	}
	for i := range want {
		if top[i] != want[i] {
			t.Fatalf("row %d: got %+v want %+v", i, top[i], want[i])
		}
	}
}
