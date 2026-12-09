package main

import (
	"context"
	"encoding/json"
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

// knownSchemaVersion is the newest migration this binary ships (db/migrations). A newer schema was written by a newer
// release: a binary that speaks the same protocol does not prove it can read it, so it is never served as ready.
const knownSchemaVersion = 4

// coverageViews are the indexer's per-view coverage keys (coverage_<view>, services/indexer/helper/KeyValueStore.py).
var coverageViews = []string{"acceptance", "backfill", "address_mapping"}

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
	// Capabilities is the indexer's history_capabilities JSON as stored ("" when the index has not reported it).
	Capabilities string
	// Views maps each coverage view the index reported to its gap ("" when the view is covered).
	Views map[string]string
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

	switch {
	case st.SchemaVersion < requiredSchemaVersion:
		fail("schema", "outdated")
	case st.SchemaVersion > knownSchemaVersion:
		fail("schema", "newer_than_supported")
	default:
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

	// What the index claims per view (G7.4). It never makes an index ready; a malformed or incomplete claim makes it
	// not ready even when index_incomplete_reason is empty.
	if st.Capabilities != "" {
		var caps map[string]any
		if err := json.Unmarshal([]byte(st.Capabilities), &caps); err != nil || caps == nil {
			fail("capabilities", "malformed")
		} else {
			r.Coverage["history_capabilities"] = caps
			if caps["accepted_transactions"] == "incomplete" || caps["address_history"] == "incomplete" {
				fail("capabilities", "incomplete")
			} else {
				r.Checks["capabilities"] = "ok"
			}
		}
	}
	if len(st.Views) > 0 {
		views := map[string]string{}
		for v, gap := range st.Views {
			if gap == "" {
				gap = "complete"
			}
			views[v] = gap
		}
		r.Coverage["views"] = views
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
	if st.SchemaVersion < requiredSchemaVersion || st.SchemaVersion > knownSchemaVersion {
		return st, nil // vars may not exist yet, or have a layout this binary does not know
	}
	rows, err := pool.Query(ctx, `SELECT key, value FROM vars
		WHERE key IN ('vspc_last_start_hash', 'history_start_hash', 'history_from_genesis', 'network_name',
		'index_incomplete_reason', 'history_capabilities') OR key LIKE 'coverage\_%'`)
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
		case "history_capabilities":
			st.Capabilities = v
		default:
			for _, view := range coverageViews {
				if k == "coverage_"+view {
					if st.Views == nil {
						st.Views = map[string]string{}
					}
					st.Views[view] = v
				}
			}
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
	mu    sync.Mutex
	ttl   time.Duration
	at    time.Time
	value *uint64
	key   daaCacheKey
	now   func() time.Time
}

func (c *daaCache) get(ctx context.Context, key daaCacheKey, fetch func(context.Context) (uint64, error)) *uint64 {
	c.mu.Lock()
	defer c.mu.Unlock()
	now := c.now()
	if c.key == key && !c.at.IsZero() && now.Sub(c.at) < c.ttl {
		return c.value
	}
	c.value, c.at, c.key = nil, now, key
	if v, err := fetch(ctx); err == nil {
		c.value = &v
	}
	return c.value
}
