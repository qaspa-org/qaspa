package main

import (
	"context"
	"errors"
	"net/http"
	"regexp"
	"strconv"
	"sync"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"
	"go.uber.org/zap"

	sqlcdb "github.com/qaspa-org/qaspa/services/api/internal/db/sqlc"
	"github.com/qaspa-org/qaspa/services/api/internal/platform/httpserver"
)

const (
	landingWindow = 64
	landingParentLimit = 64
	landingRefresh = 3 * time.Second
	landingCountRefresh = 30 * time.Second
)

var dagHashPattern = regexp.MustCompile("^[a-f0-9]{64}$")

func validDAGHash(hash string) bool { return dagHashPattern.MatchString(hash) }

type landingBlock struct {
	Hash string `json:"hash"`
	DAAScore string `json:"daaScore"`
	TimestampMS string `json:"timestampMs"`
	Parents []string `json:"parents"`
}

type landingSnapshot struct {
	Network string `json:"network"`
	Genesis string `json:"genesis"`
	ObservedAt time.Time `json:"observedAt"`
	IndexedBlocks string `json:"indexedBlocks"`
	CountObservedAt time.Time `json:"countObservedAt"`
	Blocks []landingBlock `json:"blocks"`
}

// A snapshot is replaced in full, never assembled from partial streaming updates.
// The separate sampled count is deliberately not a lifetime block-production claim.
type landingLoader func(context.Context, *landingSnapshot) (*landingSnapshot, error)
type landingCache struct {
	mu sync.Mutex
	next time.Time
	last *landingSnapshot
	failed bool
	load landingLoader
	now func() time.Time
}

func (c *landingCache) get() (*landingSnapshot, bool) {
	c.mu.Lock()
	defer c.mu.Unlock()
	if c.now().Before(c.next) {
		return c.last, !c.failed && c.last != nil
	}
	// One bounded shared refresh, independent of any individual visitor's cancellation.
	ctx, cancel := context.WithTimeout(context.Background(), 6*time.Second)
	defer cancel()
	snapshot, err := c.load(ctx, c.last)
	c.failed = err != nil || snapshot == nil
	if c.failed {
		// Never serve an old success as current. Drop prior count after a failed observation.
		c.last = nil
	} else {
		c.last = snapshot
	}
	c.next = c.now().Add(landingRefresh)
	return c.last, !c.failed
}

type readinessProbe func(context.Context) (readiness, int)

func newLandingDAGHandler(pool *pgxpool.Pool, genesis string, ready readinessProbe, logger *zap.Logger) http.HandlerFunc {
	cache := &landingCache{now: time.Now, load: func(ctx context.Context, previous *landingSnapshot) (*landingSnapshot, error) {
		if observation, status := ready(ctx); status != http.StatusOK || observation.Coverage["network_name"] != "kaspa-devnet" {
			return nil, errors.New("index not ready")
		}
		snapshot, err := readLandingSnapshot(ctx, pool, genesis, previous, time.Now().UTC())
		if err != nil {
			logger.Warn("landing snapshot unavailable", zap.Error(err))
			return nil, err
		}
		if observation, status := ready(ctx); status != http.StatusOK || observation.Coverage["network_name"] != "kaspa-devnet" {
			return nil, errors.New("index no longer ready")
		}
		return snapshot, nil
	}}
	return func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Cache-Control", "no-store")
		snapshot, ok := cache.get()
		if !ok {
			httpserver.JSON(w, http.StatusServiceUnavailable, map[string]string{"status":"unavailable"})
			return
		}
		httpserver.JSON(w, http.StatusOK, snapshot)
	}
}

// This narrow projection intentionally avoids the legacy full-block DTO, which
// flattens parent levels. The indexer stores level zero first and deduplicates.
func readLandingSnapshot(ctx context.Context, pool *pgxpool.Pool, genesis string, previous *landingSnapshot, now time.Time) (*landingSnapshot, error) {
	tx, err := pool.BeginTx(ctx, pgx.TxOptions{IsoLevel: pgx.RepeatableRead, AccessMode: pgx.ReadOnly})
	if err != nil { return nil, err }
	defer tx.Rollback(ctx)
	var identityOK bool
	if err := tx.QueryRow(ctx, `SELECT
		EXISTS (SELECT 1 FROM vars WHERE key='history_start_hash' AND value=$1)
		AND EXISTS (SELECT 1 FROM vars WHERE key='history_from_genesis' AND value='true')
		AND EXISTS (SELECT 1 FROM vars WHERE key='network_name' AND value='kaspa-devnet')
		AND NOT EXISTS (SELECT 1 FROM vars WHERE key='index_incomplete_reason' AND value <> '')`, genesis).Scan(&identityOK); err != nil { return nil, err }
	if !identityOK { return nil, errors.New("index identity changed") }
	rows, err := tx.Query(ctx, `WITH recent AS (
		SELECT hash, daa_score, timestamp FROM blocks
		ORDER BY daa_score DESC, hash DESC LIMIT $1
	)
	SELECT r.hash, r.daa_score::text, r.timestamp::text,
		ARRAY(SELECT bp.parent_hash::text FROM block_parents bp
		      WHERE bp.block_hash=r.hash AND bp.parent_level=0
		      ORDER BY bp.parent_hash LIMIT $2)
	FROM recent r ORDER BY r.daa_score DESC, r.hash DESC`, landingWindow, landingParentLimit+1)
	if err != nil { return nil, err }
	blocks := make([]landingBlock, 0, landingWindow)
	for rows.Next() {
		var b landingBlock
		if err := rows.Scan(&b.Hash, &b.DAAScore, &b.TimestampMS, &b.Parents); err != nil { rows.Close(); return nil, err }
		if b.Parents == nil { b.Parents = []string{} }
		if !validDAGHash(b.Hash) || len(b.Parents) > landingParentLimit || (b.Hash != genesis && len(b.Parents) == 0) {
			rows.Close(); return nil, errors.New("incomplete indexed block parents")
		}
		for _, p := range b.Parents {
			if !validDAGHash(p) || p == b.Hash { rows.Close(); return nil, errors.New("invalid indexed parent") }
		}
		if _, err := strconv.ParseUint(b.DAAScore, 10, 64); err != nil { rows.Close(); return nil, err }
		if _, err := strconv.ParseUint(b.TimestampMS, 10, 64); err != nil { rows.Close(); return nil, err }
		blocks = append(blocks, b)
	}
	rows.Close()
	if err := rows.Err(); err != nil { return nil, err }
	if len(blocks) == 0 { return nil, errors.New("empty index") }
	snapshot := &landingSnapshot{Network:"qaspa-devnet", Genesis:genesis, ObservedAt:now, Blocks:blocks}
	// Invalidate sampled count on obvious rollback/reset or identity change.
	// The count has its own observation time, so it is never asserted to be atomic with a later window.
	if previous != nil && len(previous.Blocks) > 0 && previous.Genesis == genesis &&
		now.Sub(previous.CountObservedAt) < landingCountRefresh {
		oldScore, _ := strconv.ParseUint(previous.Blocks[0].DAAScore, 10, 64)
		newScore, _ := strconv.ParseUint(blocks[0].DAAScore, 10, 64)
		oldCount, _ := strconv.ParseUint(previous.IndexedBlocks, 10, 64)
		if newScore >= oldScore && oldCount >= uint64(len(blocks)) {
			var oldTipExists bool
			if err := tx.QueryRow(ctx, "SELECT EXISTS (SELECT 1 FROM blocks WHERE hash=$1)", previous.Blocks[0].Hash).Scan(&oldTipExists); err != nil { return nil, err }
			if oldTipExists {
				snapshot.IndexedBlocks = previous.IndexedBlocks
				snapshot.CountObservedAt = previous.CountObservedAt
			}
		}
	}
	if snapshot.IndexedBlocks == "" {
		count, err := sqlcdb.New(tx).GetBlockCount(ctx)
		if err != nil { return nil, err }
		if count < int64(len(blocks)) { return nil, errors.New("inconsistent index count") }
		snapshot.IndexedBlocks = strconv.FormatInt(count, 10)
		snapshot.CountObservedAt = now
	}
	if err := tx.Commit(ctx); err != nil { return nil, err }
	return snapshot, nil
}
