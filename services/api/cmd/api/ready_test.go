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

func caps(raw string) func(*indexState) { return func(s *indexState) { s.Capabilities = raw } }

func capsReplace(old, new string) func(*indexState) {
	return caps(strings.Replace(completeCaps, old, new, 1))
}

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
		// A present record must follow the indexer's explicit schema (KeyValueStore.capabilities), fail closed.
		{"empty capabilities object", nil, caps(`{}`), genesis, u64(1100), "capabilities", "malformed"},
		{"null capabilities", nil, caps(`null`), genesis, u64(1100), "capabilities", "malformed"},
		{"capabilities array", nil, caps(`[]`), genesis, u64(1100), "capabilities", "malformed"},
		{"unknown accepted_transactions value", nil, capsReplace(`"accepted_transactions":"complete"`, `"accepted_transactions":"partial"`), genesis, u64(1100), "capabilities", "malformed"},
		{"unknown address_history value", nil, capsReplace(`"address_history":"complete"`, `"address_history":"COMPLETE"`), genesis, u64(1100), "capabilities", "malformed"},
		{"unknown current_funds value", nil, capsReplace(`"current_funds":"indexed"`, `"current_funds":"maybe"`), genesis, u64(1100), "capabilities", "malformed"},
		{"current_funds null", nil, capsReplace(`"current_funds":"indexed"`, `"current_funds":null`), genesis, u64(1100), "capabilities", "malformed"},
		{"enum with wrong type", nil, capsReplace(`"accepted_transactions":"complete"`, `"accepted_transactions":1`), genesis, u64(1100), "capabilities", "malformed"},
		{"bool as string", nil, capsReplace(`"full_history_to_checkpoint":true`, `"full_history_to_checkpoint":"true"`), genesis, u64(1100), "capabilities", "malformed"},
		{"start hash wrong type", nil, capsReplace(`"history_start_hash":"`+genesis+`"`, `"history_start_hash":7`), genesis, u64(1100), "capabilities", "malformed"},
		{"missing current_funds", nil, capsReplace(`"current_funds":"indexed",`, ``), genesis, u64(1100), "capabilities", "malformed"},
		{"unknown extra field", nil, capsReplace(`{`, `{"extra":"x",`), genesis, u64(1100), "capabilities", "malformed"},
		// Well-formed, but contradicting the stored identity or per-view coverage it summarizes.
		{"current funds unavailable on a complete genesis index", nil, capsReplace(`"current_funds":"indexed"`, `"current_funds":"unavailable"`), genesis, u64(1100), "capabilities", "inconsistent"},
		{"claim names another history start", nil, capsReplace(`"history_start_hash":"`+genesis+`"`, `"history_start_hash":"bb"`), genesis, u64(1100), "capabilities", "inconsistent"},
		{"claim says partial history", nil, capsReplace(`"history_from_genesis":true`, `"history_from_genesis":false`), genesis, u64(1100), "capabilities", "inconsistent"},
		{"complete claim over a view gap", nil, func(s *indexState) {
			s.Capabilities = completeCaps
			s.Views = map[string]string{"address_mapping": "address_mapping_behind"}
			s.IncompleteReason = "address_mapping_behind"
		}, genesis, u64(1100), "capabilities", "inconsistent"},
		// A nonempty per-view gap must appear in the aggregate index_incomplete_reason.
		{"view gap without the aggregate, legacy record", nil, func(s *indexState) {
			s.Views = map[string]string{"acceptance": "", "backfill": "", "address_mapping": "address_mapping_behind"}
		}, genesis, u64(1100), "coverage", "inconsistent"},
		{"view gap without the aggregate, with capabilities", nil, func(s *indexState) {
			s.Views = map[string]string{"address_mapping": "address_mapping_behind"}
			s.Capabilities = strings.NewReplacer(`"address_history":"complete"`, `"address_history":"incomplete"`,
				`"full_history_to_checkpoint":true`, `"full_history_to_checkpoint":false`).Replace(completeCaps)
		}, genesis, u64(1100), "coverage", "inconsistent"},
		{"aggregate without a view gap", nil, func(s *indexState) {
			s.Views = map[string]string{"acceptance": ""}
			s.IncompleteReason = "acceptance_rpc_unavailable"
		}, genesis, u64(1100), "coverage", "inconsistent"},
		{"view gaps with their aggregate", nil, func(s *indexState) {
			s.Views = map[string]string{"acceptance": "source_lagging", "backfill": "", "address_mapping": "address_mapping_behind"}
			s.IncompleteReason = "source_lagging,address_mapping_behind"
		}, genesis, u64(1100), "index_progress", "incomplete_history"},
		{"covered views and a consistent claim", nil, func(s *indexState) {
			s.Views = map[string]string{"acceptance": "", "backfill": "", "address_mapping": ""}
			s.Capabilities = completeCaps
		}, genesis, u64(1100), "", ""},
		{"absent legacy record", nil, func(s *indexState) { s.Capabilities, s.Views = "", nil }, genesis, u64(1100), "", ""},
		{"consistent partial-history claim is still not ready", nil, func(s *indexState) {
			s.HistoryFromGenes, s.HistoryStart = false, "aa"
			s.Capabilities = `{"accepted_transactions":"complete_in_range","address_history":"complete_in_range",` +
				`"current_funds":"unavailable","full_history_to_checkpoint":false,"history_from_genesis":false,"history_start_hash":"aa"}`
		}, genesis, u64(1100), "capabilities", "ok"},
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

// Regression (pilot at target_bps 10): the cursor moves past a node score cached moments ago. A cached score below
// the cursor is observed again instead of reporting node_behind_index; a node that really is behind still is.
func TestDAACache_RefreshesAScoreBelowTheCursor(t *testing.T) {
	now := time.Unix(0, 0)
	c := &daaCache{ttl: 2 * time.Second, now: func() time.Time { return now }}
	node := uint64(100)
	calls := 0
	fetch := func(context.Context) (uint64, error) { calls++; return node, nil }
	ctx := context.Background()
	key := daaCacheKey{network: "test-network", genesis: genesis, epoch: 1}
	if v := c.getAtLeast(ctx, key, 90, fetch); v == nil || *v != 100 || calls != 1 {
		t.Fatalf("first: %v calls %d", v, calls)
	}
	if v := c.getAtLeast(ctx, key, 100, fetch); *v != 100 || calls != 1 {
		t.Fatalf("a cached score at the cursor is served: %v calls %d", *v, calls)
	}
	node = 120 // the chain grew and the index applied a block at 110 within the TTL
	if v := c.getAtLeast(ctx, key, 110, fetch); *v != 120 || calls != 2 {
		t.Fatalf("a cached score below the cursor is observed again: %v calls %d", *v, calls)
	}
	st := indexState{SchemaVersion: requiredSchemaVersion, Cursor: "c", CursorStored: true, CursorDAAScore: 110,
		HistoryStart: genesis, HistoryFromGenes: true, NetworkName: "test-network"}
	if r, code := evaluateReadiness(nil, st, genesis, c.getAtLeast(ctx, key, 110, fetch), 600); code != 200 {
		t.Fatalf("not ready on a fresh score: %+v", r)
	}
	node = 105 // the API's node really is behind the index: refetched, still behind
	if v := c.getAtLeast(ctx, key, 130, fetch); *v != 105 || calls != 3 {
		t.Fatalf("refetch: %v calls %d", *v, calls)
	}
	st.CursorDAAScore = 130
	if r, _ := evaluateReadiness(nil, st, genesis, c.getAtLeast(ctx, key, 130, fetch), 600); r.Checks["freshness"] != "node_behind_index" {
		t.Fatalf("a node behind the index must stay not ready: %+v", r)
	}
	if calls != 4 { // each refetch is bounded by one call per request
		t.Fatalf("calls %d", calls)
	}
}

func TestDAACacheRefreshWhenCursorAdvances(t *testing.T) {
    now := time.Unix(100, 0)
    c := &daaCache{ttl: 2*time.Second, now: func() time.Time { return now }}
    key := daaCacheKey{network: "kaspa-devnet", genesis: genesis, epoch: 1}
    calls := 0
    fetch := func(context.Context) (uint64,error) { calls++; return uint64(100+calls), nil }
    if v := c.get(context.Background(), key, fetch); v == nil || *v != 101 { t.Fatal("initial cache") }
    if v := c.getAtLeast(context.Background(), key, 102, fetch); v == nil || *v != 102 || calls != 2 { t.Fatal("cursor advance did not refresh") }
    if v := c.getAtLeast(context.Background(), key, 102, fetch); v == nil || *v != 102 || calls != 2 { t.Fatal("current observation not reused") }
}

func TestDAACacheWaiterHonorsDeadline(t *testing.T) {
	c := &daaCache{ttl: 2 * time.Second, now: time.Now}
	key := daaCacheKey{network: "kaspa-devnet", genesis: genesis, epoch: 1}
	entered := make(chan struct{})
	release := make(chan struct{})
	defer func() {
		select {
		case <-release:
		default:
			close(release)
		}
	}()
	owner := make(chan *uint64, 1)
	go func() {
		owner <- c.get(context.Background(), key, func(context.Context) (uint64, error) {
			close(entered)
			<-release
			return 100, nil
		})
	}()
	select {
	case <-entered:
	case <-time.After(2 * time.Second):
		t.Fatal("refresh did not start")
	}
	ctx, cancel := context.WithTimeout(context.Background(), 25*time.Millisecond)
	defer cancel()
	waiter := make(chan *uint64, 1)
	go func() {
		waiter <- c.get(ctx, key, func(context.Context) (uint64, error) {
			return 999, nil
		})
	}()
	select {
	case v := <-waiter:
		if v != nil || ctx.Err() == nil {
			t.Fatalf("canceled waiter must return unknown: %v (%v)", v, ctx.Err())
		}
	case <-time.After(2 * time.Second):
		t.Fatal("waiter exceeded its deadline behind a concurrent refresh")
	}
	close(release)
	select {
	case v := <-owner:
		if v == nil || *v != 100 {
			t.Fatalf("owner refresh was affected: %v", v)
		}
	case <-time.After(2 * time.Second):
		t.Fatal("owner refresh did not finish")
	}
	if v := c.get(context.Background(), key, func(context.Context) (uint64, error) {
		t.Error("canceled waiter must not invalidate the cached observation")
		return 999, nil
	}); v == nil || *v != 100 {
		t.Fatalf("cached observation changed: %v", v)
	}
}
