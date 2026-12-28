//! Qaspa: the raw getBlocks walk, a port of Python `BlocksProcessor.blockiter` (#55 140ec102) onto upstream's fetcher
//! seam. One page is one call on one verified connection; blocks are handed out ancestors first, the RPC continuation
//! (`low_hash`) follows the node's page order, and a block served without its body never moves `low_hash` past it
//! (F15, F16, B02; header-only handling #55 930ada68). Upstream's block cache, sync-lag probe and the two queues
//! (blocks, transactions) are gone: one walk feeds one raw unit (I2.2).
use crate::blocks::process_blocks::{RawCluster, StoredBodies};
use crate::vars::{RAW_GAP_KEY, get, owed_blocks, raw_start, report_raw_gaps};
use deadpool::managed::{Object, Pool, PoolError};
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_rpc_core::{GetBlocksResponse, RpcBlock, RpcHash};
use log::{info, warn};
use simply_kaspa_database::client::{Epoch, KaspaDbClient};
use simply_kaspa_database::failure::Failure;
use simply_kaspa_kaspad::manager::{KaspadManager, Rejection, SourceState};
use simply_kaspa_mapping::mapper::KaspaDbMapper;
use simply_kaspa_signal::signal_handler::SignalHandler;
use std::collections::{BTreeSet, HashSet, VecDeque};
use std::fmt;
use std::future::Future;
use std::str::FromStr;
use std::time::Duration;
use tokio::sync::Notify;

/// The verified source stopped serving the walk. Nothing staged from it is committed; the walk resumes from the
/// durable cursor on a newly verified source (Python `NoAvailableKaspadError` in BlocksProcessor/SourceFollower).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceLost {
    pub state: SourceState,
    pub reason: String,
}

impl SourceLost {
    pub fn new(state: SourceState, reason: impl fmt::Display) -> SourceLost {
        SourceLost { state, reason: reason.to_string() }
    }
}

impl fmt::Display for SourceLost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.state.as_str(), self.reason)
    }
}

/// A raw walk step that did not produce a page: a lost source (retry from the durable cursor), a transient database
/// failure (nothing of the unit committed; retried from the durable cursor after a bounded backoff) or an invariant
/// violation (fatal: the process exits nonzero).
#[derive(Debug)]
pub enum RawError {
    Source(SourceLost),
    Database(String),
    Fatal(String),
}

impl From<SourceLost> for RawError {
    fn from(e: SourceLost) -> RawError {
        RawError::Source(e)
    }
}

impl From<Failure> for RawError {
    fn from(f: Failure) -> RawError {
        if f.transient { RawError::Database(f.message) } else { RawError::Fatal(f.message) }
    }
}

impl fmt::Display for RawError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RawError::Source(e) => write!(f, "source lost ({e})"),
            RawError::Database(e) => write!(f, "database unavailable ({e})"),
            RawError::Fatal(e) => f.write_str(e),
        }
    }
}

/// The node calls of the walk, each answered by one verified connection.
pub trait RawSource: Send {
    fn page(&mut self, low: RpcHash) -> impl Future<Output = Result<GetBlocksResponse, SourceLost>> + Send;
    /// The first tip hash (`getBlockDagInfo.tipHashes[0]`), only used to notice that the walk reached the tip.
    fn first_tip(&mut self) -> impl Future<Output = Result<Option<RpcHash>, SourceLost>> + Send;
    /// The same page from a verified endpoint that has not served it since the last `page` call, after that page
    /// left a required body missing (review 4915054214: a pruned or header-only endpoint answers successfully, so
    /// only the walk can tell that another one may serve the body). `None` once no other verified endpoint is left.
    fn page_elsewhere(&mut self, _low: RpcHash) -> impl Future<Output = Result<Option<GetBlocksResponse>, SourceLost>> + Send {
        async { Ok(None) }
    }
    /// The block `hash` with its transactions from a verified endpoint (`getBlock`), `None` if no verified endpoint
    /// serves it. Asked only for an owed block a page does not list (review 4917789254): getBlocks pages are bounded
    /// (`mergeset_size_limit + 1`), so a healthy archive can serve a complete page that ends before the owed block.
    fn block(&mut self, _hash: RpcHash) -> impl Future<Output = Result<Option<RpcBlock>, SourceLost>> + Send {
        async { Ok(None) }
    }
}

/// Which of `hashes` already have an observed body: an appearance stored or staged (Python `_body_stored`).
pub trait BodyIndex {
    fn stored(&self, hashes: &[RpcHash]) -> impl Future<Output = Result<HashSet<RpcHash>, Failure>> + Send;
}

/// How a walked page ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PageEnd {
    /// More may follow: the next page starts at this hash (the page's last selected chain block, `continuation`).
    Next(RpcHash),
    /// Nothing new: the caller may store a partial cluster (Python yields `(None, None)`).
    Idle,
    /// This block's body is not served: nothing at or after it is handed out and the same page is requested again.
    Gap(RpcHash),
}

#[derive(Debug)]
pub struct WalkedPage {
    pub blocks: Vec<RpcBlock>,
    pub end: PageEnd,
}

/// Python `_body_unavailable`: getBlocks serves a block even if only its header is stored, with no transactions and
/// `isHeaderOnly`; a body deleted under another status also comes without transactions. A valid body always holds
/// its coinbase, so a block without transactions is not a full observation.
pub fn body_unavailable(block: &RpcBlock) -> bool {
    block.verbose_data.as_ref().is_some_and(|v| v.is_header_only) || block.transactions.is_empty()
}

/// Indexes of a page, ancestors before descendants (Python `_topological`). The node appends the sink's anticone
/// children first, and clusters commit in this order: a block has more blue work than each of its parents, so a
/// stable sort by blue work keeps every committed prefix closed under ancestry.
pub fn topological(page: &GetBlocksResponse) -> Vec<usize> {
    let mut order: Vec<usize> = (0..page.blocks.len()).collect();
    order.sort_by_key(|&i| page.blocks[i].header.blue_work);
    order
}

/// Where the next page starts: the last selected chain block in the node's page order, or the last block if the page
/// names none. A page that reaches the sink ends with the sink's anticone. The tip of a side branch stays there until
/// it is merged, and a page from it starts at the branching point: the walk would read every later block again, one
/// paused page at a time, before it reached new ones. From a chain block, a later page serves everything not in its
/// past, so a side block is never missed.
fn continuation(page: &GetBlocksResponse) -> Option<RpcHash> {
    let on_chain = |b: &&RpcBlock| b.verbose_data.as_ref().is_some_and(|v| v.is_chain_block);
    page.blocks.iter().rev().find(on_chain).or(page.blocks.last()).map(|b| b.header.hash)
}

/// One page of the walk from `low` (Python `blockiter`'s body). `start` is the walk's first low hash, `anchor` the
/// bound start of a partial history (its body lies before the range), `tip` the first DAG tip if not synced yet,
/// `stored` the blocks without a served body whose body is already observed. Returns whether the tip was passed.
pub fn walk_page(
    page: &GetBlocksResponse,
    low: RpcHash,
    start: RpcHash,
    anchor: Option<RpcHash>,
    tip: Option<RpcHash>,
    stored: &HashSet<RpcHash>,
) -> Result<(WalkedPage, bool), String> {
    // the response must be the blocks it names, each with its verbose part (I0.4 probe; plan §4.1 step 1)
    if page.block_hashes.len() != page.blocks.len() {
        return Err(format!("getBlocks named {} hashes but served {} blocks", page.block_hashes.len(), page.blocks.len()));
    }
    for (hash, block) in page.block_hashes.iter().zip(&page.blocks) {
        if block.header.hash != *hash || block.verbose_data.is_none() {
            return Err(format!("getBlocks served block {} for {hash} or without its verbose data", block.header.hash));
        }
    }
    // the node's page is inclusive: it starts with the requested low hash and names each block once (rpc/service
    // get_blocks_call; the I0 probe's invariant, review 4915100562). An empty or truncated page is not an idle poll
    // and must not move the continuation.
    if page.block_hashes.first() != Some(&low) {
        return Err(format!("getBlocks from {low} did not start with it ({:?})", page.block_hashes.first()));
    }
    let mut seen = HashSet::with_capacity(page.block_hashes.len());
    if let Some(repeated) = page.block_hashes.iter().find(|h| !seen.insert(**h)) {
        return Err(format!("getBlocks named block {repeated} twice"));
    }
    let (mut blocks, mut reached_tip, mut gap) = (vec![], false, None);
    for i in topological(page) {
        let hash = page.block_hashes[i];
        reached_tip |= tip == Some(hash);
        if hash == low && hash != start {
            continue; // the previous page's continuation, already handed out
        }
        let block = &page.blocks[i];
        if body_unavailable(block) {
            if stored.contains(&hash) {
                continue; // observed earlier: nothing new to stage
            }
            if !(hash == start && anchor == Some(hash)) {
                // a required body is missing: stop before it (later blocks in this order may be its descendants)
                gap = Some(hash);
                break;
            }
            // the start of a partial history: its header anchors the range, its body lies before the range
        }
        blocks.push(block.clone());
    }
    let end = match (gap, continuation(page)) {
        (Some(hash), _) => PageEnd::Gap(hash),
        (None, Some(next)) if page.block_hashes.len() > 1 => PageEnd::Next(next),
        _ => PageEnd::Idle,
    };
    Ok((WalkedPage { blocks, end }, reached_tip))
}

/// How many blocks this walk remembers having stored (in memory only; about 50,000 x 64 bytes).
pub const RECENT_BLOCKS: usize = 50_000;

/// The blocks this walk stored itself, newest last, bounded by `RECENT_BLOCKS`.
#[derive(Default)]
struct Recent {
    order: VecDeque<RpcHash>,
    set: HashSet<RpcHash>,
}

impl Recent {
    fn insert(&mut self, hash: RpcHash) {
        if self.set.insert(hash) {
            self.order.push_back(hash);
            if self.order.len() > RECENT_BLOCKS
                && let Some(old) = self.order.pop_front()
            {
                self.set.remove(&old);
            }
        }
    }
}

/// The walk's in-memory continuation; never persisted (implementation-and-sync §4.5: only the durable cursor is).
///
/// It also remembers the blocks it stored itself. Pages at the tip serve blocks already stored (`past(sink) \ past(low)`
/// plus the sink's anticone): Python and I2 re-staged and re-stored them at every poll. A
/// block is immutable by hash and its whole observation was committed with it, so storing it again in the same walk
/// writes nothing new: it is not staged again. Blocks stored by an earlier process, before a lost source or in an
/// earlier writer epoch are not remembered, so each walk still re-observes them once (payload fill of a stored NULL,
/// idempotent replay). The memory is only valid in the writer epoch the walk started under (`run_raw`): another
/// writer may have reset the index while this process did not hold the lock.
pub struct RawWalk {
    pub low: RpcHash,
    start: RpcHash,
    anchor: Option<RpcHash>,
    pub synced: bool,
    stored: Recent,
    /// Blocks whose body this walk found missing (or that a previous process reported, `RAW_GAP_KEY`) and that are not
    /// observed yet: owed until their body is staged or stored.
    owed: HashSet<RpcHash>,
    /// Owed blocks whose full body `next` read by hash for the current page: staged, or (a parent not stored yet) not
    /// a gap of this page.
    fetched: HashSet<RpcHash>,
}

impl RawWalk {
    /// From the durable cursor; `anchor` is the history start of a partial (not genesis-backed) index.
    pub fn new(start: RpcHash, anchor: Option<RpcHash>) -> RawWalk {
        RawWalk { low: start, start, anchor, synced: false, stored: Recent::default(), owed: HashSet::new(), fetched: HashSet::new() }
    }

    /// The blocks whose body a previous process reported unavailable (`RAW_GAP_KEY`): still owed after a restart.
    pub fn owe(mut self, blocks: impl IntoIterator<Item = RpcHash>) -> RawWalk {
        self.owed.extend(blocks);
        self
    }

    /// The blocks still owed: found missing by this walk or loaded as reported, and not observed yet.
    pub fn owed(&self) -> &HashSet<RpcHash> {
        &self.owed
    }

    /// The blocks of a committed cluster: later pages do not hand them out again.
    pub fn remember<'a>(&mut self, hashes: impl IntoIterator<Item = &'a str>) {
        for hash in hashes {
            if let Ok(hash) = RpcHash::from_str(hash) {
                self.stored.insert(hash);
            }
        }
    }

    pub async fn next<S: RawSource, B: BodyIndex>(&mut self, source: &mut S, bodies: &B) -> Result<WalkedPage, RawError> {
        let mut page = source.page(self.low).await?;
        let tip = if self.synced { None } else { source.first_tip().await? };
        // An owed block this page does not list may lie on a later bounded page (review 4917789254; #55 98318a0c, the same
        // rule): its body is asked for by hash on a verified endpoint (bounded failover). A served full body of exactly
        // that block whose level-0 parents are all stored or queued is staged before the page's own blocks, repeated
        // while that queues another one (an owed block can be another's parent); it discharges the obligation in the
        // raw commit that stores it. A served body with a parent not stored yet means the omission is not a gap of
        // this page: the normal walk continues to the page that lists it or its parents. Only an owed block no
        // verified endpoint serves keeps stopping the page, exactly as before.
        let listed: HashSet<RpcHash> = page.block_hashes.iter().copied().collect();
        let unlisted: Vec<RpcHash> = self.owed.iter().filter(|h| !listed.contains(h)).copied().collect();
        let stored = if unlisted.is_empty() { HashSet::new() } else { bodies.stored(&unlisted).await? };
        let mut served: Vec<RpcBlock> = vec![];
        for hash in unlisted.into_iter().filter(|h| !stored.contains(h)) {
            // `block` rotates verified endpoints until one serves the full body; this re-check also guards test sources
            if let Ok(b) = body_answer(hash, source.block(hash).await?.ok_or_else(String::new), true) {
                served.push(b);
            }
        }
        let (mut ready, mut queued) = (Vec::<RpcBlock>::new(), HashSet::<RpcHash>::new());
        loop {
            let mut progress = false;
            for b in &served {
                if queued.contains(&b.header.hash) {
                    continue;
                }
                let parents: Vec<RpcHash> =
                    b.header.parents_by_level.first().into_iter().flatten().filter(|p| !queued.contains(*p)).copied().collect();
                let have = if parents.is_empty() { HashSet::new() } else { bodies.stored(&parents).await? };
                if parents.iter().all(|p| have.contains(p)) {
                    info!("Owed block {} is not on this getBlocks page; its body was read by hash and is staged", b.header.hash);
                    queued.insert(b.header.hash);
                    ready.push(b.clone());
                    progress = true;
                }
            }
            if !progress {
                break;
            }
        }
        self.fetched = served.iter().map(|b| b.header.hash).collect();
        let (mut walked, mut reached_tip) = self.walk(&page, tip, bodies).await?;
        // A required body is missing (review 4915054214): only a full body of exactly that block discharges it
        // (review 4915559065). It is looked for in the same page as served by the other verified endpoints, each asked
        // at most once: a block A's page lists header-only takes the other endpoint's body in A's page (A's order and
        // continuation); an owed block A's page omits takes the whole page of an endpoint that lists it with its body.
        // A page that merely omits the block proves nothing: the gap stands and low_hash does not pass it.
        let mut others: Vec<GetBlocksResponse> = vec![];
        let mut tried = HashSet::new();
        'gap: while let PageEnd::Gap(missing) = walked.end {
            if !tried.insert(missing) {
                break; // its body was taken from another endpoint and is still missing: nothing more to try
            }
            loop {
                let full = |o: &GetBlocksResponse| o.blocks.iter().any(|b| b.header.hash == missing && !body_unavailable(b));
                if let Some(other) = others.iter().find(|o| full(o)) {
                    info!("Block {missing} came without its body; another verified endpoint served its body");
                    if page.block_hashes.contains(&missing) {
                        let body = other.blocks.iter().find(|b| b.header.hash == missing).cloned().expect("listed");
                        page.blocks.iter_mut().filter(|b| b.header.hash == missing).for_each(|b| *b = body.clone());
                    } else {
                        page = other.clone();
                    }
                    (walked, reached_tip) = self.walk(&page, tip, bodies).await?;
                    continue 'gap;
                }
                match source.page_elsewhere(self.low).await? {
                    Some(other) => others.push(other),
                    None => break 'gap, // no other verified endpoint is left: the gap stands
                }
            }
        }
        // the owed bodies read by hash whose parents are stored or queued precede the page's own blocks
        ready.extend(walked.blocks.drain(..).filter(|b| !queued.contains(&b.header.hash)));
        walked.blocks = ready;
        self.fetched.clear();
        // a handed-out full body discharges its block; the walk's last owed block is kept by the caller's gap report
        for block in walked.blocks.iter().filter(|b| !body_unavailable(b)) {
            self.owed.remove(&block.header.hash);
        }
        walked.blocks.retain(|b| !self.stored.set.contains(&b.header.hash));
        if reached_tip && !self.synced {
            info!("Found tip hash. The raw walk is synced now.");
            self.synced = true;
        }
        if let PageEnd::Next(low) = walked.end {
            self.low = low;
        }
        Ok(walked)
    }

    async fn walk<B: BodyIndex>(
        &mut self,
        page: &GetBlocksResponse,
        tip: Option<RpcHash>,
        bodies: &B,
    ) -> Result<(WalkedPage, bool), RawError> {
        let mut unavailable: Vec<RpcHash> = page.blocks.iter().filter(|b| body_unavailable(b)).map(|b| b.header.hash).collect();
        unavailable.extend(self.owed.iter().copied());
        let stored = if unavailable.is_empty() { HashSet::new() } else { bodies.stored(&unavailable).await? };
        let (mut walked, reached_tip) = walk_page(page, self.low, self.start, self.anchor, tip, &stored)
            .map_err(|e| SourceLost::new(SourceState::Unavailable, format!("invalid getBlocks response: {e}")))?;
        // An owed body (a gap of this walk, or reported before a restart) is discharged only once it is observed, never
        // because a page does not list the block (#55 BlocksProcessor._required_gap). This is checked before the
        // page's own first missing body is taken, whether or not the page has one (review 4917516174): a page that
        // does not list an earlier owed block stages nothing and the walk stays at this low hash, so no block is
        // staged or passed through a page that has not discharged the earlier boundary. An owed block the page lists
        // is a boundary of this page itself: served header-only, `walk_page` stops at or before it; served in full
        // after the page's own gap, it stays owed and is handed out once that gap is served. A listed low hash that is
        // not the start is not staged again, so it does not count as listed.
        self.owed.retain(|h| !stored.contains(h));
        // an owed body read by hash for this page (`next`) counts as served by it
        let listed: HashSet<RpcHash> = page
            .block_hashes
            .iter()
            .filter(|h| !(**h == self.low && self.low != self.start))
            .chain(self.fetched.iter())
            .copied()
            .collect();
        let omitted = self.owed.iter().filter(|h| !listed.contains(h)).min_by_key(|h| h.to_string()).copied();
        if let PageEnd::Gap(missing) = walked.end {
            self.owed.insert(missing); // owed too, next to (never instead of) the earlier ones
        }
        if let Some(omitted) = omitted {
            walked = WalkedPage { blocks: vec![], end: PageEnd::Gap(omitted) };
        }
        Ok((walked, reached_tip))
    }
}

/// One failed attempt of a verified operation.
#[derive(Debug)]
pub enum Attempt {
    /// The stream failed: retry on a newly admitted connection.
    Transport(String),
    /// A verified endpoint answered with an error another verified endpoint may not give (getBlocks only).
    Rejected(String),
    /// No endpoint is admitted at all.
    NoSource(Rejection),
}

/// Bounded attempts of one verified operation (Python `KaspadMultiClient._operation`: 3 attempts, 0.3 s doubling).
/// An error response moves the next attempt to another endpoint; if every attempt was rejected, the caller sees the
/// last node error (#55 7960cb98). It is a lost source, never an idle poll.
pub async fn with_failover<T, F, Fut>(what: &str, mut attempt: F) -> Result<T, SourceLost>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, Attempt>>,
{
    let (mut rejected, mut failed) = (None, String::new());
    for n in 0..3u32 {
        if n > 0 {
            tokio::time::sleep(Duration::from_millis(300 << (n - 1))).await;
        }
        match attempt().await {
            Ok(value) => return Ok(value),
            Err(Attempt::NoSource(r)) => return Err(SourceLost::new(r.state, format!("no verified kaspad for {what}: {}", r.reason))),
            Err(Attempt::Rejected(e)) => {
                warn!("{e} rejected {what}; trying another verified endpoint");
                rejected = Some(e);
            }
            Err(Attempt::Transport(e)) => {
                warn!("{e} stream failed during {what}; reverifying");
                failed = e;
            }
        }
    }
    Err(match rejected {
        Some(e) => SourceLost::new(SourceState::Unavailable, format!("no verified kaspad served {what}: {e}")),
        None => SourceLost::new(SourceState::Unavailable, format!("no stable verified kaspad for {what} ({failed})")),
    })
}

/// One verified endpoint's answer to `getBlock(hash, include_transactions)` for an owed block (review 4918153567; #55
/// `complete=` predicate). Only the full body of exactly that block is an answer: a wrong hash, missing verbose data,
/// a header-only block, an empty body or a connected endpoint's error (e.g. an unknown block on a pruned or different
/// endpoint) is `Rejected`, so the next attempt asks another verified endpoint; a transport failure is `Transport`.
/// getBlock has no request error another endpoint would repeat (the hash is typed), so no error is deterministic here.
pub fn body_answer(hash: RpcHash, answer: Result<RpcBlock, String>, connected: bool) -> Result<RpcBlock, Attempt> {
    match answer {
        Ok(b) if b.header.hash == hash && b.verbose_data.is_some() && !body_unavailable(&b) => Ok(b),
        Ok(b) => Err(Attempt::Rejected(format!("served block {} for {hash} without its full body", b.header.hash))),
        Err(e) if connected => Err(Attempt::Rejected(e)),
        Err(e) => Err(Attempt::Transport(e)),
    }
}

/// One endpoint's answer in an `across_peers` operation: its configured index, and the answer it gave (`Ok`) or the
/// reason it refused (`Err`, another verified endpoint may answer).
pub type PeerAnswer<R> = (usize, Result<R, String>);

/// One request across distinct verified peers (review 4918394555). `pooled` asks the pool's connection; its transport
/// failures are retried as `with_failover` does. An answer it refused moves the request to each other configured
/// endpoint at most once, admitted on its own connection by `other(asked)` (`KaspadManager::admit_other`, the selection
/// `page_elsewhere` uses), excluding every endpoint already asked in this operation. The pool is shared by the raw walk
/// and acceptance and can hold several idle connections to the refusing endpoint; they are never asked again here,
/// and no endpoint is banned beyond this one request. Returns the first answer, or the last refusal once no other
/// verified endpoint is left (bounded by the configured endpoints).
pub async fn across_peers<R, P, PF, O, OF>(what: &str, mut pooled: P, mut other: O) -> Result<Result<R, String>, SourceLost>
where
    P: FnMut() -> PF,
    PF: Future<Output = Result<PeerAnswer<R>, Attempt>>,
    O: FnMut(Vec<usize>) -> OF,
    OF: Future<Output = Option<PeerAnswer<R>>>,
{
    let (first, answer) = with_failover(what, &mut pooled).await?;
    let mut refusal = match answer {
        Ok(r) => return Ok(Ok(r)),
        Err(e) => e,
    };
    let mut asked = vec![first];
    loop {
        warn!("{refusal} refused {what}; trying another verified endpoint");
        match other(asked.clone()).await {
            None => return Ok(Err(refusal)),
            Some((_, Ok(r))) => return Ok(Ok(r)),
            Some((endpoint, Err(e))) => {
                refusal = e;
                asked.push(endpoint);
            }
        }
    }
}

/// `across_peers` for the owed-block lookup: the first full body a verified endpoint serves, or `None` once every one
/// refused (the obligation stays and the page stays stopped, fail closed). A transport-only failure of the pool or no
/// admitted endpoint is a lost source.
pub async fn block_across_peers<P, PF, O, OF>(hash: RpcHash, pooled: P, other: O) -> Result<Option<RpcBlock>, SourceLost>
where
    P: FnMut() -> PF,
    PF: Future<Output = Result<(usize, Result<RpcBlock, String>, bool), Attempt>>,
    O: FnMut(Vec<usize>) -> OF,
    OF: Future<Output = Option<(usize, Result<RpcBlock, String>, bool)>>,
{
    // the pooled connection's transport failure is retried (`with_failover`); anything else that is not the full body
    // is a refusal, and so is a transport failure of a peer asked once (it stays excluded for this request)
    let classify =
        move |(endpoint, answer, connected): (usize, Result<RpcBlock, String>, bool)| match body_answer(hash, answer, connected) {
            Ok(b) => Ok((endpoint, Ok(b))),
            Err(Attempt::Transport(e)) => Err((endpoint, e)),
            Err(Attempt::Rejected(e)) | Err(Attempt::NoSource(Rejection { reason: e, .. })) => Ok((endpoint, Err(e))),
        };
    let (mut pooled, mut other) = (pooled, other);
    let answer = across_peers(
        "getBlock",
        || {
            let pending = pooled();
            async move { classify(pending.await?).map_err(|(_, e)| Attempt::Transport(e)) }
        },
        |asked| {
            let pending = other(asked);
            async move { pending.await.map(|a| classify(a).unwrap_or_else(|(endpoint, e)| (endpoint, Err(e)))) }
        },
    )
    .await?;
    Ok(answer.ok())
}

/// The walk's source: the admitted connection pool (every connection verified on itself, I1.2), and the endpoints
/// that served the current page (`page_elsewhere`).
pub struct PoolSource(pub Pool<KaspadManager>, Vec<usize>);

impl PoolSource {
    pub fn new(pool: Pool<KaspadManager>) -> PoolSource {
        PoolSource(pool, vec![])
    }

    pub(crate) async fn node(&self) -> Result<Object<KaspadManager>, Attempt> {
        self.0.get().await.map_err(|e| match e {
            PoolError::Backend(r) => Attempt::NoSource(r),
            e => Attempt::NoSource(Rejection::new(SourceState::Unavailable, e)),
        })
    }
}

impl RawSource for PoolSource {
    async fn page(&mut self, low: RpcHash) -> Result<GetBlocksResponse, SourceLost> {
        let pool = self.0.clone();
        let answer = across_peers(
            "getBlocks",
            || async {
                let node = self.node().await?;
                let endpoint = pool.manager().endpoint(&node);
                match node.get_blocks(Some(low), true, true).await {
                    Ok(page) => Ok((endpoint, Ok((endpoint, page)))),
                    Err(e) if node.is_connected() => {
                        // e.g. this node does not know the in-memory low hash: another verified endpoint is asked next
                        pool.manager().retire(&node);
                        let node = Object::take(node);
                        node.client.disconnect().await.ok();
                        Ok((endpoint, Err(format!("kaspad {} (epoch {}): {e}", node.host, node.epoch))))
                    }
                    Err(e) => Err(Attempt::Transport(format!("kaspad {}: {e}", node.host))),
                }
            },
            |asked| {
                let pool = pool.clone();
                async move {
                    let node = pool.manager().admit_other(&asked).await.ok()?;
                    let endpoint = pool.manager().endpoint(&node);
                    let page = node.get_blocks(Some(low), true, true).await;
                    node.client.disconnect().await.ok();
                    Some((
                        endpoint,
                        page.map(|p| (endpoint, p)).map_err(|e| format!("kaspad {} (epoch {}): {e}", node.host, node.epoch)),
                    ))
                }
            },
        )
        .await?;
        match answer {
            Ok((endpoint, page)) => {
                self.1 = vec![endpoint];
                Ok(page)
            }
            Err(e) => Err(SourceLost::new(SourceState::Unavailable, format!("no verified kaspad served getBlocks: {e}"))),
        }
    }

    async fn page_elsewhere(&mut self, low: RpcHash) -> Result<Option<GetBlocksResponse>, SourceLost> {
        // every other endpoint at most once per page: admitted on its own connection, asked once, then dropped; an
        // endpoint that is not admitted or fails the request is skipped (the pool's own failover still applies)
        loop {
            let node = match self.0.manager().admit_other(&self.1).await {
                Ok(node) => node,
                Err(r) => {
                    info!("No other verified kaspad serves the missing body ({r})");
                    return Ok(None);
                }
            };
            self.1.push(self.0.manager().endpoint(&node));
            let page = node.get_blocks(Some(low), true, true).await;
            node.client.disconnect().await.ok();
            match page {
                Ok(page) => return Ok(Some(page)),
                Err(e) => warn!("kaspad {} (epoch {}) did not serve getBlocks: {e}", node.host, node.epoch),
            }
        }
    }

    async fn block(&mut self, hash: RpcHash) -> Result<Option<RpcBlock>, SourceLost> {
        // the pooled connection first (it stays pooled: lacking one body does not make it ineligible), then each other
        // verified endpoint once (`across_peers`)
        let pool = self.0.clone();
        block_across_peers(
            hash,
            || async {
                let node = self.node().await?;
                let answer = node.get_block(hash, true).await.map_err(|e| format!("kaspad {} (epoch {}): {e}", node.host, node.epoch));
                Ok((pool.manager().endpoint(&node), answer, node.is_connected()))
            },
            |asked| {
                let pool = pool.clone();
                async move {
                    let node = pool.manager().admit_other(&asked).await.ok()?;
                    let answer =
                        node.get_block(hash, true).await.map_err(|e| format!("kaspad {} (epoch {}): {e}", node.host, node.epoch));
                    let connected = node.is_connected();
                    node.client.disconnect().await.ok();
                    Some((pool.manager().endpoint(&node), answer, connected))
                }
            },
        )
        .await
    }

    async fn first_tip(&mut self) -> Result<Option<RpcHash>, SourceLost> {
        with_failover("getBlockDagInfo", || async {
            let node = self.node().await?;
            match node.get_block_dag_info().await {
                Ok(info) => Ok(info.tip_hashes.first().copied()),
                Err(_) if node.is_connected() => Ok(None), // an error answer names no tip (Python reads tipHashes [])
                Err(e) => Err(Attempt::Transport(format!("kaspad {}: {e}", node.host))),
            }
        })
        .await
    }
}

/// The raw loop's bounds (Python `BlocksProcessor` constants). A staged block is stored at the first poll that finds
/// nothing new or once it waited `max_queue`, so within `max_queue + idle_poll + cluster_wait` (plus RPC time),
/// whatever the traffic; nothing waits for acceptance or for a later block (F16, B08, Tβ01).
#[derive(Clone, Copy, Debug)]
pub struct RawTiming {
    /// The most blocks one transaction stores.
    pub cluster_initial: usize,
    /// At the tip, the fewest blocks for which a page is stored without waiting for the next one.
    pub cluster_synced: usize,
    pub idle_poll: Duration,
    pub cluster_wait: Duration,
    pub max_queue: Duration,
    /// A cluster is also stored once its staged transactions reach this many estimated bytes: 3600 full pq-devnet
    /// blocks (2,000,000 mass, one mass per byte) would otherwise be gigabytes in memory and in one SQL transaction.
    pub cluster_bytes: usize,
}

impl Default for RawTiming {
    fn default() -> RawTiming {
        RawTiming {
            cluster_initial: 180 * 20,
            cluster_synced: 5,
            idle_poll: Duration::from_secs(2),
            cluster_wait: Duration::from_secs(4),
            max_queue: Duration::from_secs(10),
            cluster_bytes: 256 << 20,
        }
    }
}

async fn store(
    cluster: &mut RawCluster,
    walk: &mut RawWalk,
    database: &KaspaDbClient,
    epoch: Epoch,
    reported: &mut BTreeSet<RpcHash>,
) -> Result<(), RawError> {
    if cluster.is_empty() {
        return Ok(());
    }
    let done = cluster.commit(database, epoch).await?;
    let last = cluster.blocks.last().map(|b| b.timestamp).unwrap_or_default();
    info!(
        "Stored {} blocks ({} re-fetched), {} new transactions, {} new appearances. Last block: {}",
        done.blocks,
        done.refetched,
        done.new_transactions,
        done.new_appearances,
        chrono::DateTime::from_timestamp_millis(last).map(|t| t.to_string()).unwrap_or_default()
    );
    reported.retain(|g| !cluster.has_body(&g.to_string())); // the commit removed them from the durable owed set
    walk.remember(cluster.blocks.iter().map(|b| b.hash.as_str()));
    *cluster = RawCluster::default(); // acknowledged only after the commit
    Ok(())
}

/// The raw loop (Python `BlocksProcessor.loop` with `blockiter`'s pauses) from `walk`'s start. Stages every walked
/// block and stores a full cluster, a partial one at an idle or gap poll, or once its oldest block waited
/// `max_queue`. A lost source or a transient database failure drops the staged cluster (it is fetched again from the
/// durable cursor) and returns it; a stop request stores the staged cluster and returns `Ok`, also while a page
/// request is in flight. A refused observation or an invariant violation of a write is fatal. `wake` is notified after every commit and at every idle or gap poll, so
/// acceptance retries the stored prefix without waiting for a later block (Python `on_commited`; F31, B08).
/// `epoch` is the writer epoch `walk`'s start was read under: the walk's staged cluster and its memory of stored
/// blocks are derived from the database in that epoch, so every write of the walk is fenced against it. Once the
/// writer lock was taken again (another writer may have reset the index meanwhile) its writes are refused as
/// transient, and the caller starts a new walk from the durable cursor (`raw_pass`).
#[allow(clippy::too_many_arguments)]
pub async fn run_raw<S: RawSource>(
    source: &mut S,
    walk: &mut RawWalk,
    database: &KaspaDbClient,
    epoch: Epoch,
    mapper: &KaspaDbMapper,
    signal: &SignalHandler,
    timing: RawTiming,
    wake: &Notify,
) -> Result<(), RawError> {
    // the owed blocks loaded from RAW_GAP_KEY are durable already: each leaves it when its body commits
    let (mut cluster, mut reported) = (RawCluster::default(), walk.owed().iter().copied().collect::<BTreeSet<_>>());
    loop {
        let mut stop = signal.subscribe();
        if signal.is_shutdown() {
            return store(&mut cluster, walk, database, epoch, &mut reported).await;
        }
        let bodies = StoredBodies { cluster: &cluster, database };
        let next = tokio::select! {
            page = walk.next(source, &bodies) => Some(page),
            _ = stop.recv() => None, // the in-flight request is dropped; nothing of it was staged
        };
        let Some(page) = next else { return store(&mut cluster, walk, database, epoch, &mut reported).await };
        let page = page?; // a lost source: the staged cluster is dropped with this call
        // Every owed block is durable before any block of this page is committed (review 4917516174: an interruption
        // between the page's raw commits must not lose a missing body). Owed blocks are only added here; one leaves the
        // durable set when its body commits (`RawCluster::commit`), or here once a body stored earlier proved it.
        let new: Vec<RpcHash> = walk.owed().iter().filter(|h| !reported.contains(*h)).copied().collect();
        let handed: HashSet<RpcHash> = page.blocks.iter().filter(|b| !body_unavailable(b)).map(|b| b.header.hash).collect();
        let proved: Vec<RpcHash> = reported
            .iter()
            .filter(|h| !walk.owed().contains(*h) && !handed.contains(*h) && !cluster.has_body(&h.to_string()))
            .copied()
            .collect();
        if !new.is_empty() || !proved.is_empty() {
            for block in &new {
                warn!("Block {block} is served without its body; raw ingestion waits at the verified boundary for it");
            }
            let names = |v: &[RpcHash]| v.iter().map(|h| h.to_string()).collect::<Vec<_>>();
            report_raw_gaps(database, &names(&new), &names(&proved), epoch).await?;
            reported.extend(new);
            proved.iter().for_each(|h| {
                reported.remove(h);
            });
        }
        // every block of the page is staged already (or the walk stored it, so it is not handed out): nothing new
        let nothing_new = page.blocks.iter().all(|b| cluster.has_block(&b.header.hash.to_string()));
        for block in &page.blocks {
            cluster.add_block(mapper, block).map_err(RawError::Fatal)?;
            if cluster.len() >= timing.cluster_initial
                || cluster.bytes >= timing.cluster_bytes
                || cluster.queued_at.is_some_and(|t| t.elapsed() >= timing.max_queue)
            {
                store(&mut cluster, walk, database, epoch, &mut reported).await?;
                wake.notify_one();
            }
        }
        // at the tip a page is stored as soon as it was read, in one transaction: a page that grew while the index was
        // behind costs one commit, not one per `cluster_synced` blocks
        if walk.synced && cluster.len() >= timing.cluster_synced {
            store(&mut cluster, walk, database, epoch, &mut reported).await?;
            wake.notify_one();
        }
        if matches!(page.end, PageEnd::Idle | PageEnd::Gap(_)) || nothing_new {
            // nothing new (also a page of blocks this walk staged or stored already), or a missing body: store the
            // complete prefix now and let acceptance retry, then poll again
            store(&mut cluster, walk, database, epoch, &mut reported).await?;
            wake.notify_one();
            signal.pause(timing.idle_poll).await;
        }
        if walk.synced {
            signal.pause(timing.cluster_wait).await;
        }
    }
}

/// One raw pass from the durable state (Python `SourceFollower` start/reconnect): the writer epoch is taken first,
/// then the durable cursor is read and a new walk, remembering nothing, runs under that epoch. A pass that ends with
/// a transient failure, including a write refused because the writer lock was taken again, leaves nothing staged or
/// remembered; the caller recovers the lock and starts another pass.
pub async fn raw_pass<S: RawSource>(
    source: &mut S,
    database: &KaspaDbClient,
    mapper: &KaspaDbMapper,
    signal: &SignalHandler,
    timing: RawTiming,
    wake: &Notify,
) -> Result<(), RawError> {
    let epoch = database.epoch();
    let mut c = database.pool().acquire().await.map_err(|e| Failure::sql("index metadata cannot be read", e))?;
    let (start, anchor) = raw_start(&mut c).await?;
    // the bodies reported unavailable before (this or an earlier process) are still owed (#55 BlocksProcessor), every
    // one of them (review 4917516174)
    let owed = owed_blocks(get(&mut c, RAW_GAP_KEY).await?.as_deref())
        .iter()
        .map(|g| RpcHash::from_str(g).map_err(|e| RawError::Fatal(format!("invalid stored {RAW_GAP_KEY} entry {g}: {e}"))))
        .collect::<Result<Vec<_>, _>>()?;
    drop(c);
    let mut walk = RawWalk::new(start, anchor).owe(owed);
    run_raw(source, &mut walk, database, epoch, mapper, signal, timing, wake).await
}
