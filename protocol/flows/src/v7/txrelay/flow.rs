use crate::{
    flow_context::{FlowContext, RequestScope},
    flow_trait::Flow,
    flowcontext::transactions::MAX_INV_PER_TX_INV_MSG,
};
use kaspa_consensus_core::tx::{Transaction, TransactionId};
use kaspa_consensusmanager::ConsensusProxy;
use kaspa_core::{time::unix_now, warn};
use kaspa_mining::{
    P2pTxCountSample,
    errors::MiningManagerError,
    mempool::{
        errors::RuleError,
        tx::{Orphan, Priority, RbfPolicy},
    },
    model::tx_query::TransactionQuery,
};
use kaspa_p2p_lib::{
    IncomingRoute, Router,
    common::{DEFAULT_TIMEOUT, ProtocolError},
    dequeue, make_message,
    pb::{RequestTransactionsMessage, TransactionNotFoundMessage, kaspad_message::Payload},
};
use std::sync::Arc;
use tokio::time::timeout;

pub(crate) const MAX_TPS_THRESHOLD: u64 = 3000;

// Match the mining manager's validation chunk count, while also bounding the body bytes.
const TRANSACTION_REQUEST_CHUNK_SIZE: usize = 250;
const TRANSACTION_BATCH_BYTE_BUDGET: usize = 8 * 1024 * 1024;

enum Response {
    Transaction(Transaction, usize),
    NotFound(TransactionId),
}

impl Response {
    fn transaction_id(&self) -> TransactionId {
        match self {
            Response::Transaction(tx, _) => tx.id(),
            Response::NotFound(id) => id.to_owned(),
        }
    }
}

/// Flow listening to InvTransactions messages, requests their corresponding transactions if they
/// are missing, adds them to the mempool and propagates them to the rest of the network.
pub struct RelayTransactionsFlow {
    ctx: FlowContext,
    router: Arc<Router>,
    /// A route specific for invs messages
    invs_route: IncomingRoute,
    /// A route for other messages such as Transaction and TransactionNotFound
    msg_route: IncomingRoute,

    /// Track the number of spam txs coming from this peer
    spam_counter: u64,
}

/// Holds the state information for whether we will throttle tx relay or not
struct ThrottlingState {
    should_throttle: bool,
    last_checked_time: u64,
    curr_snapshot: P2pTxCountSample,
}

#[async_trait::async_trait]
impl Flow for RelayTransactionsFlow {
    fn router(&self) -> Option<Arc<Router>> {
        Some(self.router.clone())
    }

    async fn start(&mut self) -> Result<(), ProtocolError> {
        self.start_impl().await
    }
}

impl RelayTransactionsFlow {
    pub fn new(ctx: FlowContext, router: Arc<Router>, invs_route: IncomingRoute, msg_route: IncomingRoute) -> Self {
        Self { ctx, router, invs_route, msg_route, spam_counter: 0 }
    }

    pub fn invs_channel_size() -> usize {
        // TODO: reevaluate when the node is fully functional and later when the network tx rate increases
        // Note: in go-kaspad we have 10,000 for this channel combined with tx channel.
        4096
    }

    pub fn txs_channel_size() -> usize {
        TRANSACTION_REQUEST_CHUNK_SIZE
    }

    async fn start_impl(&mut self) -> Result<(), ProtocolError> {
        // trace!("Starting relay transactions flow with {}", self.router.identity());
        let mut throttling_state = ThrottlingState {
            should_throttle: false,
            last_checked_time: unix_now(),
            curr_snapshot: self.ctx.mining_manager().clone().p2p_tx_count_sample(),
        };

        loop {
            let now = unix_now();
            if now > 10000 + throttling_state.last_checked_time {
                let next_snapshot = self.ctx.mining_manager().clone().p2p_tx_count_sample();
                check_tx_throttling(&mut throttling_state, next_snapshot);
                throttling_state.last_checked_time = now;
            }

            // Loop over incoming block inv messages
            let msg = dequeue!(self.invs_route, Payload::InvTransactions)?;
            // trace!("Receive an inv message from {} with {} transaction ids", self.router.identity(), msg.ids.len());

            // Bound the item count before converting (and allocating) the ids.
            ensure_tx_id_count_within_limit(msg.ids.len(), "Number of invs in tx inv message is over the limit")?;
            let inv: Vec<TransactionId> = msg.try_into()?;

            let session = self.ctx.consensus().unguarded_session();

            // Transaction relay is disabled if the node is out of sync
            if !self.ctx.is_nearly_synced(&session).await {
                continue;
            }

            let mut requests =
                self.select_transactions(inv, throttling_state.should_throttle, &throttling_state.curr_snapshot).await.into_iter();
            loop {
                let chunk: Vec<_> = requests.by_ref().take(TRANSACTION_REQUEST_CHUNK_SIZE).collect();
                if chunk.is_empty() {
                    break;
                }
                self.router
                    .enqueue(make_message!(
                        Payload::RequestTransactions,
                        RequestTransactionsMessage { ids: chunk.iter().map(|x| x.req.into()).collect() }
                    ))
                    .await?;
                self.receive_transactions(&session, chunk, throttling_state.should_throttle).await?;
            }
            // Keep the existing opportunity to flush queued IDs even when no new transactions were requested.
            self.ctx.broadcast_transactions(std::iter::empty(), throttling_state.should_throttle).await;
        }
    }

    async fn select_transactions(
        &self,
        transaction_ids: Vec<TransactionId>,
        should_throttle: bool,
        curr_snapshot: &P2pTxCountSample,
    ) -> Vec<RequestScope<TransactionId>> {
        // Build a vector with the transaction ids unknown in the mempool and not already requested
        // by another peer
        let transaction_ids = self.ctx.mining_manager().clone().unknown_transactions(transaction_ids).await;
        let mut requests = Vec::new();
        let snapshot_delta = curr_snapshot - &self.ctx.mining_manager().clone().p2p_tx_count_sample();

        // To reduce the P2P TPS to below the threshold, we need to request up to a max of
        // whatever the balances overage. If MAX_TPS_THRESHOLD is 3000 and the current TPS is 4000,
        // then we can only request up to 2000 (MAX - (4000 - 3000)) to average out into the threshold.
        let curr_p2p_tps = 1000 * snapshot_delta.low_priority_tx_counts / (snapshot_delta.elapsed_time.as_millis().max(1) as u64);
        let overage = if should_throttle && curr_p2p_tps > MAX_TPS_THRESHOLD { curr_p2p_tps - MAX_TPS_THRESHOLD } else { 0 };

        let limit = MAX_TPS_THRESHOLD.saturating_sub(overage);

        for transaction_id in transaction_ids {
            if let Some(req) = self.ctx.try_adding_transaction_request(transaction_id) {
                requests.push(req);
            }

            if should_throttle && requests.len() >= limit as usize {
                break;
            }
        }

        requests
    }

    /// Returns the next Transaction or TransactionNotFound message in msg_route,
    /// returning only one of the message types at a time.
    async fn read_response(&mut self) -> Result<Response, ProtocolError> {
        match timeout(DEFAULT_TIMEOUT, self.msg_route.recv()).await {
            Ok(op) => {
                if let Some(msg) = op {
                    match msg.payload {
                        Some(Payload::Transaction(payload)) => {
                            // The router has already checked the individual body before queueing it.
                            let size = payload.relay_memory_size();
                            Ok(Response::Transaction(payload.try_into()?, size))
                        }
                        Some(Payload::TransactionNotFound(payload)) => Ok(Response::NotFound(payload.try_into()?)),
                        _ => Err(ProtocolError::UnexpectedMessage(
                            stringify!(Payload::Transaction | Payload::TransactionNotFound),
                            msg.payload.as_ref().map(|v| v.into()),
                        )),
                    }
                } else {
                    Err(ProtocolError::ConnectionClosed)
                }
            }
            Err(_) => {
                // One reason this may happen is the invs_route being full and preventing
                // the router from routing other incoming messages
                Err(ProtocolError::Timeout(DEFAULT_TIMEOUT))
            }
        }
    }

    async fn receive_transactions(
        &mut self,
        consensus: &ConsensusProxy,
        requests: Vec<RequestScope<TransactionId>>,
        should_throttle: bool,
    ) -> Result<(), ProtocolError> {
        let mut transactions: Vec<Transaction> = Vec::with_capacity(requests.len());
        let mut batch_bytes = 0;
        for request in requests {
            let response = self.read_response().await?;
            let transaction_id = response.transaction_id();
            if transaction_id != request.req {
                return Err(ProtocolError::OtherOwned(format!(
                    "requested transaction id {} but got transaction {}",
                    request.req, transaction_id
                )));
            }
            if let Response::Transaction(transaction, size) = response {
                if batch_bytes + size > TRANSACTION_BATCH_BYTE_BUDGET {
                    self.validate_transactions(consensus, std::mem::take(&mut transactions), should_throttle).await?;
                    batch_bytes = 0;
                }
                batch_bytes += size;
                transactions.push(transaction);
            }
        }
        self.validate_transactions(consensus, transactions, should_throttle).await
    }

    async fn validate_transactions(
        &mut self,
        consensus: &ConsensusProxy,
        transactions: Vec<Transaction>,
        should_throttle: bool,
    ) -> Result<(), ProtocolError> {
        if transactions.is_empty() {
            return Ok(());
        }
        let insert_results = self
            .ctx
            .mining_manager()
            .clone()
            .validate_and_insert_transaction_batch(consensus, transactions, Priority::Low, Orphan::Allowed, RbfPolicy::Allowed)
            .await;

        process_transaction_results(&insert_results, &mut self.spam_counter, self.router.as_ref(), |accepted_ids| {
            self.ctx.broadcast_transactions(accepted_ids, should_throttle)
        })
        .await
    }
}

/// Queue every transaction inserted by this validation batch before reporting a peer error.
/// Validation may return successes after an invalid result, and those transactions are already in the mempool.
async fn process_transaction_results<F, Fut>(
    results: &[Result<Arc<Transaction>, MiningManagerError>],
    spam_counter: &mut u64,
    peer: &impl std::fmt::Display,
    announce: F,
) -> Result<(), ProtocolError>
where
    F: FnOnce(Vec<TransactionId>) -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    let mut accepted_ids = Vec::new();
    let mut invalid_transaction = None;
    for result in results {
        match result {
            Ok(tx) => accepted_ids.push(tx.id()),
            Err(MiningManagerError::MempoolError(RuleError::RejectInvalid(transaction_id))) => {
                invalid_transaction.get_or_insert(*transaction_id);
            }
            Err(MiningManagerError::MempoolError(RuleError::RejectNonStandard(..))) => {
                *spam_counter += 1;
                if spam_counter.is_multiple_of(100) {
                    kaspa_core::warn!("Peer {} has shared {} spam/non-standard txs ({:?})", peer, spam_counter, result);
                }
            }
            Err(_) => {}
        }
    }
    if !accepted_ids.is_empty() {
        announce(accepted_ids).await;
    }
    match invalid_transaction {
        Some(transaction_id) => Err(ProtocolError::MisbehavingPeer(format!("rejected invalid transaction {}", transaction_id))),
        None => Ok(()),
    }
}

// Flow listening to RequestTransactions messages, responding with the requested
// transactions if those are in the mempool.
// Missing transactions would be ignored
pub struct RequestTransactionsFlow {
    ctx: FlowContext,
    router: Arc<Router>,
    incoming_route: IncomingRoute,
}

#[async_trait::async_trait]
impl Flow for RequestTransactionsFlow {
    fn router(&self) -> Option<Arc<Router>> {
        Some(self.router.clone())
    }

    async fn start(&mut self) -> Result<(), ProtocolError> {
        self.start_impl().await
    }
}

impl RequestTransactionsFlow {
    pub fn new(ctx: FlowContext, router: Arc<Router>, incoming_route: IncomingRoute) -> Self {
        Self { ctx, router, incoming_route }
    }

    async fn start_impl(&mut self) -> Result<(), ProtocolError> {
        loop {
            let msg = dequeue!(self.incoming_route, Payload::RequestTransactions)?;
            ensure_tx_id_count_within_limit(msg.ids.len(), "Number of tx ids in request transactions message is over the limit")?;
            let tx_ids: Vec<_> = msg.try_into()?;
            for transaction_id in tx_ids {
                if let Some(mutable_tx) =
                    self.ctx.mining_manager().clone().get_transaction(transaction_id, TransactionQuery::TransactionsOnly).await
                {
                    // trace!("Send transaction {} to {}", mutable_tx.id(), self.router.identity());
                    self.router.enqueue(make_message!(Payload::Transaction, (&*mutable_tx.tx).into())).await?;
                } else {
                    // trace!("Send transaction id {} not found to {}", transaction_id, self.router.identity());
                    self.router
                        .enqueue(make_message!(
                            Payload::TransactionNotFound,
                            TransactionNotFoundMessage { id: Some(transaction_id.into()) }
                        ))
                        .await?;
                }
            }
        }
    }
}

/// Reject oversized transaction-id lists before their conversion allocates a second vector.
fn ensure_tx_id_count_within_limit(count: usize, message: &'static str) -> Result<(), ProtocolError> {
    if count > MAX_INV_PER_TX_INV_MSG { Err(ProtocolError::Other(message)) } else { Ok(()) }
}

/// If in the last 10 seconds we exceeded the TPS threshold, we will throttle tx relay
fn check_tx_throttling(throttling_state: &mut ThrottlingState, next_snapshot: P2pTxCountSample) {
    let snapshot_delta = &next_snapshot - &throttling_state.curr_snapshot;

    throttling_state.curr_snapshot = next_snapshot;

    if snapshot_delta.low_priority_tx_counts > 0 {
        let tps = 1000 * snapshot_delta.low_priority_tx_counts / snapshot_delta.elapsed_time.as_millis().max(1) as u64;
        if !throttling_state.should_throttle && tps > MAX_TPS_THRESHOLD {
            warn!("P2P tx relay threshold exceeded. Throttling relay. Current: {}, Max: {}", tps, MAX_TPS_THRESHOLD);
            throttling_state.should_throttle = true;
        } else if throttling_state.should_throttle && tps < MAX_TPS_THRESHOLD / 2 {
            warn!("P2P tx relay threshold back to normal. Current: {}, Max: {}", tps, MAX_TPS_THRESHOLD);
            throttling_state.should_throttle = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn create_snapshot(low_priority_tx_counts: u64, elapsed_time: u64) -> P2pTxCountSample {
        P2pTxCountSample { low_priority_tx_counts, elapsed_time: Duration::from_millis(elapsed_time) }
    }

    fn relay_transaction(lock_time: u64) -> Arc<Transaction> {
        Arc::new(Transaction::new(0, vec![], vec![], lock_time, kaspa_consensus_core::subnets::SUBNETWORK_ID_NATIVE, 0, vec![]))
    }

    #[tokio::test]
    async fn completed_validation_batch_is_announced_before_next_receive_fails() {
        let transactions = [relay_transaction(1), relay_transaction(2)];
        let expected = transactions.iter().map(|tx| tx.id()).collect::<Vec<_>>();
        let mut announced = Vec::new();
        let mut spam_counter = 0;
        let result: Result<(), ProtocolError> = async {
            // A completed request chunk or byte-budget flush uses this same validation boundary.
            let results = transactions.into_iter().map(Ok).collect::<Vec<_>>();
            process_transaction_results(&results, &mut spam_counter, &"peer", |ids| async {
                announced.extend(ids);
            })
            .await?;
            // The next response can fail after the accepted transactions have entered the mempool.
            Err(ProtocolError::ConnectionClosed)
        }
        .await;
        assert!(matches!(result, Err(ProtocolError::ConnectionClosed)));
        assert_eq!(announced, expected);
    }

    #[tokio::test]
    async fn invalid_batch_result_announces_successes_on_both_sides_of_error() {
        let first = relay_transaction(1);
        let last = relay_transaction(2);
        let expected = vec![first.id(), last.id()];
        let invalid_id = relay_transaction(3).id();
        let results = vec![Ok(first), Err(MiningManagerError::MempoolError(RuleError::RejectInvalid(invalid_id))), Ok(last)];
        let mut announced = Vec::new();
        let mut spam_counter = 0;
        let result = process_transaction_results(&results, &mut spam_counter, &"peer", |ids| async {
            announced.extend(ids);
        })
        .await;
        assert!(matches!(result, Err(ProtocolError::MisbehavingPeer(_))));
        assert_eq!(announced, expected);
    }

    #[test]
    fn transaction_id_message_limits_are_checked_before_conversion() {
        const INV_ERROR: &str = "Number of invs in tx inv message is over the limit";
        const REQUEST_ERROR: &str = "Number of tx ids in request transactions message is over the limit";

        assert!(ensure_tx_id_count_within_limit(MAX_INV_PER_TX_INV_MSG, INV_ERROR).is_ok());
        assert!(matches!(
            ensure_tx_id_count_within_limit(MAX_INV_PER_TX_INV_MSG + 1, INV_ERROR),
            Err(ProtocolError::Other(INV_ERROR))
        ));
        assert!(ensure_tx_id_count_within_limit(MAX_INV_PER_TX_INV_MSG, REQUEST_ERROR).is_ok());
        assert!(matches!(
            ensure_tx_id_count_within_limit(MAX_INV_PER_TX_INV_MSG + 1, REQUEST_ERROR),
            Err(ProtocolError::Other(REQUEST_ERROR))
        ));
    }

    #[test]
    fn test_check_tx_throttling() {
        let mut elapsed_time = 0; // in milliseconds
        let mut p2p_tx_counts = 0;
        let mut throttling_state = ThrottlingState {
            should_throttle: false,
            last_checked_time: 0,
            curr_snapshot: create_snapshot(p2p_tx_counts, elapsed_time),
        };

        // Below threshold
        p2p_tx_counts += MAX_TPS_THRESHOLD / 3;
        elapsed_time += 1000;
        check_tx_throttling(&mut throttling_state, create_snapshot(p2p_tx_counts, elapsed_time));
        assert!(!throttling_state.should_throttle);

        // Still below threshold
        p2p_tx_counts += MAX_TPS_THRESHOLD;
        elapsed_time += 1000;
        check_tx_throttling(&mut throttling_state, create_snapshot(p2p_tx_counts, elapsed_time));
        assert!(!throttling_state.should_throttle);

        // Go above threshold. Note, this is not sensitive to tight bounds and can allow for up to (bps - 1) in excess of threshold
        // before triggering throttling.
        p2p_tx_counts += MAX_TPS_THRESHOLD + 1;
        elapsed_time += 1000;
        check_tx_throttling(&mut throttling_state, create_snapshot(p2p_tx_counts, elapsed_time));
        assert!(throttling_state.should_throttle);

        // Go below threshold but not enough to stop throttling
        // (need to be below threshold / 2 to stop throttling)
        p2p_tx_counts += MAX_TPS_THRESHOLD / 2;
        elapsed_time += 1000;
        check_tx_throttling(&mut throttling_state, create_snapshot(p2p_tx_counts, elapsed_time));
        assert!(throttling_state.should_throttle);

        // Go below threshold to stop throttling
        p2p_tx_counts += (MAX_TPS_THRESHOLD - 1) / 2;
        elapsed_time += 1000;
        check_tx_throttling(&mut throttling_state, create_snapshot(p2p_tx_counts, elapsed_time));
        assert!(!throttling_state.should_throttle);
    }
}
