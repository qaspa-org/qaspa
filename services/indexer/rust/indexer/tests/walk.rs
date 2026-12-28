//! The raw getBlocks walk and its staged work item, without a database (F15-F17, F21, B02, B08; ports of Python
//! tests/test_raw_source_error.py and the queue rules of BlocksProcessor.py at #55 140ec102).
mod common;

use common::chain::{block, h, header_only, hex_of, tx};
use kaspa_rpc_core::{GetBlocksResponse, RpcBlock, RpcHash};
use simply_kaspa_database::failure::Failure;
use simply_kaspa_indexer::blocks::fetch_blocks::{
    Attempt, BodyIndex, PageEnd, RawError, RawSource, RawWalk, SourceLost, WalkedPage, across_peers, with_failover,
};
use simply_kaspa_indexer::blocks::process_blocks::RawCluster;
use simply_kaspa_kaspad::manager::{Rejection, SourceState};
use simply_kaspa_mapping::mapper::KaspaDbMapper;
use std::collections::{HashSet, VecDeque};

const START: u8 = 10;
const MID: u8 = 11;
const AFTER: u8 = 12;

fn page(blocks: Vec<RpcBlock>) -> GetBlocksResponse {
    GetBlocksResponse { block_hashes: blocks.iter().map(|b| b.header.hash).collect(), blocks }
}

fn full(n: u8) -> RpcBlock {
    block(n, &[n - 1], vec![tx(n, true, b"cb", &[])])
}

/// Answers getBlocks with the queued pages, in order; the DAG info names `tip`.
struct Script {
    pages: VecDeque<Result<GetBlocksResponse, SourceLost>>,
    lows: Vec<RpcHash>,
    tip: Option<RpcHash>,
}

fn script(pages: Vec<Result<GetBlocksResponse, SourceLost>>) -> Script {
    Script { pages: pages.into(), lows: vec![], tip: None }
}

impl RawSource for Script {
    async fn page(&mut self, low: RpcHash) -> Result<GetBlocksResponse, SourceLost> {
        self.lows.push(low);
        self.pages.pop_front().expect("no more pages")
    }
    async fn first_tip(&mut self) -> Result<Option<RpcHash>, SourceLost> {
        Ok(self.tip)
    }
}

struct Stored(HashSet<RpcHash>);

impl BodyIndex for Stored {
    async fn stored(&self, hashes: &[RpcHash]) -> Result<HashSet<RpcHash>, Failure> {
        Ok(hashes.iter().filter(|h| self.0.contains(h)).copied().collect())
    }
}

fn none() -> Stored {
    Stored(HashSet::new())
}

fn hashes(p: &WalkedPage) -> Vec<RpcHash> {
    p.blocks.iter().map(|b| b.header.hash).collect()
}

#[tokio::test]
async fn test_error_response_raises_a_source_error_instead_of_idling() {
    let lost =
        SourceLost::new(SourceState::Unavailable, format!("no verified kaspad served getBlocks: Hash {} does not exist", h(AFTER)));
    let mut s = script(vec![Ok(page(vec![full(START), full(AFTER)])), Err(lost.clone())]);
    let mut walk = RawWalk::new(h(START), None);
    let first = walk.next(&mut s, &none()).await.unwrap();
    assert_eq!((hashes(&first), first.end), (vec![h(START), h(AFTER)], PageEnd::Next(h(AFTER))));
    match walk.next(&mut s, &none()).await {
        Err(RawError::Source(e)) => assert_eq!(e, lost), // a lost source, no idle event
        other => panic!("expected a lost source, got {other:?}"),
    }
    assert_eq!(s.lows, vec![h(START), h(AFTER)]);
}

#[tokio::test]
async fn test_a_page_of_only_the_low_block_is_an_idle_poll() {
    let mut s = script(vec![Ok(page(vec![full(START)])), Ok(page(vec![full(START)]))]);
    let mut walk = RawWalk::new(h(START), None);
    let first = walk.next(&mut s, &none()).await.unwrap();
    assert_eq!((hashes(&first), first.end), (vec![h(START)], PageEnd::Idle)); // the start block itself is staged
    assert_eq!(walk.next(&mut s, &none()).await.unwrap().end, PageEnd::Idle);
    assert_eq!(s.lows, vec![h(START), h(START)]);
}

/// Review 4915100562: the producer's page always starts with the requested low hash and names a block once. An
/// empty page (Python and I2 took it for an idle poll), a page without or not starting with low, and a repeated hash
/// are an invalid answer: a lost source, nothing handed out, the continuation unchanged. The PG side (no stored row,
/// the coverage names the source) is `raw_loop::a_malformed_page_stores_nothing_and_claims_no_coverage`.
#[tokio::test]
async fn a_page_that_is_empty_misses_low_or_repeats_a_hash_is_invalid() {
    let empty = page(vec![]);
    let without_low = page(vec![full(MID), full(AFTER)]);
    let low_not_first = page(vec![full(MID), full(START), full(AFTER)]);
    let mut repeated = page(vec![full(START), full(MID), full(AFTER)]);
    repeated.block_hashes[2] = h(MID);
    repeated.blocks[2] = full(MID);
    for bad in [empty, without_low, low_not_first, repeated] {
        let mut s = script(vec![Ok(bad.clone()), Ok(page(vec![full(START), full(MID)]))]);
        let mut walk = RawWalk::new(h(START), None);
        match walk.next(&mut s, &none()).await {
            Err(RawError::Source(e)) => assert!(e.reason.starts_with("invalid getBlocks response"), "{e}"),
            other => panic!("expected a lost source for {:?}, got {other:?}", bad.block_hashes),
        }
        assert_eq!(walk.low, h(START)); // no continuation from an invalid page
        let next = walk.next(&mut s, &none()).await.unwrap();
        assert_eq!((hashes(&next), next.end), (vec![h(START), h(MID)], PageEnd::Next(h(MID))));
    }
}

#[tokio::test]
async fn test_header_only_block_stops_the_walk_until_its_body_is_served() {
    let gap = || page(vec![full(START), header_only(full(MID)), full(AFTER)]);
    let mut s = script(vec![Ok(gap()), Ok(gap()), Ok(page(vec![full(START), full(MID), full(AFTER)]))]);
    let mut walk = RawWalk::new(h(START), None);
    for _ in 0..2 {
        // START, then the gap: nothing at or after MID, and the same low hash again
        let p = walk.next(&mut s, &none()).await.unwrap();
        assert_eq!((hashes(&p), p.end), (vec![h(START)], PageEnd::Gap(h(MID))));
    }
    let p = walk.next(&mut s, &none()).await.unwrap();
    assert_eq!(hashes(&p), vec![h(START), h(MID), h(AFTER)]);
    assert_eq!(p.blocks[1].transactions.len(), 1); // MID is handed out only with its body
    assert_eq!(s.lows, vec![h(START); 3]);
}

#[tokio::test]
async fn test_empty_body_without_the_header_only_flag_is_not_a_full_observation() {
    let mut mid = full(MID);
    mid.transactions.clear(); // a status that claims a body, but no coinbase
    let mut s = script(vec![Ok(page(vec![full(START), mid]))]);
    let p = RawWalk::new(h(START), None).next(&mut s, &none()).await.unwrap();
    assert_eq!((hashes(&p), p.end), (vec![h(START)], PageEnd::Gap(h(MID))));
}

#[tokio::test]
async fn test_partial_anchor_and_already_stored_bodies_do_not_stop_the_walk() {
    let mut s = script(vec![Ok(page(vec![header_only(full(START)), header_only(full(MID)), full(AFTER)]))]);
    let p = RawWalk::new(h(START), Some(h(START))).next(&mut s, &Stored([h(MID)].into())).await.unwrap();
    // the anchor's header is staged; MID's stored body is not staged again; the walk goes on
    assert_eq!((hashes(&p), p.end), (vec![h(START), h(AFTER)], PageEnd::Next(h(AFTER))));
}

#[tokio::test]
async fn test_header_only_start_of_a_genesis_history_is_a_gap() {
    let mut s = script(vec![Ok(page(vec![header_only(full(START)), full(MID)]))]);
    let p = RawWalk::new(h(START), None).next(&mut s, &none()).await.unwrap(); // START is not a partial anchor
    assert_eq!((hashes(&p), p.end), (vec![], PageEnd::Gap(h(START))));
}

#[tokio::test]
async fn test_anticone_order_and_rpc_continuation_are_kept_apart() {
    // the node appends the sink anticone children first: 14 (blue work 14) before its parent 13
    let mut s = script(vec![Ok(page(vec![full(START), full(12), full(14), full(13)])), Ok(page(vec![full(13), full(15)]))]);
    s.tip = Some(h(14));
    let mut walk = RawWalk::new(h(START), None);
    let p = walk.next(&mut s, &none()).await.unwrap();
    assert_eq!(hashes(&p), vec![h(START), h(12), h(13), h(14)]); // every prefix closed under ancestry
    assert_eq!(p.end, PageEnd::Next(h(13))); // the continuation is the node's last hash, not the sorted last
    assert!(walk.synced);
    let p = walk.next(&mut s, &none()).await.unwrap();
    assert_eq!(hashes(&p), vec![h(15)]); // the previous page's last block is not handed out twice
    assert_eq!(s.lows, vec![h(START), h(13)]);
}

/// The node appends the sink's anticone to a page that reaches the sink. A tip of an old side branch stays there, and
/// pages that start from it serve again every block after its branching point. The walk stays on the selected chain.
#[tokio::test]
async fn a_side_block_after_the_sink_is_stored_but_never_the_continuation() {
    let chain = |n: u8| {
        let mut b = full(n);
        b.verbose_data.as_mut().unwrap().is_chain_block = true;
        b
    };
    let side = block(40, &[1], vec![tx(40, true, b"cb", &[])]);
    let mut s = script(vec![
        Ok(page(vec![chain(START), chain(MID), chain(AFTER), side.clone()])),
        Ok(page(vec![chain(AFTER), side.clone()])),
        Ok(page(vec![chain(AFTER), chain(13), side])),
    ]);
    let mut walk = RawWalk::new(h(START), None);
    let p = walk.next(&mut s, &none()).await.unwrap();
    assert_eq!(hashes(&p).into_iter().collect::<HashSet<_>>(), HashSet::from([h(START), h(MID), h(AFTER), h(40)]));
    assert_eq!(p.end, PageEnd::Next(h(AFTER)));
    walk.remember(hashes(&p).iter().map(|h| h.to_string()).collect::<Vec<_>>().iter().map(String::as_str));
    let p = walk.next(&mut s, &none()).await.unwrap();
    assert_eq!((hashes(&p), p.end), (vec![], PageEnd::Next(h(AFTER))));
    let p = walk.next(&mut s, &none()).await.unwrap();
    assert_eq!((hashes(&p), p.end), (vec![h(13)], PageEnd::Next(h(13))));
    assert_eq!(s.lows, vec![h(START), h(AFTER), h(AFTER)]);
}

#[tokio::test]
async fn an_inconsistent_page_is_a_lost_source_never_stored() {
    let mut swapped = page(vec![full(START), full(MID)]);
    swapped.block_hashes.swap(0, 1);
    let mut no_verbose = page(vec![full(START), full(MID)]);
    no_verbose.blocks[1].verbose_data = None;
    let mut short = page(vec![full(START), full(MID)]);
    short.block_hashes.pop();
    for bad in [swapped, no_verbose, short] {
        let mut s = script(vec![Ok(bad)]);
        match RawWalk::new(h(START), None).next(&mut s, &none()).await {
            Err(RawError::Source(e)) => assert!(e.reason.starts_with("invalid getBlocks response"), "{e}"),
            other => panic!("expected a lost source, got {other:?}"),
        }
    }
}

#[tokio::test]
async fn test_a_getblocks_error_response_moves_to_another_verified_endpoint() {
    let mut calls = 0;
    let got = with_failover("getBlocks", || {
        calls += 1;
        let n = calls;
        async move { if n == 1 { Err(Attempt::Rejected("kaspad a: unknown low hash".into())) } else { Ok(n) } }
    })
    .await;
    assert_eq!(got, Ok(2));
}

#[tokio::test]
async fn test_getblocks_rejected_by_every_endpoint_fails_closed_with_the_node_error() {
    let mut calls = 0;
    let got: Result<(), _> = with_failover("getBlocks", || {
        calls += 1;
        let n = calls;
        async move { Err(Attempt::Rejected(format!("kaspad {n}: Hash does not exist"))) }
    })
    .await;
    assert_eq!(got.unwrap_err().reason, "no verified kaspad served getBlocks: kaspad 3: Hash does not exist");
    assert_eq!(calls, 3);
    // no admitted endpoint at all: fail at once with its state
    let none: Result<(), _> =
        with_failover("getBlocks", || async { Err(Attempt::NoSource(Rejection::new(SourceState::Lagging, "behind the cursor"))) })
            .await;
    assert_eq!(none.unwrap_err(), SourceLost::new(SourceState::Lagging, "no verified kaspad for getBlocks: behind the cursor"));
}

/// Review 4918394555 (getBlocks, the same gap as the lookup): the pool keeps handing out connections to A, which answers
/// with an error; the different-peer retry selects among the endpoints not asked yet (as `admit_other(&asked)`), so B
/// serves the page; with every endpoint refusing, each is asked once and the last refusal is the answer. A pooled
/// transport failure is still retried by `with_failover`.
#[tokio::test]
async fn a_refused_request_is_asked_of_each_other_endpoint_once_despite_pooled_connections_to_the_same_one() {
    let run = |answers: Vec<Result<u32, String>>| async move {
        let asked = std::sync::Mutex::new(vec![]);
        let got = across_peers(
            "getBlocks",
            || {
                asked.lock().unwrap().push(0);
                let a = answers[0].clone();
                async move { Ok::<_, Attempt>((0, a)) }
            },
            |exclude| {
                let next = (0..answers.len()).find(|i| !exclude.contains(i));
                if let Some(i) = next {
                    asked.lock().unwrap().push(i);
                }
                let a = next.map(|i| (i, answers[i].clone()));
                async move { a }
            },
        )
        .await;
        (got, asked.into_inner().unwrap())
    };
    let refused = |n: u32| Err::<u32, _>(format!("kaspad {n}: Hash does not exist"));
    assert_eq!(run(vec![refused(0), Ok(7), Ok(9)]).await, (Ok(Ok(7)), vec![0, 1]));
    assert_eq!(run(vec![refused(0), refused(1), Ok(9)]).await, (Ok(Ok(9)), vec![0, 1, 2]));
    assert_eq!(run(vec![refused(0), refused(1)]).await, (Ok(refused(1)), vec![0, 1]));
    assert_eq!(run(vec![Ok(5), Ok(7)]).await, (Ok(Ok(5)), vec![0]));
    // a pooled transport failure is retried on the pool (a new connection), not counted as a refusal
    let mut calls = 0;
    let got = across_peers(
        "getBlocks",
        || {
            calls += 1;
            let n = calls;
            async move { if n == 1 { Err(Attempt::Transport("stream reset".into())) } else { Ok((0usize, Ok::<u32, String>(3))) } }
        },
        |_| async { None },
    )
    .await;
    assert_eq!((got, calls), (Ok(Ok(3)), 2));
}

fn mapper() -> KaspaDbMapper {
    KaspaDbMapper::new()
}

#[test]
fn test_duplicate_appearance_is_staged_once_per_block_and_keeps_every_block() {
    let m = mapper();
    let mut c = RawCluster::default();
    let pay = tx(30, false, b"\x01", &[(20, 0)]);
    c.add_block(&m, &block(20, &[19], vec![tx(20, true, b"", &[]), pay.clone()])).unwrap();
    c.add_block(&m, &block(21, &[20], vec![tx(21, true, b"", &[]), pay.clone()])).unwrap();
    c.add_block(&m, &block(21, &[20], vec![tx(21, true, b"", &[]), pay])).unwrap(); // the same block again
    assert_eq!(c.blocks.iter().map(|b| b.hash.clone()).collect::<Vec<_>>(), vec![hex_of(20), hex_of(21)]);
    assert_eq!(c.parents.len(), 2);
    assert_eq!(c.transactions.keys().cloned().collect::<Vec<_>>(), vec![hex_of(20), hex_of(30), hex_of(21)]);
    let pay_blocks: Vec<_> = c.appearances.iter().filter(|a| a.transaction_id == hex_of(30)).map(|a| a.block_hash.clone()).collect();
    assert_eq!(pay_blocks, vec![hex_of(20), hex_of(21)]); // every appearance, not one representative block
    assert!(c.has_body(&hex_of(21)) && !c.has_body(&hex_of(22)));
}

#[test]
fn test_conflicting_payload_in_the_queue_is_refused_and_stages_nothing() {
    let m = mapper();
    let mut c = RawCluster::default();
    c.add_block(&m, &block(20, &[19], vec![tx(20, true, b"", &[]), tx(30, false, b"\x01", &[])])).unwrap();
    let conflicting = block(21, &[20], vec![tx(21, true, b"", &[]), tx(30, false, b"\x02", &[])]);
    assert_eq!(c.add_block(&m, &conflicting).unwrap_err(), format!("conflicting payload for observed transaction {}", hex_of(30)));
    let mut unmappable = block(22, &[20], vec![tx(22, true, b"", &[])]);
    unmappable.transactions[0].outputs[0].value = u64::MAX;
    assert!(c.add_block(&m, &unmappable).unwrap_err().contains("amount"));
    assert_eq!((c.len(), c.transactions.len(), c.appearances.len()), (1, 2, 2)); // both refusals left the cluster as it was
    assert_eq!(c.transactions[&hex_of(30)].payload, Some(vec![1]));
}

/// I3 owner question 3, no database: a block this walk stored is not handed out again by a later page; a new block on
/// the same page is, and a new walk (a restart or a lost source) re-observes everything once. By construction of
/// `RawWalk::remember`; the PG regression is `raw_loop::test_an_unchanged_page_writes_nothing`.
#[tokio::test]
async fn a_block_this_walk_stored_is_not_handed_out_again() {
    let (c, a, x, s, n) = (30, 31, 32, 33, 34);
    let first = || page(vec![full(c), full(a), full(s), full(x)]);
    let mut source =
        script(vec![Ok(first()), Ok(page(vec![full(x), full(a), full(s)])), Ok(page(vec![full(s), full(x), full(n)])), Ok(first())]);
    let mut walk = RawWalk::new(h(c), None);
    let p = walk.next(&mut source, &none()).await.unwrap();
    assert_eq!(hashes(&p), [h(c), h(a), h(x), h(s)]); // ancestors first (blue work)
    let stored: Vec<String> = hashes(&p).iter().map(|h| h.to_string()).collect();
    walk.remember(stored.iter().map(String::as_str));
    let p = walk.next(&mut source, &none()).await.unwrap();
    assert_eq!((hashes(&p), p.end), (vec![], PageEnd::Next(h(s))));
    let p = walk.next(&mut source, &none()).await.unwrap();
    assert_eq!(hashes(&p), [h(n)]);
    let mut restarted = RawWalk::new(h(c), None);
    assert_eq!(hashes(&restarted.next(&mut source, &none()).await.unwrap()).len(), 4);
}
