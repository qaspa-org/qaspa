package postgres

import (
	"context"
	"sort"
	"testing"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/features/stealth/domain"
	"github.com/qaspa-org/qaspa/services/api/internal/testutil"
)

// Every stealth read (list, unspent, anchor, scan, block view tags, stats) must expose only selected-chain rows
// (is_accepted) with their selected-chain spent state, across both first-page and cursor queries.
func TestStealthReadsFollowSelectedChainState_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("integration test")
	}
	db := testutil.NewTestDB(t)
	defer db.Close(t)
	ctx := context.Background()

	const block = "b1"
	db.InsertBlock(t, block, 10, 10)
	rows := []struct {
		tx              string
		amount          int64
		accepted, spent bool
	}{
		{"observed", 1000, false, false},    // observed in a block, never accepted
		{"accepted", 2000, true, false},     // accepted, unspent
		{"spent", 4000, true, true},         // accepted, spent by an accepted transaction
		{"orphaned", 8000, false, true},     // creator left the selected chain; stale spent flag must not leak
		{"orphaned-2", 16000, false, false}, // creator left the selected chain while unspent
	}
	for _, r := range rows {
		db.InsertTransaction(t, r.tx, 1, r.accepted)
		if _, err := db.Pool.Exec(ctx, `
			INSERT INTO tx_outputs (transaction_id, output_index, amount, script_public_key, script_version, script_type, is_spent)
			VALUES ($1, 0, $2, '\x00', 16, 'pubkey', $3)`, r.tx, r.amount, r.spent); err != nil {
			t.Fatal(err)
		}
		if _, err := db.Pool.Exec(ctx, `
			INSERT INTO stealth_outputs (transaction_id, output_index, view_tag, ephemeral_pubkey, destination_pubkey,
				amount, block_hash, block_daa_score, block_time, anchor_hint, is_coinbase, is_accepted, is_spent)
			VALUES ($1, 0, 7, 'eph', 'dst', $2, $3, 10, 1, 'anchor', false, $4, $5)`,
			r.tx, r.amount, block, r.accepted, r.spent); err != nil {
			t.Fatal(err)
		}
	}
	repo := NewRepository(sqlcdb.New(db.Pool))
	want := map[string]bool{"accepted": false, "spent": true} // tx -> is_spent
	wantUnspent := map[string]bool{"accepted": false}

	check := func(name string, got []domain.StealthOutput, want map[string]bool) {
		t.Helper()
		seen := map[string]bool{}
		for _, o := range got {
			if _, dup := seen[o.TransactionID]; dup {
				t.Fatalf("%s: duplicate %s", name, o.TransactionID)
			}
			seen[o.TransactionID] = o.IsSpent
		}
		if len(seen) != len(want) {
			t.Fatalf("%s: got %v, want %v", name, keys(seen), keys(want))
		}
		for tx, spent := range want {
			if s, ok := seen[tx]; !ok || s != spent {
				t.Fatalf("%s: got %v, want %v", name, seen, want)
			}
		}
	}
	listAll := func(unspentOnly bool, anchor string) []domain.StealthOutput {
		var out []domain.StealthOutput
		cursor := ""
		for page := 0; page < 10; page++ { // limit 1 drives the WithCursor queries
			res, err := repo.ListOutputs(ctx, 1, cursor, unspentOnly, anchor)
			if err != nil {
				t.Fatal(err)
			}
			out = append(out, res.Outputs...)
			if cursor = res.NextCursor; cursor == "" {
				return out
			}
		}
		t.Fatal("list pagination did not terminate")
		return nil
	}
	check("list", listAll(false, ""), want)
	check("list unspent", listAll(true, ""), wantUnspent)
	check("list anchor", listAll(false, "anchor"), want)
	check("list unspent anchor", listAll(true, "anchor"), wantUnspent)

	var scanned []domain.StealthOutput
	cursor := ""
	for page := 0; page < 10; page++ {
		res, err := repo.ScanByViewTag(ctx, 7, 0, cursor, 1)
		if err != nil {
			t.Fatal(err)
		}
		scanned = append(scanned, res.Outputs...)
		if cursor = res.NextCursor; cursor == "" {
			break
		}
	}
	check("scan", scanned, want)

	tags, err := repo.GetBlockViewTags(ctx, block)
	if err != nil {
		t.Fatal(err)
	}
	var tagged []domain.StealthOutput
	for _, o := range tags.Outputs {
		tagged = append(tagged, domain.StealthOutput{TransactionID: o.TransactionID, IsSpent: o.IsSpent})
	}
	check("block view tags", tagged, want)

	stats, err := repo.GetStats(ctx)
	if err != nil {
		t.Fatal(err)
	}
	if stats.TotalOutputs != 2 || stats.TotalUnspent != 1 || stats.TotalAmountSompi != 6000 || stats.UnspentAmountSompi != 2000 {
		t.Fatalf("stats must count only selected-chain rows: %+v", stats)
	}
}

func keys(m map[string]bool) []string {
	out := make([]string, 0, len(m))
	for k := range m {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}
