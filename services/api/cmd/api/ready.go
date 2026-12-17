package main

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"strings"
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

// historyCapabilities is the indexer's explicit history_capabilities record (KeyValueStore.capabilities).
type historyCapabilities struct {
	HistoryStartHash        *string `json:"history_start_hash"`
	HistoryFromGenesis      bool    `json:"history_from_genesis"`
	AcceptedTransactions    string  `json:"accepted_transactions"`
	AddressHistory          string  `json:"address_history"`
	CurrentFunds            string  `json:"current_funds"`
	FullHistoryToCheckpoint bool    `json:"full_history_to_checkpoint"`
}

// The enum values KeyValueStore.capabilities writes; anything else is not a claim this binary understands.
var (
	historyRangeValues  = map[string]bool{"complete": true, "complete_in_range": true, "incomplete": true}
	currentFundsValues  = map[string]bool{"indexed": true, "unavailable": true}
	capabilityFieldKeys = []string{"history_start_hash", "history_from_genesis", "accepted_transactions",
		"address_history", "current_funds", "full_history_to_checkpoint"}
)

// parseCapabilities accepts exactly the indexer's schema: every field present with its type and enum, no other field.
func parseCapabilities(raw string) (historyCapabilities, error) {
	var c historyCapabilities
	var fields map[string]json.RawMessage
	if err := json.Unmarshal([]byte(raw), &fields); err != nil || fields == nil {
		return c, errors.New("not a JSON object")
	}
	if len(fields) != len(capabilityFieldKeys) {
		return c, errors.New("unexpected field set")
	}
	for _, k := range capabilityFieldKeys {
		v, ok := fields[k]
		if !ok || (k != "history_start_hash" && string(v) == "null") {
			return c, errors.New("missing field " + k)
		}
	}
	dec := json.NewDecoder(strings.NewReader(raw))
	dec.DisallowUnknownFields()
	if err := dec.Decode(&c); err != nil {
		return c, err
	}
	if !historyRangeValues[c.AcceptedTransactions] || !historyRangeValues[c.AddressHistory] ||
		!currentFundsValues[c.CurrentFunds] {
		return c, errors.New("unknown capability value")
	}
	return c, nil
}

func (c historyCapabilities) equal(o historyCapabilities) bool {
	deref := func(p *string) (string, bool) {
		if p == nil {
			return "", false
		}
		return *p, true
	}
	a, aok := deref(c.HistoryStartHash)
	b, bok := deref(o.HistoryStartHash)
	c.HistoryStartHash, o.HistoryStartHash = nil, nil
	return a == b && aok == bok && c == o
}

// expectedCapabilities is what the indexer derives (KeyValueStore.capabilities) from the stored identity and per-view
// gaps; a present record that differs from it contradicts the metadata it claims to summarize.
func expectedCapabilities(st indexState) historyCapabilities {
	var start *string
	if st.HistoryStart != "" {
		start = &st.HistoryStart
	}
	gap := func(v string) bool { return st.Views[v] != "" }
	accepted := gap("acceptance") || gap("backfill")
	inRange := "complete_in_range"
	if st.HistoryFromGenes {
		inRange = "complete"
	}
	c := historyCapabilities{HistoryStartHash: start, HistoryFromGenesis: st.HistoryFromGenes,
		AcceptedTransactions: inRange, AddressHistory: inRange, CurrentFunds: "unavailable",
		FullHistoryToCheckpoint: st.HistoryFromGenes && !accepted && !gap("address_mapping")}
	if accepted {
		c.AcceptedTransactions = "incomplete"
	}
	if accepted || gap("address_mapping") {
		c.AddressHistory = "incomplete"
	}
	if st.HistoryFromGenes && !accepted {
		c.CurrentFunds = "indexed"
	}
	return c
}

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

	// What the index claims per view (G7.4). It never makes an index ready; a present claim that is malformed, does
	// not follow the indexer's explicit schema, contradicts the stored identity or per-view coverage, or reports a gap
	// makes the index not ready even when index_incomplete_reason is empty. A completely absent record is a legacy
	// index (written before the claim existed) and is judged by the other checks alone, as before.
	if st.Capabilities != "" {
		caps, err := parseCapabilities(st.Capabilities)
		var shown map[string]any // the record as stored, shown only once it follows the schema
		if err == nil {
			err = json.Unmarshal([]byte(st.Capabilities), &shown)
		}
		switch {
		case err != nil:
			fail("capabilities", "malformed")
		case caps.AcceptedTransactions == "incomplete" || caps.AddressHistory == "incomplete":
			r.Coverage["history_capabilities"] = shown
			fail("capabilities", "incomplete")
		case !caps.equal(expectedCapabilities(st)):
			fail("capabilities", "inconsistent")
		default:
			r.Coverage["history_capabilities"] = shown
			r.Checks["capabilities"] = "ok"
		}
	}
	if len(st.Views) > 0 {
		views := map[string]string{}
		var gaps []string
		for _, v := range coverageViews {
			gap, ok := st.Views[v]
			if gap != "" {
				gaps = append(gaps, gap)
			}
			if !ok {
				continue
			}
			if gap == "" {
				gap = "complete"
			}
			views[v] = gap
		}
		r.Coverage["views"] = views
		// The indexer writes index_incomplete_reason as the comma-joined view gaps in the same transaction as each
		// view (KeyValueStore.set_coverage). A view gap missing from the aggregate is inconsistent metadata.
		if st.IncompleteReason != strings.Join(gaps, ",") {
			fail("coverage", "inconsistent")
		}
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

// getAtLeast is get, but a cached score below atLeast is observed again: the index cursor moved past it after it
// was cached. On a busy chain (10 bps) the cursor advances within the TTL, and a stale score would report
// node_behind_index although the node is not behind. A cached failure is still served for the TTL.
func (c *daaCache) getAtLeast(ctx context.Context, key daaCacheKey, atLeast uint64,
	fetch func(context.Context) (uint64, error)) *uint64 {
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
