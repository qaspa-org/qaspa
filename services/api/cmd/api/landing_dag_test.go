package main

import (
	"context"
	"errors"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/qaspa-org/qaspa/services/api/internal/testutil"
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
	now=now.Add(landingRefresh);fail=false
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
	got,err:=readLandingSnapshot(ctx,db.Pool,genesis,nil,time.Now().UTC())
	if err!=nil{t.Fatal(err)}
	if got.IndexedBlocks!="4"||len(got.Blocks)!=4||got.Blocks[0].Hash!=c||len(got.Blocks[0].Parents)!=2||got.Blocks[0].Parents[0]!=a||got.Blocks[0].Parents[1]!=b{t.Fatalf("bad projection: %+v",got)}
	if _,err:=readLandingSnapshot(ctx,db.Pool,a,nil,time.Now().UTC());err==nil{t.Fatal("wrong genesis allowed")}
	if _,err:=db.Pool.Exec(ctx,"DELETE FROM block_parents WHERE block_hash=$1 AND parent_level=0",c);err!=nil{t.Fatal(err)}
	if _,err:=readLandingSnapshot(ctx,db.Pool,genesis,nil,time.Now().UTC());err==nil{t.Fatal("incomplete parents allowed")}
}

func TestLandingSampledBPS(t *testing.T) {
	for _, tc := range []struct { old, next uint64; elapsed time.Duration; want float64; valid bool }{
		{100, 400, 30*time.Second, 10, true},
		{400, 400, 30*time.Second, 0, true},
		{400, 399, 30*time.Second, 0, false},
		{100, 400, 2*time.Second, 0, false},
		{100, 400, 3*time.Minute, 0, false},
	} {
		got := sampledBPS(tc.old, tc.next, tc.elapsed)
		if (got != nil) != tc.valid || (got != nil && *got != tc.want) { t.Fatalf("bad rate: %+v => %v", tc, got) }
	}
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
