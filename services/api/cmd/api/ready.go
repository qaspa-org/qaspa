package main

import (
	"context"
	"errors"
	"net/http"
	"sync"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
	"github.com/jackc/pgx/v5/pgxpool"
)

// requiredSchemaVersion is the migration the indexer writes against (services/indexer/dbsession.py).
const requiredSchemaVersion = 3

// indexState is what the database says about the indexed view.
type indexState struct {
	SchemaVersion    int64
	Cursor           string // last applied chain block (vars.vspc_last_start_hash)
	CursorStored     bool
	CursorDAAScore   uint64
	HistoryStart     string
	HistoryFromGenes bool
	NetworkName      string
	IncompleteReason string
}

// readiness is the /ready body. Ready means the indexed view can be served as current for the expected chain; a
// live process, an open database connection or a synced node alone is not enough.
type readiness struct {
	Status   string            `json:"status"` // ready | not_ready
	Checks   map[string]string `json:"checks"`
	Coverage map[string]any    `json:"coverage"`
}

// evaluateReadiness is pure: every input is a fact gathered by the caller.
// On a configured chain, nodeDAA is supplied only after the API node's identity has been verified.
// On an unconfigured legacy network it is only a freshness observation, never proof of readiness.
func evaluateReadiness(dbErr error, st indexState, expectedGenesis string, nodeDAA *uint64, maxLag uint64) (readiness, int) {
	r := readiness{Status: "ready", Checks: map[string]string{}, Coverage: map[string]any{}}
	fail := func(check, state string) {
		r.Checks[check] = state
		r.Status = "not_ready"
	}

	if dbErr != nil {
		fail("database", "unavailable")
		return r, http.StatusServiceUnavailable
	}
	r.Checks["database"] = "ok"

	if st.SchemaVersion < requiredSchemaVersion {
		fail("schema", "outdated")
	} else {
		r.Checks["schema"] = "ok"
	}

	switch {
	case st.IncompleteReason != "":
		fail("index_progress", "incomplete_history")
	case st.Cursor == "":
		fail("index_progress", "not_started")
	case !st.CursorStored:
		fail("index_progress", "cursor_block_missing")
	default:
		r.Checks["index_progress"] = "ok"
	}

	// Identity: the index is bound to a chain through its history start. Only a start at genesis can be compared
	// with the expected genesis; anything else cannot prove the chain.
	switch {
	case expectedGenesis == "":
		fail("chain", "unconfigured")
	case st.HistoryStart == "" || st.NetworkName == "":
		fail("chain", "unknown")
	case !st.HistoryFromGenes:
		fail("chain", "unverified")
	case st.HistoryStart != expectedGenesis:
		fail("chain", "wrong_chain")
	default:
		r.Checks["chain"] = "ok"
	}

	switch {
	case expectedGenesis == "":
		fail("node_chain", "unconfigured")
	case nodeDAA == nil:
		fail("node_chain", "unverified")
	default:
		r.Checks["node_chain"] = "ok"
	}

	switch {
	case nodeDAA == nil:
		fail("freshness", "unknown")
	case st.Cursor == "" || !st.CursorStored:
		fail("freshness", "unknown")
	case *nodeDAA < st.CursorDAAScore:
		fail("freshness", "node_behind_index")
	case *nodeDAA > st.CursorDAAScore && *nodeDAA-st.CursorDAAScore > maxLag:
		fail("freshness", "stale")
	default:
		r.Checks["freshness"] = "ok"
	}

	r.Coverage["history_start_hash"] = st.HistoryStart
	r.Coverage["history_from_genesis"] = st.HistoryFromGenes
	r.Coverage["network_name"] = st.NetworkName
	if st.IncompleteReason != "" {
		r.Coverage["incomplete_reason"] = st.IncompleteReason
	}
	r.Coverage["cursor"] = st.Cursor
	if st.CursorStored {
		r.Coverage["cursor_daa_score"] = st.CursorDAAScore
	}
	if nodeDAA != nil {
		r.Coverage["node_virtual_daa_score"] = *nodeDAA
	}

	if r.Status != "ready" {
		return r, http.StatusServiceUnavailable
	}
	return r, http.StatusOK
}

// loadIndexState reads the facts evaluateReadiness needs. A missing table reads as "not there", not as an error.
func loadIndexState(ctx context.Context, pool *pgxpool.Pool) (indexState, error) {
	var st indexState
	if err := pool.QueryRow(ctx,
		`SELECT COALESCE(max(version_id), 0) FROM goose_db_version WHERE is_applied`).Scan(&st.SchemaVersion); err != nil {
		if isUndefinedTable(err) {
			return st, nil
		}
		return st, err
	}
	if st.SchemaVersion < requiredSchemaVersion {
		return st, nil // vars may not exist yet
	}
	rows, err := pool.Query(ctx, `SELECT key, value FROM vars
		WHERE key IN ('vspc_last_start_hash', 'history_start_hash', 'history_from_genesis', 'network_name', 'index_incomplete_reason')`)
	if err != nil {
		return st, err
	}
	defer rows.Close()
	for rows.Next() {
		var k, v string
		if err := rows.Scan(&k, &v); err != nil {
			return st, err
		}
		switch k {
		case "vspc_last_start_hash":
			st.Cursor = v
		case "history_start_hash":
			st.HistoryStart = v
		case "history_from_genesis":
			st.HistoryFromGenes = v == "true"
		case "network_name":
			st.NetworkName = v
		case "index_incomplete_reason":
			st.IncompleteReason = v
		}
	}
	if err := rows.Err(); err != nil {
		return st, err
	}
	if st.Cursor != "" {
		var daa int64
		err := pool.QueryRow(ctx, `SELECT daa_score FROM blocks WHERE hash = $1`, st.Cursor).Scan(&daa)
		switch {
		case errors.Is(err, pgx.ErrNoRows):
		case err != nil:
			return st, err
		case daa >= 0:
			st.CursorStored, st.CursorDAAScore = true, uint64(daa)
		}
	}
	return st, nil
}

func isUndefinedTable(err error) bool {
	var pgErr *pgconn.PgError
	return errors.As(err, &pgErr) && pgErr.Code == "42P01"
}

// Cache only for the same expected chain and live RPC connection epoch.
type daaCacheKey struct {
	network, genesis string
	epoch            uint64
}

// daaCache bounds readiness RPC traffic. A failed fetch is cached too (as unknown).
type daaCache struct {
	init  sync.Once
	gate  chan struct{}
	ttl   time.Duration
	at    time.Time
	value *uint64
	key   daaCacheKey
	now   func() time.Time
}

func (c *daaCache) get(ctx context.Context, key daaCacheKey, fetch func(context.Context) (uint64, error)) *uint64 {
	return c.getAtLeast(ctx, key, 0, fetch)
}

func (c *daaCache) getAtLeast(ctx context.Context, key daaCacheKey, atLeast uint64, fetch func(context.Context) (uint64, error)) *uint64 {
	c.init.Do(func() { c.gate = make(chan struct{}, 1) })
	select {
	case c.gate <- struct{}{}:
		defer func() { <-c.gate }()
	case <-ctx.Done():
		return nil
	}
	if ctx.Err() != nil {
		return nil
	}
	now := c.now()
	if c.key == key && !c.at.IsZero() && now.Sub(c.at) < c.ttl && (c.value == nil || *c.value >= atLeast) {
		return c.value
	}
	c.value, c.at, c.key = nil, now, key
	if v, err := fetch(ctx); err == nil {
		c.value = &v
	}
	return c.value
}
