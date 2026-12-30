package main

import (
	"context"
	"errors"
	"net/http"
	"net/http/httptest"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/qaspa-org/qaspa/services/api/internal/testutil"
	"go.uber.org/zap"
)

func TestLandingDAGCacheSharesSuccessAndFailure(t *testing.T) {
	now := time.Unix(100,0)
	var calls atomic.Int32
	fail := false
	cache := &landingCache{now:func() time.Time { return now }, load:func(context.Context,*landingSnapshot)(*landingSnapshot,error){
		calls.Add(1)
		if fail { return nil,errors.New("unavailable") }
		return &landingSnapshot{IndexedBlocks:"42"},nil
	}}
	var wg sync.WaitGroup
	for i:=0;i<50;i++ { wg.Add(1); go func(){defer wg.Done(); if value,ok:=cache.get();!ok||value.IndexedBlocks!="42"{t.Error("expected cached snapshot")}}() }
	wg.Wait()
	if calls.Load()!=1 {t.Fatal(calls.Load())}
	now=now.Add(landingRefresh);fail=true
	for i:=0;i<10;i++ { if value,ok:=cache.get();ok||value!=nil{t.Fatal("stale snapshot reported as live")} }
	if calls.Load()!=2{t.Fatal(calls.Load())}
	now=now.Add(time.Second);fail=false
	if _,ok:=cache.get();!ok||calls.Load()!=3{t.Fatal("did not recover")}
}

func TestLandingDAGProjection_Integration(t *testing.T) {
	if testing.Short(){t.Skip("integration test")}
	db:=testutil.NewTestDB(t);defer db.Close(t)
	ctx:=context.Background()
	a:="aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
	b:="bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb"
	c:="cccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccccc"
	db.InsertBlock(t,genesis,0,0)
	db.InsertBlock(t,a,1,1)
	db.InsertBlock(t,b,1,1)
	db.InsertBlock(t,c,2,2)
	for k,v:=range map[string]string{"history_start_hash":genesis,"history_from_genesis":"true","network_name":"kaspa-devnet"}{
		if _,err:=db.Pool.Exec(ctx,"INSERT INTO vars(key,value) VALUES ($1,$2)",k,v);err!=nil{t.Fatal(err)}
	}
	for _,pair:=range [][2]string{{a,genesis},{b,genesis},{c,a},{c,b}}{
		if _,err:=db.Pool.Exec(ctx,"INSERT INTO block_parents(block_hash,parent_hash,parent_level) VALUES ($1,$2,0)",pair[0],pair[1]);err!=nil{t.Fatal(err)}
	}
	if _,err:=db.Pool.Exec(ctx,"INSERT INTO block_parents(block_hash,parent_hash,parent_level) VALUES ($1,$2,1)",c,genesis);err!=nil{t.Fatal(err)}
	txID := "dddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddddd"
	db.InsertTransaction(t,txID,0,true)
	db.InsertBlockTransaction(t,b,txID)
	db.InsertBlockTransaction(t,c,txID)
	if _,err:=db.Pool.Exec(ctx,`INSERT INTO tx_outputs(transaction_id,output_index,amount,script_public_key,script_type) VALUES ($1,0,9007199254740993,'','pubkey'),($1,1,7,'','pubkey')`,txID);err!=nil{t.Fatal(err)}
	got,err:=readLandingSnapshot(ctx,db.Pool,genesis,"kaspa-devnet",nil,time.Now().UTC())
	if err!=nil{t.Fatal(err)}
	if got.IndexedBlocks!="4"||len(got.Blocks)!=4||got.Blocks[0].Hash!=c||len(got.Blocks[0].Parents)!=2||got.Blocks[0].Parents[0]!=a||got.Blocks[0].Parents[1]!=b{t.Fatalf("bad projection: %+v",got)}
	if len(got.Transactions)!=1 || got.Transactions[0].ID!=txID || got.Transactions[0].Kind!="transaction" ||
	   !got.Transactions[0].Accepted || got.Transactions[0].OutputTotalSompi==nil || *got.Transactions[0].OutputTotalSompi!="9007199254741000" {
	    t.Fatalf("incorrect deduplicated exact activity: %+v",got.Transactions)
	}
	if _,err:=readLandingSnapshot(ctx,db.Pool,a,"kaspa-devnet",nil,time.Now().UTC());err==nil{t.Fatal("wrong genesis allowed")}
	// The projection follows the network the index is bound to, never a pinned profile: a binding readiness did
	// not report is refused, and an index bound to another profile's network is served under that network.
	if _,err:=readLandingSnapshot(ctx,db.Pool,genesis,"kaspa-testnet-2",nil,time.Now().UTC());err==nil{t.Fatal("other network allowed")}
	if _,err:=db.Pool.Exec(ctx,"UPDATE vars SET value='kaspa-testnet-2' WHERE key='network_name'");err!=nil{t.Fatal(err)}
	if got,err:=readLandingSnapshot(ctx,db.Pool,genesis,"kaspa-testnet-2",nil,time.Now().UTC());err!=nil||got.IndexedBlocks!="4"{t.Fatalf("bound network refused: %v %+v",err,got)}
	if _,err:=readLandingSnapshot(ctx,db.Pool,genesis,"kaspa-devnet",nil,time.Now().UTC());err==nil{t.Fatal("stale network allowed")}
	if _,err:=db.Pool.Exec(ctx,"UPDATE vars SET value='kaspa-devnet' WHERE key='network_name'");err!=nil{t.Fatal(err)}
	if _,err:=db.Pool.Exec(ctx,"DELETE FROM block_parents WHERE block_hash=$1 AND parent_level=0",c);err!=nil{t.Fatal(err)}
	if _,err:=readLandingSnapshot(ctx,db.Pool,genesis,"kaspa-devnet",nil,time.Now().UTC());err==nil{t.Fatal("incomplete parents allowed")}
}

// Without a bound network the projection is unavailable before any database read, whatever ADDRESS_PROFILE is; with
// one, the node metric is verified against exactly that network.
func TestLandingDAGRequiresTheBoundNetwork(t *testing.T) {
	ready := func(network any) readinessProbe {
		return func(context.Context) (readiness, int) {
			return readiness{Coverage: map[string]any{"network_name": network}}, http.StatusOK
		}
	}
	for _, network := range []any{nil, "", 7} {
		handler := newLandingDAGHandler(nil, genesis, ready(network), func() uint64 { return 1 }, nil, zap.NewNop())
		w := httptest.NewRecorder()
		handler(w, httptest.NewRequest(http.MethodGet, "/api/landing-dag", nil))
		if w.Code != http.StatusServiceUnavailable { t.Fatalf("network %v: status %d", network, w.Code) }
	}
	if got := boundNetwork(readiness{Coverage: map[string]any{"network_name": "kaspa-testnet-2"}}); got != "kaspa-testnet-2" {
		t.Fatalf("bound network %q", got)
	}
}

func TestLandingSampledBPS(t *testing.T) {
	for _, tc := range []struct { old, next uint64; elapsed time.Duration; want float64; valid bool }{
		{100, 400, 30*time.Second, 10, true},
        {100, 110, 5*time.Second, 2, true},
        {100, 106, 3*time.Second, 2, true},
		{400, 400, 30*time.Second, 0, true},
		{400, 399, 30*time.Second, 0, false},
		{100, 400, 2*time.Second, 0, false},
		{100, 400, 3*time.Minute, 0, false},
	} {
		got := sampledBPS(tc.old, tc.next, tc.elapsed)
		if (got != nil) != tc.valid || (got != nil && *got != tc.want) { t.Fatalf("bad rate: %+v => %v", tc, got) }
	}
}

func TestIndexedRateSmoothsBatchCommitsAndShowsRealStalls(t *testing.T) {
    var rate indexedRate
    start := time.Unix(1000, 0)
    samples := []uint64{100, 100, 109, 109, 118, 118, 127}
    for i, count := range samples {
        got := rate.observe(1, count, start.Add(time.Duration(i)*3*time.Second))
        if i < 4 && got != nil { t.Fatalf("rate should warm up: %v", *got) }
        if i >= 4 && (got == nil || *got <= 0) { t.Fatalf("batch created false zero at %d: %v", i, got) }
    }
    for i := 7; i <= 12; i++ { rate.observe(1, 127, start.Add(time.Duration(i)*3*time.Second)) }
    got := rate.observe(1, 127, start.Add(39*time.Second))
    if got == nil || *got != 0 { t.Fatalf("sustained stall should be zero: %v", got) }
    if rate.observe(2, 200, start.Add(42*time.Second)) != nil { t.Fatal("new epoch must warm up") }
    if rate.observe(2, 1, start.Add(45*time.Second)) != nil { t.Fatal("count regression must reset") }
}

func TestLandingCacheRejectsOldEpoch(t *testing.T) {
    now := time.Unix(100, 0)
    connection := uint64(1)
    calls := 0
    cache := &landingCache{now: func() time.Time { return now }, epoch: func() uint64 { return connection },
        load: func(_ context.Context, previous *landingSnapshot) (*landingSnapshot, error) {
            calls++
            if previous != nil { t.Fatal("old epoch snapshot reused") }
            return &landingSnapshot{IndexedBlocks: "42"}, nil
        }}
    if _, ok := cache.get(); !ok { t.Fatal("first observation failed") }
    if _, ok := cache.get(); !ok || calls != 1 { t.Fatal("same epoch not cached") }
    connection = 0
    if _, ok := cache.get(); ok { t.Fatal("disconnected node served old data") }
    connection = 2
    if _, ok := cache.get(); !ok || calls != 2 { t.Fatal("new epoch not observed") }
}

func TestVerifiedFundsRequiresExplicitCapability(t *testing.T) {
    observation := readiness{Checks: map[string]string{}, Coverage: map[string]any{}}
    if verifiedFunds(observation) { t.Fatal("legacy readiness falsely verifies funds") }
    observation.Checks["capabilities"] = "ok"
    observation.Coverage["history_capabilities"] = map[string]any{"current_funds":"indexed"}
    if !verifiedFunds(observation) { t.Fatal("validated funds capability rejected") }
    observation.Checks["capabilities"] = "inconsistent"
    if verifiedFunds(observation) { t.Fatal("inconsistent capability verified") }
}

func TestLandingSupplyMatchesVerifiedCheckpoint_Integration(t *testing.T) {
    if testing.Short() { t.Skip("integration test") }
    db:=testutil.NewTestDB(t); defer db.Close(t)
    ctx:=context.Background()
    db.InsertBlock(t,genesis,0,0)
    txID:="eeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeeee"
    db.InsertTransaction(t,txID,0,true)
    for key,value:=range map[string]string{"history_start_hash":genesis,"history_from_genesis":"true","network_name":"kaspa-devnet","vspc_last_start_hash":genesis,"history_capabilities":`{"current_funds":"indexed","history_from_genesis":true}`} {
        if _,err:=db.Pool.Exec(ctx,"INSERT INTO vars(key,value) VALUES ($1,$2)",key,value);err!=nil{t.Fatal(err)}
    }
    if _,err:=db.Pool.Exec(ctx,`INSERT INTO utxos(transaction_id,output_index,address,amount,script_public_key,script_type,block_daa_score) VALUES ($1,0,'test',9007199254740993,'','pubkey',0)`,txID);err!=nil{t.Fatal(err)}
    observation:=readiness{Checks:map[string]string{"capabilities":"ok"},Coverage:map[string]any{"cursor":genesis,"network_name":"kaspa-devnet","history_capabilities":map[string]any{"current_funds":"indexed","history_from_genesis":true}}}
    amount,err:=readVerifiedLandingSupply(ctx,db.Pool,genesis,observation)
    if err!=nil||amount!=9007199254740993 {t.Fatalf("amount %d, err %v",amount,err)}
    for _,network:=range []string{"","kaspa-testnet-2"} {
        observation.Coverage["network_name"]=network
        if _,err:=readVerifiedLandingSupply(ctx,db.Pool,genesis,observation);err==nil{t.Fatalf("network %q accepted",network)}
    }
    observation.Coverage["network_name"]="kaspa-devnet"
    observation.Coverage["cursor"]=txID
    if _,err:=readVerifiedLandingSupply(ctx,db.Pool,genesis,observation);err==nil{t.Fatal("wrong checkpoint accepted")}
    observation.Coverage["cursor"]=genesis
    if _,err:=db.Pool.Exec(ctx,"UPDATE vars SET value=$1 WHERE key='history_capabilities'",`{"current_funds":"indexed","history_from_genesis":false}`);err!=nil{t.Fatal(err)}
    if _,err:=readVerifiedLandingSupply(ctx,db.Pool,genesis,observation);err==nil{t.Fatal("changed capability accepted")}
}

func TestKeepSupplyBridgesAFailedReadForAShortTime(t *testing.T) {
	at := time.Date(2026, 12, 30, 12, 0, 0, 0, time.UTC)
	old, fresh := "100", "200"
	previous := &landingSnapshot{IndexedSupplySompi: &old, SupplyCheckpoint: "a", MetricsObservedAt: &at}
	next := func(after time.Duration) *landingSnapshot {
		now := at.Add(after)
		return &landingSnapshot{ObservedAt: now, MetricsObservedAt: &now}
	}

	kept := next(5 * time.Second)
	keepSupply(kept, previous)
	if kept.IndexedSupplySompi != &old || kept.SupplyCheckpoint != "a" || !kept.MetricsObservedAt.Equal(at) {
		t.Fatalf("the last supply must stay with its checkpoint and age: %+v", kept)
	}
	read := next(5 * time.Second)
	read.IndexedSupplySompi, read.SupplyCheckpoint = &fresh, "b"
	keepSupply(read, previous)
	if read.IndexedSupplySompi != &fresh || read.SupplyCheckpoint != "b" || read.MetricsObservedAt.Equal(at) {
		t.Fatalf("a new supply must not be replaced: %+v", read)
	}
	for name, snapshot := range map[string]*landingSnapshot{"too old": next(31 * time.Second), "nothing before": next(time.Second)} {
		before := previous
		if name == "nothing before" { before = nil }
		keepSupply(snapshot, before)
		if snapshot.IndexedSupplySompi != nil { t.Fatalf("%s: supply must stay unknown", name) }
	}
}
