package main

import (
	"context"
	"errors"
	"net/http"
	"os"
	"reflect"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/qaspa-org/qaspa/services/api/internal/testutil"
)

const genesis = "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8" // pq-devnet-1 genesis observed by the live run

func u64(v uint64) *uint64 { return &v }

func goodState() indexState {
	return indexState{SchemaVersion: 3, Cursor: "c", CursorStored: true, CursorDAAScore: 1000,
		HistoryStart: genesis, HistoryFromGenes: true, NetworkName: "test-network"}
}

const completeCaps = `{"accepted_transactions":"complete","address_history":"complete","current_funds":"indexed",` +
	`"full_history_to_checkpoint":true,"history_from_genesis":true,"history_start_hash":"` + genesis + `"}`

func TestEvaluateReadiness(t *testing.T) {
	cases := []struct {
		name    string
		dbErr   error
		mutate  func(*indexState)
		expect  string
		nodeDAA *uint64
		check   string
		state   string
	}{
		{"ready", nil, nil, genesis, u64(1100), "", ""},
		{"database down", errors.New("down"), nil, genesis, u64(1100), "database", "unavailable"},
		{"schema outdated", nil, func(s *indexState) { s.SchemaVersion = 2 }, genesis, u64(1100), "schema", "outdated"},
		{"indexer not started", nil, func(s *indexState) { s.Cursor, s.CursorStored = "", false }, genesis, u64(1100), "index_progress", "not_started"},
		{"cursor block missing", nil, func(s *indexState) { s.CursorStored = false }, genesis, u64(1100), "index_progress", "cursor_block_missing"},
		{"chain unconfigured", nil, nil, "", u64(1100), "chain", "unconfigured"},
		{"history not from genesis", nil, func(s *indexState) { s.HistoryFromGenes = false; s.HistoryStart = "aa" }, genesis, u64(1100), "chain", "unverified"},
		{"wrong chain", nil, func(s *indexState) { s.HistoryStart = "bb" }, genesis, u64(1100), "chain", "wrong_chain"},
		{"node unknown", nil, nil, genesis, nil, "freshness", "unknown"},
		{"stale", nil, nil, genesis, u64(1601), "freshness", "stale"},
		{"lag at bound", nil, nil, genesis, u64(1600), "", ""},
		{"node behind index", nil, nil, genesis, u64(900), "freshness", "node_behind_index"},
		{"API node unverified", nil, nil, genesis, nil, "node_chain", "unverified"},
		{"missing index network", nil, func(s *indexState) { s.NetworkName = "" }, genesis, u64(1100), "chain", "unknown"},
		{"incomplete index", nil, func(s *indexState) { s.IncompleteReason = "missing_accepted_transactions" }, genesis, u64(1100), "index_progress", "incomplete_history"},
		{"schema newer than this binary", nil, func(s *indexState) { s.SchemaVersion = knownSchemaVersion + 1 }, genesis, u64(1100), "schema", "newer_than_supported"},
		{"schema at the newest known", nil, func(s *indexState) { s.SchemaVersion = knownSchemaVersion }, genesis, u64(1100), "", ""},
		{"complete capabilities", nil, func(s *indexState) { s.Capabilities = completeCaps }, genesis, u64(1100), "", ""},
		{"malformed capabilities", nil, func(s *indexState) { s.Capabilities = "{" }, genesis, u64(1100), "capabilities", "malformed"},
		{"incomplete capabilities without a reason", nil, func(s *indexState) {
			s.Capabilities = strings.Replace(completeCaps, `"address_history":"complete"`, `"address_history":"incomplete"`, 1)
		}, genesis, u64(1100), "capabilities", "incomplete"},
	}
	for _, tc := range cases {
		t.Run(tc.name, func(t *testing.T) {
			st := goodState()
			if tc.mutate != nil {
				tc.mutate(&st)
			}
			r, code := evaluateReadiness(tc.dbErr, st, tc.expect, tc.nodeDAA, 600)
			if tc.check == "" {
				if code != http.StatusOK || r.Status != "ready" {
					t.Fatalf("want ready, got %d %+v", code, r)
				}
				return
			}
			if code != http.StatusServiceUnavailable || r.Status != "not_ready" || r.Checks[tc.check] != tc.state {
				t.Fatalf("want %s=%s not_ready, got %d %+v", tc.check, tc.state, code, r)
			}
		})
	}
}

func TestLoadIndexState_Integration(t *testing.T) {
	if testing.Short() {
		t.Skip("integration test")
	}
	db := testutil.NewTestDB(t)
	defer db.Close(t)
	ctx := context.Background()

	st, err := loadIndexState(ctx, db.Pool)
	if err != nil || st.SchemaVersion < requiredSchemaVersion || st.Cursor != "" {
		t.Fatalf("fresh migrated DB: %+v %v", st, err)
	}

	db.InsertBlock(t, genesis, 0, 0)
	db.InsertBlock(t, "cc", 42, 42)
	for k, v := range map[string]string{"vspc_last_start_hash": "cc", "history_start_hash": genesis, "history_from_genesis": "true", "network_name": "test-network"} {
		if _, err := db.Pool.Exec(ctx, `INSERT INTO vars(key, value) VALUES ($1, $2)`, k, v); err != nil {
			t.Fatal(err)
		}
	}
	st, err = loadIndexState(ctx, db.Pool)
	if err != nil {
		t.Fatal(err)
	}
	want := indexState{SchemaVersion: st.SchemaVersion, Cursor: "cc", CursorStored: true, CursorDAAScore: 42,
		HistoryStart: genesis, HistoryFromGenes: true, NetworkName: "test-network"}
	if !reflect.DeepEqual(st, want) {
		t.Fatalf("got %+v want %+v", st, want)
	}
	if r, code := evaluateReadiness(nil, st, genesis, u64(50), 600); code != http.StatusOK {
		t.Fatalf("want ready: %+v", r)
	}

	// The indexer's per-view coverage and history_capabilities (as KeyValueStore.set_coverage writes them) are shown.
	for k, v := range map[string]string{"coverage_acceptance": "", "coverage_backfill": "", "coverage_address_mapping": "",
		"history_capabilities": completeCaps, "coverage_unrelated": "x"} {
		if _, err := db.Pool.Exec(ctx, `INSERT INTO vars(key, value) VALUES ($1, $2)`, k, v); err != nil {
			t.Fatal(err)
		}
	}
	st, err = loadIndexState(ctx, db.Pool)
	if err != nil {
		t.Fatal(err)
	}
	r, code := evaluateReadiness(nil, st, genesis, u64(50), 600)
	views := map[string]string{"acceptance": "complete", "backfill": "complete", "address_mapping": "complete"}
	caps, _ := r.Coverage["history_capabilities"].(map[string]any)
	if code != http.StatusOK || r.Checks["capabilities"] != "ok" || !reflect.DeepEqual(r.Coverage["views"], views) ||
		caps["current_funds"] != "indexed" || caps["full_history_to_checkpoint"] != true {
		t.Fatalf("complete coverage must be reported and ready: %d %+v", code, r)
	}

	// A mapping gap: fail closed and name the incomplete view.
	partial := strings.Replace(completeCaps, `"address_history":"complete"`, `"address_history":"incomplete"`, 1)
	for k, v := range map[string]string{"coverage_address_mapping": "address_mapping_backlog",
		"index_incomplete_reason": "address_mapping_backlog", "history_capabilities": partial} {
		if _, err := db.Pool.Exec(ctx, `INSERT INTO vars(key, value) VALUES ($1, $2)
			ON CONFLICT (key) DO UPDATE SET value = EXCLUDED.value`, k, v); err != nil {
			t.Fatal(err)
		}
	}
	st, err = loadIndexState(ctx, db.Pool)
	if err != nil {
		t.Fatal(err)
	}
	r, code = evaluateReadiness(nil, st, genesis, u64(50), 600)
	views["address_mapping"] = "address_mapping_backlog"
	if code != http.StatusServiceUnavailable || r.Checks["capabilities"] != "incomplete" ||
		r.Checks["index_progress"] != "incomplete_history" || !reflect.DeepEqual(r.Coverage["views"], views) {
		t.Fatalf("a view gap must be reported and not ready: %d %+v", code, r)
	}

	// A database migrated by a newer release: refuse it, without reading its vars.
	if _, err := db.Pool.Exec(ctx, `INSERT INTO goose_db_version (version_id, is_applied) VALUES ($1, true)`,
		knownSchemaVersion+1); err != nil {
		t.Fatal(err)
	}
	st, err = loadIndexState(ctx, db.Pool)
	if err != nil || st.SchemaVersion != knownSchemaVersion+1 || st.Cursor != "" {
		t.Fatalf("newer schema: %+v %v", st, err)
	}
	if r, code := evaluateReadiness(nil, st, genesis, u64(50), 600); code != http.StatusServiceUnavailable ||
		r.Checks["schema"] != "newer_than_supported" {
		t.Fatalf("a newer schema must not be ready: %d %+v", code, r)
	}
}

// knownSchemaVersion must name the newest migration this binary ships.
func TestKnownSchemaVersionIsTheNewestMigration(t *testing.T) {
	entries, err := os.ReadDir("../../db/migrations")
	if err != nil {
		t.Fatal(err)
	}
	newest := 0
	for _, e := range entries {
		if n, err := strconv.Atoi(strings.SplitN(e.Name(), "_", 2)[0]); err == nil && n > newest {
			newest = n
		}
	}
	if newest != knownSchemaVersion || requiredSchemaVersion > knownSchemaVersion {
		t.Fatalf("newest migration %d, knownSchemaVersion %d, requiredSchemaVersion %d", newest, knownSchemaVersion,
			requiredSchemaVersion)
	}
}

func TestPrunedHistoryCannotBeReady(t *testing.T) {
	st := goodState()
	st.HistoryFromGenes = false
	st.HistoryStart = "pruning-point"
	st.IncompleteReason = "missing_accepted_transactions"
	r, code := evaluateReadiness(nil, st, genesis, u64(1100), 600)
	if code != http.StatusServiceUnavailable || r.Status != "not_ready" ||
		r.Checks["chain"] != "unverified" || r.Checks["index_progress"] != "incomplete_history" ||
		r.Coverage["incomplete_reason"] != "missing_accepted_transactions" {
		t.Fatalf("pruned incomplete history must remain unverified: %d %+v", code, r)
	}
}

func TestDAACache_OneNodeCallPerTTL(t *testing.T) {
	now := time.Unix(0, 0)
	c := &daaCache{ttl: 2 * time.Second, now: func() time.Time { return now }}
	calls := 0
	fetch := func(context.Context) (uint64, error) { calls++; return uint64(100 + calls), nil }
	ctx := context.Background()
	key := daaCacheKey{network: "test-network", genesis: genesis, epoch: 1}
	for i := 0; i < 50; i++ {
		if v := c.get(ctx, key, fetch); v == nil || *v != 101 {
			t.Fatalf("got %v", v)
		}
	}
	if calls != 1 {
		t.Fatalf("calls %d", calls)
	}
	now = now.Add(2 * time.Second)
	if v := c.get(ctx, key, fetch); *v != 102 || calls != 2 {
		t.Fatalf("after ttl: %v calls %d", *v, calls)
	}
	now = now.Add(2 * time.Second)
	if v := c.get(ctx, key, func(context.Context) (uint64, error) { calls++; return 0, errors.New("down") }); v != nil {
		t.Fatalf("failed fetch must be unknown, got %v", *v)
	}
	key.epoch++
	if v := c.get(ctx, key, fetch); v == nil || *v != 104 || calls != 4 {
		t.Fatalf("reconnection must invalidate cached verification: %v calls %d", v, calls)
	}
}
