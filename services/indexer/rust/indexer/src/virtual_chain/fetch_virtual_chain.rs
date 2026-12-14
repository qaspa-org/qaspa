//! Qaspa: the selected-chain request (I3.1; F31-F33, B10). One request from the durable cursor on one verified
//! connection, V2 `Full` with no confirmation distance (I0.4). Upstream's poller advanced its start hash when it sent a
//! response, dropped removal-only answers and widened a dynamic tip distance; none of that is kept. The answer is
//! returned whole (an error answer included) for the one acceptance transaction to check against the durable cursor.
use crate::blocks::fetch_blocks::{Attempt, PoolSource, RawError, SourceLost, with_failover};
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_rpc_core::{GetVirtualChainFromBlockV2Response, RpcDataVerbosityLevel, RpcHash};
use log::{info, warn};
use simply_kaspa_database::client::KaspaDbClient;
use simply_kaspa_database::failure::Failure;
use std::future::Future;
use std::str::FromStr;

/// One added chain block with the transactions it accepts, in node order, each with the payload V2 serves for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AcceptingBlock {
    pub hash: String,
    pub transactions: Vec<(String, Option<Vec<u8>>)>,
}

/// A selected-chain delta relative to the start it was requested from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChainDelta {
    pub removed: Vec<String>,
    pub added: Vec<String>,
    pub accepted: Vec<AcceptingBlock>,
    /// A chain block or accepted transaction came without its hash/ID: the answer cannot be checked (Python
    /// `acceptance_data_incomplete`), never treated as empty.
    pub malformed: bool,
}

impl ChainDelta {
    pub fn from_v2(r: &GetVirtualChainFromBlockV2Response) -> ChainDelta {
        let hex = |h: &RpcHash| h.to_string();
        let mut malformed = false;
        let accepted = r
            .chain_block_accepted_transactions
            .iter()
            .map(|b| AcceptingBlock {
                hash: b.chain_block_header.hash.as_ref().map(hex).unwrap_or_else(|| {
                    malformed = true;
                    String::new()
                }),
                transactions: b
                    .accepted_transactions
                    .iter()
                    .map(|t| match t.verbose_data.as_ref().and_then(|v| v.transaction_id) {
                        Some(id) => (id.to_string(), t.payload.clone()),
                        None => {
                            malformed = true;
                            (String::new(), None)
                        }
                    })
                    .collect(),
            })
            .collect();
        ChainDelta {
            removed: r.removed_chain_block_hashes.iter().map(hex).collect(),
            added: r.added_chain_block_hashes.iter().map(hex).collect(),
            accepted,
            malformed,
        }
    }

    /// Chain blocks were removed and none added: the start itself is removed, so this alone moves nothing (A4).
    pub fn removal_only(&self) -> bool {
        !self.removed.is_empty() && self.added.is_empty() && !self.malformed
    }
}

/// A verified node's answer: the delta, or the error it answered with (unknown start, transitional IBD, ...), which is
/// not an empty delta (I0.4 (d)).
pub type ChainAnswer = Result<ChainDelta, String>;

/// The selected-chain call, answered by one verified connection.
pub trait ChainSource: Send {
    fn chain_from(&mut self, start: RpcHash) -> impl Future<Output = Result<ChainAnswer, SourceLost>> + Send;
}

impl ChainSource for PoolSource {
    async fn chain_from(&mut self, start: RpcHash) -> Result<ChainAnswer, SourceLost> {
        with_failover("getVirtualChainFromBlockV2", || async {
            let node = self.node().await?;
            // no min_confirmation_count: upstream's tip distance withheld the newest chain blocks (I0.4, F46)
            match node.get_virtual_chain_from_block_v2(start, Some(RpcDataVerbosityLevel::Full), None).await {
                Ok(r) => Ok(Ok(ChainDelta::from_v2(&r))),
                // an answer of this verified node (Python: the response error, no failover for this request)
                Err(e) if node.is_connected() => Ok(Err(format!("kaspad {} (epoch {}): {e}", node.host, node.epoch))),
                Err(e) => Err(Attempt::Transport(format!("kaspad {}: {e}", node.host))),
            }
        })
        .await
    }
}

/// The stored selected parent of a stored block (`blocks.selected_parent_hash`), the stored side of the A4 proof.
pub trait StoredChain {
    fn selected_parent(&self, hash: &str) -> impl Future<Output = Result<Option<String>, Failure>> + Send;
}

/// The applied selected chain of the index: a stored chain block's selected parent.
pub struct DbChain<'a>(pub &'a KaspaDbClient);

impl StoredChain for DbChain<'_> {
    async fn selected_parent(&self, hash: &str) -> Result<Option<String>, Failure> {
        sqlx::query_scalar("SELECT selected_parent_hash FROM blocks WHERE hash = $1 AND is_chain_block")
            .bind(hash)
            .fetch_optional(self.0.pool())
            .await
            .map(Option::flatten)
            .map_err(|e| Failure::sql("index cannot be read", e))
    }
}

/// The delta from the durable cursor `start`.
///
/// A removal-only answer lists `start` itself as removed: retried from `start` it repeats, and its removals alone may
/// not change money (review A4). It is reconciled only by proof: its removed list must be exactly the stored
/// selected-parent chain from `start` down to a block A, and a second answer from A must remove nothing (A is on the
/// node's selected chain) and add chain blocks. A is a proved common ancestor, not an applied cursor: the result is
/// one transition from `start` (the removed suffix of the exact stored state plus the new prefix), applied and
/// committed against the unchanged durable cursor. Without that proof the removal-only answer is returned as it is:
/// acceptance keeps money and cursor and reports the gap.
pub async fn fetch_delta<S: ChainSource, C: StoredChain>(source: &mut S, stored: &C, start: RpcHash) -> Result<ChainAnswer, RawError> {
    let first = source.chain_from(start).await?;
    let Ok(delta) = &first else { return Ok(first) };
    if !delta.removal_only() {
        return Ok(first);
    }
    let mut cur = start.to_string();
    for removed in &delta.removed {
        if *removed != cur {
            warn!("Removal-only selected-chain answer from {start} does not match the stored chain at {removed}");
            return Ok(first);
        }
        match stored.selected_parent(removed).await? {
            Some(parent) => cur = parent,
            None => return Ok(first),
        }
    }
    let Ok(ancestor) = RpcHash::from_str(&cur) else { return Ok(first) };
    match source.chain_from(ancestor).await? {
        Ok(next) if next.removed.is_empty() && !next.added.is_empty() && !next.malformed => {
            info!("Removal-only answer from {start}: reconciled through the proved common ancestor {ancestor}");
            Ok(Ok(ChainDelta { removed: delta.removed.clone(), added: next.added, accepted: next.accepted, malformed: false }))
        }
        _ => {
            warn!("Removal-only answer from {start}: {ancestor} is not proved on the selected chain; nothing is applied");
            Ok(first)
        }
    }
}
