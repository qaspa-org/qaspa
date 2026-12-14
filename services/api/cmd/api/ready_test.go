package main

import (
	"context"
	"errors"
	"net/http"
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
	if st != want {
		t.Fatalf("got %+v want %+v", st, want)
	}
	if r, code := evaluateReadiness(nil, st, genesis, u64(50), 600); code != http.StatusOK {
		t.Fatalf("want ready: %+v", r)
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
