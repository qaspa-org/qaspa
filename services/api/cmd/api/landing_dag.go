package main

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"regexp"
	"reflect"
	"strconv"
	"strings"
	"sync"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgxpool"
	"go.uber.org/zap"

	"github.com/qaspa-org/qaspa/services/api/internal/db/blockcount"
	"github.com/qaspa-org/qaspa/services/api/internal/db/supply"
	"github.com/qaspa-org/qaspa/services/api/internal/platform/httpserver"
)

const (
	landingWindow = 64
	landingParentLimit = 64
	landingRefresh = 200 * time.Millisecond
	landingCountRefresh = 3 * time.Second
	landingMetricsRefresh = 5 * time.Second
	landingSupplyRetry = time.Second
	landingSupplyKept = 30 * time.Second
)

var dagHashPattern = regexp.MustCompile("^[a-f0-9]{64}$")

func validDAGHash(hash string) bool { return dagHashPattern.MatchString(hash) }

type landingBlock struct {
	Hash string `json:"hash"`
	DAAScore string `json:"daaScore"`
	TimestampMS string `json:"timestampMs"`
	Parents []string `json:"parents"`
}

type landingTransaction struct {
    ID string `json:"id"`
    Kind string `json:"kind"`
    OutputTotalSompi *string `json:"outputTotalSompi"`
    Accepted bool `json:"accepted"`
    TimestampMS string `json:"timestampMs"`
}

type landingSnapshot struct {
	Network string `json:"network"`
	Genesis string `json:"genesis"`
	ObservedAt time.Time `json:"observedAt"`
	IndexedBlocks string `json:"indexedBlocks"`
	CountObservedAt time.Time `json:"countObservedAt"`
	Blocks []landingBlock `json:"blocks"`
	Transactions []landingTransaction `json:"transactions"`
	IndexedBPS *float64 `json:"indexedBps,omitempty"`
	HashrateHPS *string `json:"hashrateHps,omitempty"`
	IndexedSupplySompi *string `json:"indexedSupplySompi,omitempty"`
	SupplyCheckpoint string `json:"supplyCheckpoint,omitempty"`
	MetricsObservedAt *time.Time `json:"metricsObservedAt,omitempty"`
	SupplyObservedAt *time.Time `json:"supplyObservedAt,omitempty"`
	supplyTriedAt time.Time
	paymentsTriedAt time.Time
	recentPayments []landingTransaction
}

// A snapshot is replaced in full, never assembled from partial streaming updates.
// The separate sampled count is deliberately not a lifetime block-production claim.
type landingLoader func(context.Context, *landingSnapshot) (*landingSnapshot, error)
type landingCache struct {
	mu sync.Mutex
	epoch func() uint64
	cachedEpoch uint64
	next time.Time
	last *landingSnapshot
	failed bool
	load landingLoader
	now func() time.Time
}

func (c *landingCache) get() (*landingSnapshot, bool) {
	c.mu.Lock()
	defer c.mu.Unlock()
	var connection uint64
	if c.epoch != nil {
		connection = c.epoch()
		if connection != c.cachedEpoch || connection == 0 {
			c.last = nil
			c.next = time.Time{}
			c.cachedEpoch = connection
		}
		if connection == 0 { return nil, false }
	}
	if c.now().Before(c.next) {
		return c.last, !c.failed && c.last != nil
	}
	// One bounded shared refresh, independent of any individual visitor's cancellation.
	ctx, cancel := context.WithTimeout(context.Background(), 6*time.Second)
	defer cancel()
	snapshot, err := c.load(ctx, c.last)
	c.failed = err != nil || snapshot == nil || (c.epoch != nil && c.epoch() != connection)
	if c.failed {
		// Never serve an old success as current. Drop prior count after a failed observation.
		c.last = nil
	} else {
		c.last = snapshot
	}
	interval := landingRefresh
	if c.failed { interval = time.Second }
	c.next = c.now().Add(interval)
	return c.last, !c.failed
}

type readinessProbe func(context.Context) (readiness, int)

// landingMetricReader samples a node metric after verifying that the node serves `network`, the network the index is
// bound to.
type landingMetricReader func(ctx context.Context, network string) (uint64, error)

// boundNetwork is the node network name the index is bound to (vars.network_name, verified by the indexer against
// the node and its trusted profile). The landing projection follows that binding rather than a pinned profile.
func boundNetwork(observation readiness) string {
	network, _ := observation.Coverage["network_name"].(string)
	return network
}

func verifiedFunds(observation readiness) bool {
	caps, ok := observation.Coverage["history_capabilities"].(map[string]any)
	return observation.Checks["capabilities"] == "ok" && ok && caps["current_funds"] == "indexed"
}

// A rate is a sampled index throughput, not a protocol target or a socket event count.
func sampledBPS(previous, next uint64, elapsed time.Duration) *float64 {
	if next < previous || elapsed < landingCountRefresh || elapsed > 2*time.Minute { return nil }
	value := float64(next-previous)/elapsed.Seconds()
	return &value
}

// indexedRate smooths batch commits without treating unseen node blocks as indexed.
// It is owned by the landing cache's mutex and reset on source/coverage changes.
type indexedRateSample struct { at time.Time; count uint64 }
type indexedRate struct { epoch uint64; samples []indexedRateSample }
func (r *indexedRate) reset() { r.epoch = 0; r.samples = nil }
func (r *indexedRate) observe(epoch uint64, count uint64, at time.Time) *float64 {
    if epoch == 0 || at.IsZero() { r.reset(); return nil }
    if r.epoch != epoch { r.reset(); r.epoch = epoch }
    if len(r.samples) > 0 {
        last := r.samples[len(r.samples)-1]
        if count < last.count || at.Before(last.at) || at.Sub(last.at) > 2*time.Minute {
            r.reset(); r.epoch = epoch
        } else if at.Equal(last.at) {
            return r.value()
        }
    }
    r.samples = append(r.samples, indexedRateSample{at:at, count:count})
    for len(r.samples) > 1 && at.Sub(r.samples[1].at) >= 15*time.Second { r.samples = r.samples[1:] }
    if len(r.samples) > 16 { r.samples = r.samples[len(r.samples)-16:] }
    return r.value()
}
func (r *indexedRate) value() *float64 {
    if len(r.samples) < 2 { return nil }
    first, last := r.samples[0], r.samples[len(r.samples)-1]
    elapsed := last.at.Sub(first.at)
    if elapsed < 12*time.Second || elapsed > 2*time.Minute || last.count < first.count { return nil }
    rate := float64(last.count-first.count) / elapsed.Seconds()
    return &rate
}

func metricBudgetAvailable(ctx context.Context) bool {
	deadline, ok := ctx.Deadline()
	return !ok || time.Until(deadline) > 2500*time.Millisecond
}

// refreshMetrics takes the hashrate and the supply from the previous snapshot or
// reads them again. Each has its own time: an old supply never makes the hashrate
// look old or be read more often, and the other way round. The readers return nil
// when there is no value.
func refreshMetrics(snapshot, previous *landingSnapshot, readHashrate func() *string, readSupply func() (*string, string)) {
	now := snapshot.ObservedAt
	if previous != nil && previous.MetricsObservedAt != nil && now.Sub(*previous.MetricsObservedAt) < landingMetricsRefresh {
		snapshot.HashrateHPS, snapshot.MetricsObservedAt = previous.HashrateHPS, previous.MetricsObservedAt
	} else {
		// Observation start, never a fabricated timestamp for an old result.
		snapshot.HashrateHPS, snapshot.MetricsObservedAt = readHashrate(), &now
	}

	keep := previous != nil && previous.SupplyObservedAt != nil && now.Sub(*previous.SupplyObservedAt) <= landingSupplyKept
	if keep {
		snapshot.IndexedSupplySompi, snapshot.SupplyCheckpoint = previous.IndexedSupplySompi, previous.SupplyCheckpoint
		snapshot.SupplyObservedAt = previous.SupplyObservedAt
	}
	if previous != nil {
		snapshot.supplyTriedAt = previous.supplyTriedAt
	}
	if keep && now.Sub(*previous.SupplyObservedAt) < landingMetricsRefresh || now.Sub(snapshot.supplyTriedAt) < landingSupplyRetry {
		return
	}
	// The index often applies the next blocks between the readiness check and
	// this read, which then fails: the last supply stays, and the next try is soon.
	snapshot.supplyTriedAt = now
	if amount, checkpoint := readSupply(); amount != nil {
		snapshot.IndexedSupplySompi, snapshot.SupplyCheckpoint, snapshot.SupplyObservedAt = amount, checkpoint, &now
	}
}

func newLandingDAGHandler(pool *pgxpool.Pool, genesis string, ready readinessProbe, epoch func() uint64, hashrate landingMetricReader, logger *zap.Logger) http.HandlerFunc {
	var rate indexedRate
	cache := &landingCache{now: time.Now, epoch: epoch, load: func(ctx context.Context, previous *landingSnapshot) (*landingSnapshot, error) {
		connection := epoch()
		observation, status := ready(ctx)
		network := boundNetwork(observation)
		if status != http.StatusOK || network == "" || connection == 0 || epoch() != connection {
			return nil, errors.New("index not ready")
		}
		snapshot, err := readLandingSnapshot(ctx, pool, genesis, network, previous, time.Now().UTC())
		if err != nil {
			logger.Warn("landing snapshot unavailable", zap.Error(err))
			return nil, err
		}
		refreshLandingPayments(ctx, pool, snapshot, previous)
		// Sample monetary and node metrics independently of the faster block count.
		// Reserve time for the final identity/readiness check; optional metrics
		// must not consume the entire graph request budget.
		refreshMetrics(snapshot, previous, func() *string {
			if hashrate == nil || !metricBudgetAvailable(ctx) { return nil }
			metricCtx, cancel := context.WithTimeout(ctx, 750*time.Millisecond)
			defer cancel()
			rate, err := hashrate(metricCtx, network)
			if err != nil { return nil }
			value := strconv.FormatUint(rate, 10)
			return &value
		}, func() (*string, string) {
			if !verifiedFunds(observation) || !metricBudgetAvailable(ctx) { return nil, "" }
			metricCtx, cancel := context.WithTimeout(ctx, 750*time.Millisecond)
			defer cancel()
			cursor, _ := observation.Coverage["cursor"].(string)
			amount, err := readVerifiedLandingSupply(metricCtx, pool, genesis, observation)
			if err != nil { return nil, "" }
			value := strconv.FormatUint(amount, 10)
			return &value, cursor
		})
		after, status := ready(ctx)
		if status != http.StatusOK || boundNetwork(after) != network || epoch() != connection {
			return nil, errors.New("index no longer ready")
		}
		// The amount is sampled atomically at its reported checkpoint. A later
		// checkpoint does not invalidate the historical sample, but loss of
		// validated coverage does.
		if !verifiedFunds(after) || !verifiedFunds(observation) {
			snapshot.IndexedSupplySompi = nil
			snapshot.SupplyCheckpoint = ""
			snapshot.SupplyObservedAt = nil
		}
        if previous == nil { rate.reset() }
        count, err := strconv.ParseUint(snapshot.IndexedBlocks, 10, 64)
        if err != nil { rate.reset(); return nil, err }
        snapshot.IndexedBPS = rate.observe(connection, count, snapshot.CountObservedAt)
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
// Keep a few indexed payments in the same activity feed across bursts of mining rewards.
// The time window and the accepted block-time index bound the lookup independently of the rate of mining rewards.
func refreshLandingPayments(ctx context.Context, pool *pgxpool.Pool, snapshot, previous *landingSnapshot) {
	now := snapshot.ObservedAt
	if previous != nil && previous.Genesis == snapshot.Genesis && previous.Network == snapshot.Network {
		snapshot.paymentsTriedAt = previous.paymentsTriedAt
		if now.Sub(previous.paymentsTriedAt) <= 30*time.Second {
			snapshot.recentPayments = previous.recentPayments
		}
	}
	if now.Sub(snapshot.paymentsTriedAt) >= 10*time.Second && metricBudgetAvailable(ctx) {
		snapshot.paymentsTriedAt = now
		snapshot.recentPayments = nil
		queryCtx, cancel := context.WithTimeout(ctx, 300*time.Millisecond)
		defer cancel()
		rows, err := pool.Query(queryCtx, `
			SELECT t.transaction_id, t.block_time::text,
				(SELECT CASE WHEN min(amount) >= 0 THEN sum(amount)::text ELSE NULL END
				 FROM tx_outputs WHERE tx_outputs.transaction_id = t.transaction_id)
			FROM transactions t
			WHERE t.is_accepted = TRUE AND t.block_time >= $1
				AND t.subnetwork_id <> '0100000000000000000000000000000000000000'
			ORDER BY t.block_time DESC, t.transaction_id DESC LIMIT 2`, now.Add(-20*time.Minute).UnixMilli())
		if err == nil {
			defer rows.Close()
			var payments []landingTransaction
			for rows.Next() {
				payment := landingTransaction{Kind: "transaction", Accepted: true}
				if err := rows.Scan(&payment.ID, &payment.TimestampMS, &payment.OutputTotalSompi); err != nil {
					break
				}
				if !validDAGHash(payment.ID) {
					continue
				}
				payments = append(payments, payment)
			}
			if rows.Err() == nil {
				snapshot.recentPayments = payments
			}
		}
	}
	snapshot.Transactions = withLandingPayments(snapshot.Transactions, snapshot.recentPayments)
}

func withLandingPayments(rows, payments []landingTransaction) []landingTransaction {
	if len(payments) == 0 {
		return rows
	}
	activity := make([]landingTransaction, 0, 8)
	seen := make(map[string]bool, 8)
	for _, list := range [][]landingTransaction{payments, rows} {
		for _, row := range list {
			if !seen[row.ID] {
				seen[row.ID] = true
				activity = append(activity, row)
				if len(activity) == 8 {
					return activity
				}
			}
		}
	}
	return activity
}

func readLandingSnapshot(ctx context.Context, pool *pgxpool.Pool, genesis, network string, previous *landingSnapshot, now time.Time) (*landingSnapshot, error) {
	tx, err := pool.BeginTx(ctx, pgx.TxOptions{IsoLevel: pgx.RepeatableRead, AccessMode: pgx.ReadOnly})
	if err != nil { return nil, err }
	defer tx.Rollback(ctx)
	var identityOK bool
	if err := tx.QueryRow(ctx, `SELECT
		EXISTS (SELECT 1 FROM vars WHERE key='history_start_hash' AND value=$1)
		AND EXISTS (SELECT 1 FROM vars WHERE key='history_from_genesis' AND value='true')
		AND EXISTS (SELECT 1 FROM vars WHERE key='network_name' AND value=$2)
		AND NOT EXISTS (SELECT 1 FROM vars WHERE key='index_incomplete_reason' AND value <> '')`, genesis, network).Scan(&identityOK); err != nil { return nil, err }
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
	snapshot := &landingSnapshot{Network:"qaspa-" + strings.TrimPrefix(network, "kaspa-"), Genesis:genesis, ObservedAt:now, Blocks:blocks}
	// Reuse the count only while its sampled chain remains continuous.
	continuous := false
	var oldCount uint64
	if previous != nil && len(previous.Blocks) > 0 && previous.Genesis == genesis {
		oldScore, _ := strconv.ParseUint(previous.Blocks[0].DAAScore, 10, 64)
		newScore, _ := strconv.ParseUint(blocks[0].DAAScore, 10, 64)
		oldCount, _ = strconv.ParseUint(previous.IndexedBlocks, 10, 64)
		if newScore >= oldScore && oldCount >= uint64(len(blocks)) {
			if err := tx.QueryRow(ctx, "SELECT EXISTS (SELECT 1 FROM blocks WHERE hash=$1)", previous.Blocks[0].Hash).Scan(&continuous); err != nil { return nil, err }
		}
		if continuous && now.Sub(previous.CountObservedAt) < landingCountRefresh {
			snapshot.IndexedBlocks = previous.IndexedBlocks
			snapshot.CountObservedAt = previous.CountObservedAt
			snapshot.IndexedBPS = previous.IndexedBPS
		}
	}
	if snapshot.IndexedBlocks == "" {
		count, err := blockcount.Read(ctx, tx)
		if err != nil { return nil, err }
		if count < int64(len(blocks)) { return nil, errors.New("inconsistent index count") }
		snapshot.IndexedBlocks = strconv.FormatInt(count, 10)
		snapshot.CountObservedAt = now
		if continuous { snapshot.IndexedBPS = sampledBPS(oldCount, uint64(count), now.Sub(previous.CountObservedAt)) }
	}
	// Read bounded recent transaction appearances in the same index snapshot.
	// Distinct IDs preserve one row per transaction even when several blocks include it.
	const transactionBlockWindow = 8
	blockHashes := make([]string, 0, transactionBlockWindow)
	for i, block := range blocks { if i == transactionBlockWindow { break }; blockHashes = append(blockHashes, block.Hash) }
	txRows, err := tx.Query(ctx, `WITH recent_ids AS (
        SELECT tb.transaction_id, max(b.timestamp) AS observed_time
        FROM transaction_blocks tb JOIN blocks b ON b.hash=tb.block_hash
        WHERE tb.block_hash=ANY($1::text[])
        GROUP BY tb.transaction_id
        ORDER BY observed_time DESC, tb.transaction_id DESC LIMIT 8
    )
    SELECT t.transaction_id,
           CASE WHEN t.subnetwork_id='0100000000000000000000000000000000000000' THEN 'mining_reward' ELSE 'transaction' END,
           (SELECT CASE WHEN min(amount)>=0 THEN sum(amount)::text ELSE NULL END FROM tx_outputs WHERE transaction_id=t.transaction_id),
           t.is_accepted, r.observed_time::text
    FROM recent_ids r JOIN transactions t USING(transaction_id)
    ORDER BY r.observed_time DESC, r.transaction_id DESC`, blockHashes)
	if err != nil { return nil, err }
	snapshot.Transactions = make([]landingTransaction, 0, 8)
	for txRows.Next() {
	    var activity landingTransaction
	    if err := txRows.Scan(&activity.ID, &activity.Kind, &activity.OutputTotalSompi, &activity.Accepted, &activity.TimestampMS); err != nil { txRows.Close(); return nil, err }
	    if !validDAGHash(activity.ID) { txRows.Close(); return nil, errors.New("invalid transaction identity") }
	    if activity.OutputTotalSompi != nil { if _, err := strconv.ParseUint(*activity.OutputTotalSompi,10,64); err != nil { txRows.Close(); return nil, err } }
	    if _, err := strconv.ParseUint(activity.TimestampMS,10,64); err != nil { txRows.Close(); return nil, err }
	    snapshot.Transactions = append(snapshot.Transactions, activity)
	}
	txRows.Close()
	if err := txRows.Err(); err != nil { return nil, err }
	if err := tx.Commit(ctx); err != nil { return nil, err }
	return snapshot, nil
}

// Read the exact UTXO sum in a separate bounded transaction. The previously
// validated capability and checkpoint must still be present in this snapshot.
// A timeout or an incomplete sample cannot invalidate the graph transaction.
func readVerifiedLandingSupply(ctx context.Context, pool *pgxpool.Pool, genesis string, observation readiness) (uint64, error) {
    cursor, _ := observation.Coverage["cursor"].(string)
    expected, _ := observation.Coverage["history_capabilities"].(map[string]any)
    network := boundNetwork(observation)
    if !verifiedFunds(observation) || !validDAGHash(cursor) || network == "" { return 0, errors.New("funds checkpoint unavailable") }
    tx, err := pool.BeginTx(ctx, pgx.TxOptions{IsoLevel: pgx.RepeatableRead, AccessMode: pgx.ReadOnly})
    if err != nil { return 0, err }
    defer tx.Rollback(ctx)
    var valid bool
    var raw string
    err = tx.QueryRow(ctx, `SELECT
        EXISTS (SELECT 1 FROM vars WHERE key='history_start_hash' AND value=$1)
        AND EXISTS (SELECT 1 FROM vars WHERE key='history_from_genesis' AND value='true')
        AND EXISTS (SELECT 1 FROM vars WHERE key='network_name' AND value=$3)
        AND EXISTS (SELECT 1 FROM vars WHERE key='vspc_last_start_hash' AND value=$2)
        AND NOT EXISTS (SELECT 1 FROM vars WHERE key='index_incomplete_reason' AND value <> ''),
        COALESCE((SELECT value FROM vars WHERE key='history_capabilities'), '')`,genesis,cursor,network).Scan(&valid,&raw)
    if err != nil { return 0, err }
    var capability map[string]any
    if !valid || json.Unmarshal([]byte(raw),&capability)!=nil || !reflect.DeepEqual(capability,expected) {
        return 0, errors.New("funds checkpoint changed")
    }
    amount, err := supply.Read(ctx, tx)
    if err != nil { return 0,err }
    if amount<0 { return 0,errors.New("negative indexed supply") }
    if err:=tx.Commit(ctx);err!=nil{return 0,err}
    return uint64(amount),nil
}
