//!
//! The native Stage B payment path (P1-05–P1-07): compact PQ payment keys from the wallet's verified inventory,
//! balance and discovery from the connected node, and ordinary sends whose original signed bytes are durable before
//! they are first submitted.
//!
//! Every operation goes through the wallet's one storage writer ([`LocalStore`]) and its authenticated snapshot; the
//! node is queried directly over RPC. Transactions are built by the existing [`Generator`] (compact PQ mode) and
//! signed by Core's [`PqPaymentSigner`]. Nothing here signs, prices or encodes on its own.
//!

use crate::imports::*;
use crate::storage::local::interface::LocalStore;
use crate::storage::payment_keys::{
    ChainAcceptance, NodeEvidence, OperationChain, OperationState, PaymentKeyInventory, PaymentOperation, ReservedInput,
};
use crate::tx::{Fees, Generator, GeneratorSettings, PaymentDestination, PaymentOutput, PqPaymentSigner, SignerT};
use kaspa_consensus_core::config::params::PqProfile;
use kaspa_consensus_core::mass::pq_standard_max_inputs;
use kaspa_consensus_core::tx::Transaction;
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_rpc_core::{RpcScriptVersionCursor, RpcUtxosByAddressesEntry};
use kaspa_txscript::extract_pq_commitment;
use kaspa_wallet_keys::pq_payment_derivation::{PQ_ROOT_DERIVATION_VERSION, PqRootContext};
use kaspa_wrpc_client::KaspaRpcClient;

/// The fee rate (sompi per gram of mass) the wallet pays; the confirmed `max_fee` bounds the result.
pub const PQ_FEE_RATE: f64 = 1.0;

/// A journal entry and a transient observation. The observation is never saved or restored.
#[derive(Clone, Debug)]
pub struct PqPaymentStatus {
    pub operation: PaymentOperation,
    /// True only if this call found current evidence of acceptance in the node's view.
    pub accepted_now: bool,
}

/// One owned output as the connected node reports it.
#[derive(Clone, Debug)]
pub struct PqUtxo {
    pub transaction_id: TransactionId,
    pub index: u32,
    pub amount: u64,
    pub address: Address,
    pub commitment: [u8; 32],
    pub block_daa_score: u64,
    pub is_coinbase: bool,
    /// spendable now under the chain's coinbase maturity rule
    pub mature: bool,
    /// held by an unfinished operation of this wallet
    pub reserved: bool,
}

/// The connected node's current view of every destination the wallet owns. Not a history, and not a proof of
/// completeness beyond that node's answer.
#[derive(Clone, Debug)]
pub struct PqBalance {
    pub virtual_daa_score: u64,
    /// destinations queried: every key, in every state
    pub destinations: usize,
    pub utxos: Vec<PqUtxo>,
}

impl PqBalance {
    pub fn total(&self) -> u64 {
        self.utxos.iter().map(|u| u.amount).sum()
    }

    /// mature and not reserved
    pub fn spendable(&self) -> u64 {
        self.utxos.iter().filter(|u| u.mature && !u.reserved).map(|u| u.amount).sum()
    }

    /// Says why a payment of `amount` cannot be covered: `total` alone would look like enough.
    fn insufficient(&self, amount: u64, spendable: u64) -> Error {
        let immature: u64 = self.utxos.iter().filter(|u| !u.mature).map(|u| u.amount).sum();
        let reserved: u64 = self.utxos.iter().filter(|u| u.mature && u.reserved).map(|u| u.amount).sum();
        let mut reason = format!("{amount} sompi needed, {spendable} spendable");
        if immature > 0 {
            reason += &format!(", {immature} in mining rewards that are not mature yet");
        }
        if reserved > 0 {
            reason += &format!(", {reserved} held by unfinished payments (see pq status)");
        }
        Error::PqInsufficientFunds(reason)
    }
}

/// The longest any single network step of `pq_watch` may take: a call that does not return (a connection half way
/// down, a node restarting) must not hold the watch past its deadline.
const WATCH_STEP_MS: u64 = 10_000;

/// Runs `step` for at most `WATCH_STEP_MS`, and never past `deadline` (but at least one second).
async fn bounded<T>(step: impl std::future::Future<Output = Result<T>>, deadline: u64, what: &str) -> Result<T> {
    use futures::{FutureExt, select};
    let budget = deadline.saturating_sub(now_ms()).clamp(1000, WATCH_STEP_MS);
    let mut step = Box::pin(step).fuse();
    select! {
        result = step => result,
        _ = workflow_core::task::sleep(std::time::Duration::from_millis(budget)).fuse() => {
            Err(Error::custom(format!("{what} did not return within {budget} ms")))
        }
    }
}

/// One window for stopping a temporary watch client. A stop still running after it gets a transport abort and one
/// more window; a client that has not stopped after both is reported, never waited for without bound.
const WATCH_CLEANUP_MS: u64 = 2_000;

/// Runs `stop` to completion in a task of its own and waits for it at most `2 * WATCH_CLEANUP_MS`, calling `abort`
/// once after the first window. The stop itself is never cancelled part way: `KaspaRpcClient::stop` marks its
/// background services stopped only at its very end, so a second stop after a cut-off first one could wait forever
/// for a service that already exited. A stop that outlives both windows keeps running and finishes on its own.
async fn stop_within_bound<A>(stop: impl std::future::Future<Output = Result<()>> + Send + 'static, abort: A) -> Result<()>
where
    A: FnOnce() -> Result<()>,
{
    use futures::{FutureExt, select};
    let (done, finished) = workflow_core::channel::oneshot::<Result<()>>();
    workflow_core::task::spawn(async move {
        let _ = done.send(stop.await).await;
    });
    let mut abort = Some(abort);
    let mut abort_error = None;
    for _ in 0..2 {
        select! {
            result = finished.recv().fuse() => {
                return result.map_err(|err| Error::custom(format!("watch client stop was lost: {err}")))?;
            }
            _ = workflow_core::task::sleep(std::time::Duration::from_millis(WATCH_CLEANUP_MS)).fuse() => {}
        }
        if let Some(abort) = abort.take() {
            abort_error = abort().err();
        }
    }
    Err(Error::custom(format!(
        "the temporary watch client did not stop within {} ms, even after a forced transport abort{}",
        2 * WATCH_CLEANUP_MS,
        abort_error.map(|e| format!(" (abort: {e})")).unwrap_or_default()
    )))
}

/// Runs `step` in a task of its own and waits for it at most `ms`. A step still running then is not cut off part way:
/// it finishes on its own.
async fn detached<T: Send + 'static>(
    step: impl std::future::Future<Output = Result<T>> + Send + 'static,
    ms: u64,
    what: &str,
) -> Result<T> {
    use futures::{FutureExt, select};
    let (done, finished) = workflow_core::channel::oneshot::<Result<T>>();
    workflow_core::task::spawn(async move {
        let _ = done.send(step.await).await;
    });
    select! {
        result = finished.recv().fuse() => result.map_err(|err| Error::custom(format!("{what} was lost: {err}")))?,
        _ = workflow_core::task::sleep(std::time::Duration::from_millis(ms)).fuse() => {
            Err(Error::custom(format!("{what} did not return within {ms} ms")))
        }
    }
}

/// The longest a temporary watch connection attempt may take, including the reconnect attempts the WebSocket client
/// makes by itself after a dropped socket.
const WATCH_CONNECT_MS: u64 = 3_000;

/// The most a [`stop_watch_client`] call may take: two stop windows, the connect window of a reconnect attempt that
/// was already under way, and two more stop windows if that attempt connected.
#[cfg(test)]
const WATCH_STOP_BOUND_MS: u64 = 4 * WATCH_CLEANUP_MS + WATCH_CONNECT_MS;

async fn stop_watch_client_once(watch: &Arc<KaspaRpcClient>) -> Result<()> {
    let client = watch.clone();
    stop_within_bound(async move { client.disconnect().await.map_err(|err| Error::custom(err.to_string())) }, || {
        watch.trigger_abort().map_err(|err| Error::custom(err.to_string()))
    })
    .await
}

/// Stops a temporary watch client: its transport, its reconnect loop and both background RPC services
/// (`KaspaRpcClient::disconnect`), within `WATCH_STOP_BOUND_MS`. Every end of a watch connection goes through here.
///
/// The WebSocket client reconnects a dropped socket by itself, whatever the connect strategy. `disconnect` stops
/// further attempts, but one already past that check still finishes: it fails within `WATCH_CONNECT_MS` (its task
/// ends), or it connects, and then it is stopped again. So after a lost transport (`transport_lost`, a disconnect
/// event, or not connected when the stop starts) or a first stop that failed, the client is watched for one connect
/// window. Whether the transport was lost is read before the stop: the stop's own disconnect event and closed socket
/// say nothing about a reconnect.
async fn stop_watch_client(watch: &Arc<KaspaRpcClient>, transport: &WatchTransport, transport_lost: bool) -> Result<()> {
    let reconnecting = transport_lost || transport.lost() || !watch.rpc_client().is_connected();
    let first = stop_watch_client_once(watch).await;
    if reconnecting || first.is_err() {
        let until = now_ms() + WATCH_CONNECT_MS;
        while now_ms() < until {
            if watch.rpc_client().is_connected() {
                let again = stop_watch_client_once(watch).await;
                return match (first, again) {
                    (Ok(()), again) => again,
                    (Err(first), Ok(())) => Err(first),
                    (Err(first), Err(again)) => Err(Error::custom(format!("{first}; after a reconnect: {again}"))),
                };
            }
            workflow_core::task::sleep(std::time::Duration::from_millis(20)).await;
        }
    }
    first
}

/// The transport events of one temporary watch connection, registered before it connects. The WebSocket client
/// reconnects a dropped socket by itself, to whatever answers at that URL, with no identity check: once it has
/// disconnected, the connection is never trusted again, even when it is connected again.
struct WatchTransport {
    events: workflow_core::channel::MultiplexerChannel<workflow_rpc::client::Ctl>,
    lost: std::sync::atomic::AtomicBool,
}

impl WatchTransport {
    fn new(watch: &KaspaRpcClient) -> Self {
        Self { events: watch.ctl_multiplexer().channel(), lost: Default::default() }
    }

    /// Whether the socket has disconnected at any time since the connection was opened. A notification relayed over a
    /// reconnected socket is queued only after the disconnect event, so checking this before applying it rejects it.
    fn lost(&self) -> bool {
        use std::sync::atomic::Ordering;
        while let Ok(event) = self.events.try_recv() {
            if matches!(event, workflow_rpc::client::Ctl::Disconnect) {
                self.lost.store(true, Ordering::SeqCst);
            }
        }
        self.lost.load(Ordering::SeqCst)
    }
}

/// A failed watch setup stops its client and keeps the setup error visible, with any cleanup failure appended.
async fn stop_after_watch_error<T>(watch: &Arc<KaspaRpcClient>, transport: &WatchTransport, error: Error) -> Result<T> {
    match stop_watch_client(watch, transport, false).await {
        Ok(()) => Err(error),
        Err(cleanup) => Err(Error::custom(format!("{error}; {cleanup}"))),
    }
}

/// Opens a new temporary connection to `url` for one watch subscription and checks the identity of exactly this
/// connection (chain ID, genesis, contract, synced) before anything is subscribed or read over it. Connect and the
/// check are each bounded by `deadline`; on any failure the client is stopped before returning.
async fn open_watch_client(
    encoding: kaspa_wrpc_client::WrpcEncoding,
    url: String,
    deadline: u64,
    profile: PqProfile,
) -> Result<(Arc<KaspaRpcClient>, WatchTransport)> {
    use kaspa_wrpc_client::prelude::{ConnectOptions, ConnectStrategy};
    let watch = Arc::new(KaspaRpcClient::new_with_args(encoding, Some(&url), None, None, None)?);
    let transport = WatchTransport::new(&watch);
    // the transport's own connect timeout ends every attempt (a reconnect too) within WATCH_CONNECT_MS, and no later
    // than the bound below gives up on the first one
    let budget = deadline.saturating_sub(now_ms()).clamp(1000, WATCH_CONNECT_MS);
    let options = ConnectOptions {
        block_async_connect: true,
        strategy: ConnectStrategy::Fallback,
        url: Some(url),
        connect_timeout: Some(std::time::Duration::from_millis(budget)),
        ..Default::default()
    };
    // The connect runs in a task of its own and is never cut off part way (a connect dropped inside
    // `KaspaRpcClient::start` would leave a later stop waiting for a service that never started). Its own connect
    // timeout ends it within `budget`; one cleanup window more is allowed before the stop goes ahead regardless.
    let client = watch.clone();
    let connect =
        async move { client.connect(Some(options)).await.map(|_| ()).map_err(|err| Error::custom(format!("watch connect: {err}"))) };
    if let Err(err) = detached(connect, budget + WATCH_CLEANUP_MS, "watch connect").await {
        return stop_after_watch_error(&watch, &transport, err).await;
    }
    // This is a distinct transport: the wallet's earlier identity check does not establish this socket's peer.
    let identity = bounded(
        async {
            let info = watch.rpc_api().get_server_info().await?;
            verify_pq_server_info(&info, profile)
        },
        deadline,
        "watch node identity check",
    )
    .await;
    if let Err(err) = identity {
        return stop_after_watch_error(&watch, &transport, err).await;
    }
    // the answer may have come over a socket reconnected to another peer after the first one dropped
    if transport.lost() {
        return stop_after_watch_error(&watch, &transport, Error::custom("the watch connection dropped while it was set up")).await;
    }
    Ok((watch, transport))
}

/// Validate the identity and readiness advertised by the exact RPC connection being used.
/// The expected chain and genesis come from trusted client configuration, never from the response.
fn verify_pq_server_info(info: &kaspa_rpc_core::GetServerInfoResponse, profile: PqProfile) -> Result<()> {
    let params = profile.params();
    let not_profile =
        |err: String| Error::custom(format!("the connected node is not on this wallet's PQ profile {}: {err}", params.network_name()));
    if info.network_id != params.net {
        return Err(not_profile(format!("network {}, expected {}", info.network_id, params.net)));
    }
    info.verify_pq_identity(kaspa_hashes::Hash::from_bytes(profile_chain_id(profile)?), params.genesis.hash)
        .map_err(|err| not_profile(err.to_string()))?;
    if !info.is_synced {
        return Err(Error::custom("the connected node is not synced"));
    }
    Ok(())
}

/// One record per outpoint: outpoint -> amount.
pub type UtxoView = AHashMap<(TransactionId, u32), u64>;

/// The validated content of one `UtxosChanged` notification.
#[derive(Clone, Debug, Default)]
pub struct UtxoChanges {
    pub added: Vec<((TransactionId, u32), u64)>,
    pub removed: Vec<(TransactionId, u32)>,
}

/// Applies `changes` with one record per outpoint; returns (added, removed, duplicates). A repeated add, or a remove of
/// an outpoint the view does not hold, changes nothing and counts as a duplicate.
pub fn apply_utxo_changes(view: &mut UtxoView, changes: &UtxoChanges) -> (usize, usize, usize) {
    let (mut added, mut removed, mut duplicates) = (0, 0, 0);
    for key in &changes.removed {
        if view.remove(key).is_some() { removed += 1 } else { duplicates += 1 }
    }
    for (key, amount) in &changes.added {
        if view.insert(*key, *amount).is_none() { added += 1 } else { duplicates += 1 }
    }
    (added, removed, duplicates)
}

/// Outpoints whose presence or amount differs between two views.
pub fn utxo_view_differences(a: &UtxoView, b: &UtxoView) -> usize {
    a.iter().filter(|(k, v)| b.get(k) != Some(v)).count() + b.keys().filter(|k| !a.contains_key(k)).count()
}

/// Reports what `view` has and `shown` has not, and the other way round, and makes them equal.
fn announce_utxo_changes(shown: &mut UtxoView, view: &UtxoView, on_change: &mut impl FnMut(String)) {
    for (key, amount) in view {
        if shown.insert(*key, *amount) != Some(*amount) {
            on_change(format!("added {}:{} {amount}", key.0, key.1));
        }
    }
    if shown.len() > view.len() {
        shown.retain(|key, _| {
            let kept = view.contains_key(key);
            if !kept {
                on_change(format!("removed {}:{}", key.0, key.1));
            }
            kept
        });
    }
}

enum WatchEnd {
    Deadline,
    Disconnected,
}

/// What `pq_watch` saw.
#[derive(Clone, Debug, Default)]
pub struct PqWatchReport {
    /// outputs in the first snapshot
    pub initial: usize,
    /// subscriptions registered: 1 plus one per reconnect
    pub subscriptions: usize,
    pub reconnects: usize,
    pub notifications: usize,
    /// notifications received on the last subscription (after the last reconnect)
    pub notifications_last_subscription: usize,
    pub added: usize,
    pub removed: usize,
    /// notified changes already reflected in the view (repeats, or changes the snapshot already held)
    pub duplicates: usize,
    /// times the view differed from a fresh query with no notification pending and was replaced by a new snapshot
    pub resnapshots: usize,
    /// the notification-built view equals a fresh query at the end (up to 3 comparisons, never by replacing the view)
    pub converged: bool,
    /// outpoints that still differed at the last final comparison
    pub final_differences: usize,
    pub balance: Option<PqBalance>,
}

fn profile_chain_id(profile: PqProfile) -> Result<[u8; 32]> {
    profile.params().pq_chain_id.ok_or_else(|| Error::custom("the wallet's PQ profile defines no chain ID"))
}

/// The checked context of root derivation version 1 for a known profile (docs/product/execution/PQ_ROOT_WALLET_PLAN.md
/// A1.3): the profile's own Chain ID and the payment suite. Qualification wallets with suite 87 require covered random batches.
pub fn pq_root_context_for_chain(chain: &[u8; 32]) -> Result<PqRootContext> {
    let profile = PqProfile::from_chain_id(chain).ok_or_else(|| Error::custom("unsupported PQ chain for a payment root"))?;
    pq_root_context(profile)
}

pub fn pq_root_context(profile: PqProfile) -> Result<PqRootContext> {
    if profile.payment_suite() != kaspa_addresses::PaymentSuite::Mldsa44 {
        return Err(Error::custom(format!("payment root is unsupported on {}; use covered random key batches", profile.name())));
    }
    PqRootContext::new(PQ_ROOT_DERIVATION_VERSION, profile_chain_id(profile)?, profile.payment_suite().suite_byte())
        .map_err(|e| Error::custom(e.to_string()))
}

/// Only exact supported network IDs select a PQ profile; no NetworkType-only fallback is valid here.
fn profile_for_network(network_id: NetworkId) -> Result<PqProfile> {
    PqProfile::from_network_id(network_id)
        .ok_or_else(|| Error::custom(format!("PQ payments need network devnet, testnet-2 or testnet-3, not {network_id}")))
}

/// A payment destination must be a compact PQ address of the profile's network (its prefix and the ML-DSA version).
fn check_pq_destination(destination: &Address, profile: PqProfile) -> Result<()> {
    if (destination.prefix, destination.version) != (profile.prefix(), kaspa_addresses::Version::PubKeyMLDSAHash) {
        return Err(Error::custom(format!("{destination} is not a compact PQ destination on {}", profile.name())));
    }
    Ok(())
}

fn now_ms() -> u64 {
    workflow_core::time::unixtime_as_millis_u64()
}

impl Wallet {
    /// Explicit known profile selection. Persisted keys and operations must also match this exact chain.
    pub fn pq_profile(&self) -> Result<PqProfile> {
        profile_for_network(self.network_id()?)
    }

    fn pq_chain_id(&self) -> Result<[u8; 32]> {
        profile_chain_id(self.pq_profile()?)
    }

    fn pq_local_store(&self) -> Result<Arc<LocalStore>> {
        self.store().clone().downcast_arc::<LocalStore>().map_err(|_| Error::custom("PQ payments need the native wallet storage"))
    }

    async fn pq_update<T>(&self, secret: &Secret, update: impl FnOnce(&mut PaymentKeyInventory) -> Result<T>) -> Result<T> {
        let chain = self.pq_chain_id()?;
        self.pq_local_store()?
            .inner()?
            .update_payment_keys(secret, |inventory| {
                inventory.ensure_chain(&chain)?;
                let result = update(inventory)?;
                inventory.ensure_chain(&chain)?;
                Ok(result)
            })
            .await
    }

    pub async fn pq_inventory(&self, secret: &Secret) -> Result<PaymentKeyInventory> {
        let inventory = self.store().payment_keys(secret).await?;
        inventory.ensure_chain(&self.pq_chain_id()?)?;
        Ok(inventory)
    }

    /// Fails unless the wallet's exact network selects a supported PQ profile and
    /// the connected node proves the expected chain ID and genesis and is synced. Checked before any payment is constructed or submitted.
    pub async fn pq_verify_node(&self) -> Result<()> {
        let profile = self.pq_profile()?;
        let info = self.rpc_api().get_server_info().await?;
        verify_pq_server_info(&info, profile)
    }

    // ~~~ keys and backup (P1-04)

    pub async fn pq_generate_keys(&self, secret: &Secret, receive: usize, change: usize, payout: usize) -> Result<u32> {
        let roles = [(KeyRole::Receive, receive), (KeyRole::Change, change), (KeyRole::Payout, payout)];
        self.store().generate_payment_key_batch(secret, self.pq_chain_id()?, roles.into_iter().filter(|(_, n)| *n > 0).collect()).await
    }

    /// Check a backup against the selected profile before closing a live wallet or publishing an import.
    /// No metadata, key, operation or chain binding is changed by this preflight.
    pub fn pq_check_backup_profile(&self, secret: &Secret, artifact: &[u8]) -> Result<()> {
        let wallet = crate::storage::local::WalletStorage::try_from_slice(artifact)?;
        let payload = wallet.payload(secret)?;
        payload.payment_keys.ensure_chain(&self.pq_chain_id()?)?;
        payload.payment_keys.validate()
    }

    /// Writes the wallet's export durably to `path` (which must not exist) and returns its SHA-256.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn pq_export_backup(&self, secret: &Secret, path: &std::path::Path) -> Result<[u8; 32]> {
        use sha2::{Digest, Sha256};
        use std::io::Write;
        // early answer only; publish_new is what guarantees that an existing file, however recent, stays untouched
        if std::fs::symlink_metadata(path).is_ok() {
            return Err(Error::custom(format!("{} exists; a backup never overwrites a file", path.display())));
        }
        self.pq_inventory(secret).await?;
        let artifact = self.store().wallet_export(secret, WalletExportOptions { include_transactions: false }).await?;
        crate::storage::local::wallet::durable::publish_new(path, |file| Ok(file.write_all(&artifact)?))?;
        Ok(Sha256::digest(&artifact).into())
    }

    /// Reads the backup back from `path`, restores it in isolation and records it as batch `batch`'s backup.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn pq_verify_backup(&self, secret: &Secret, batch: u32, path: &std::path::Path) -> Result<[u8; 32]> {
        let artifact = std::fs::read(path)?;
        self.pq_inventory(secret).await?;
        self.store().verify_payment_key_backup(secret, batch, &artifact).await
    }

    pub async fn pq_acknowledge_custody(&self, secret: &Secret, batch: u32, artifact_sha256: [u8; 32], statement: &str) -> Result<()> {
        self.pq_update(secret, |inv| inv.acknowledge_custody(batch, &artifact_sha256, statement, now_ms())).await
    }

    /// A covered receive destination for `operation` (the same one on every retry).
    pub async fn pq_receive_address(&self, secret: &Secret, operation: &str) -> Result<Address> {
        let chain = self.pq_chain_id()?;
        self.pq_update(secret, |inventory| inventory.reserve(KeyRole::Receive, &format!("receive:{operation}"))?.address(&chain)).await
    }

    // ~~~ PQ root (root wallet plan A4; candidate derivation v1, docs/product/details/WALLET_PQ_ROOT_V1.md)

    /// Creates the root of an empty wallet from fresh OS randomness and returns its 24 words for one display, only
    /// after the root is durably saved. No address exists until [`Self::pq_confirm_root`].
    pub async fn pq_create_root(&self, secret: &Secret) -> Result<zeroize::Zeroizing<String>> {
        let chain = self.pq_chain_id()?;
        pq_root_context_for_chain(&chain)?;
        let root = kaspa_wallet_keys::pq_payment_derivation::PqRoot::generate().map_err(|e| Error::custom(e.to_string()))?;
        let words = root.words().map_err(|e| Error::custom(e.to_string()))?;
        self.pq_update(secret, |inventory| inventory.create_root(&root, &chain)).await?;
        Ok(words)
    }

    /// The words of this wallet's root while it awaits confirmation (e.g. after an interrupted creation); refused after.
    pub async fn pq_pending_root_words(&self, secret: &Secret) -> Result<zeroize::Zeroizing<String>> {
        pq_root_context(self.pq_profile()?)?;
        let inventory = self.pq_inventory(secret).await?;
        inventory.root().ok_or_else(|| Error::custom("this wallet has no payment root"))?.pending_words()
    }

    /// Words-only recovery into this empty wallet: the root in recovery mode with every supported slot retained, so
    /// a later balance scan covers the whole range. Returns the number of slots retained.
    pub async fn pq_restore_root(&self, secret: &Secret, words: &str) -> Result<usize> {
        let chain = self.pq_chain_id()?;
        pq_root_context_for_chain(&chain)?;
        self.pq_update(secret, |inventory| inventory.restore_root(words, &chain)).await
    }

    /// Confirms the root from re-entered words and the user's custody statement and returns its resulting mode: a normal
    /// root then issues fresh addresses, a recovery-mode one reuses its recovery addresses (tell the user before, see
    /// `PaymentRoot::confirmation_acknowledges_reuse`).
    pub async fn pq_confirm_root(
        &self,
        secret: &Secret,
        words: &str,
        statement: &str,
    ) -> Result<crate::storage::payment_root::RootMode> {
        pq_root_context(self.pq_profile()?)?;
        self.pq_update(secret, |inventory| inventory.confirm_root(words, statement, now_ms())).await
    }

    /// The wallet's configured covered payout destination; it may receive many rewards.
    pub async fn pq_payout_address(&self, secret: &Secret) -> Result<Address> {
        let chain = self.pq_chain_id()?;
        self.pq_update(secret, |inventory| inventory.reserve(KeyRole::Payout, "payout")?.address(&chain)).await
    }

    // ~~~ balance and discovery (P1-06)

    /// Queries the node for every retained destination (fresh, allocated and retired keys alike) and validates each
    /// returned entry: a destination the wallet owns, a compact script for exactly that key, one record per outpoint.
    pub async fn pq_balance(&self, secret: &Secret) -> Result<PqBalance> {
        let inventory = self.pq_inventory(secret).await?;
        Ok(self.pq_scan(&inventory).await?.0)
    }

    async fn pq_scan_owned(&self, owned: &AHashMap<Address, [u8; 32]>) -> Result<PqBalance> {
        Ok(self.pq_scan_with(owned, &Default::default()).await?.0)
    }

    async fn pq_scan(&self, inventory: &PaymentKeyInventory) -> Result<(PqBalance, Vec<RpcUtxosByAddressesEntry>)> {
        let owned: AHashMap<Address, [u8; 32]> = inventory.addresses()?.into_iter().map(|(a, k)| (a, k.commitment)).collect();
        self.pq_scan_with(&owned, &inventory.reserved_outpoints(None)).await
    }

    async fn pq_scan_with(
        &self,
        owned: &AHashMap<Address, [u8; 32]>,
        reserved: &std::collections::HashSet<([u8; 32], u32)>,
    ) -> Result<(PqBalance, Vec<RpcUtxosByAddressesEntry>)> {
        let profile = self.pq_profile()?;
        for address in owned.keys() {
            check_pq_destination(address, profile)?;
        }
        let rpc = self.rpc_api();
        verify_pq_server_info(&rpc.get_server_info().await?, profile)?;
        let entries = rpc.get_utxos_by_addresses(owned.keys().cloned().collect()).await?;
        self.pq_scan_entries(owned, reserved, entries).await
    }

    /// Page once at the exact script's first possible outpoint. Neighbor scripts returned after the
    /// end of that address's entries are discarded. This never falls back to an unbounded query.
    async fn pq_scan_source(
        &self,
        inventory: &PaymentKeyInventory,
        source: &Address,
    ) -> Result<(PqBalance, Vec<RpcUtxosByAddressesEntry>, bool)> {
        const SOURCE_PAGE_LIMIT: u32 = 32;
        let profile = self.pq_profile()?;
        check_pq_destination(source, profile)?;
        let commitment = inventory
            .addresses()?
            .into_iter()
            .find_map(|(address, record)| (&address == source).then_some(record.commitment))
            .ok_or_else(|| Error::custom("the requested source is not owned by this wallet"))?;
        let script = kaspa_txscript::pay_to_address_script(source).map_err(|e| Error::custom(e.to_string()))?;
        let first_outpoint = TransactionId::from_bytes([0; 32]);
        let mut prefix = script.version().to_le_bytes().to_vec();
        prefix.extend_from_slice(&(script.script().len() as u64).to_le_bytes());
        prefix.extend_from_slice(script.script());
        let mut key = prefix.clone();
        key.extend_from_slice(&[0; 36]);
        let cursor = RpcScriptVersionCursor::new(first_outpoint, 0, key);
        let rpc = self.rpc_api();
        verify_pq_server_info(&rpc.get_server_info().await?, profile)?;
        let page = rpc.get_utxos_by_script_version(script.version(), Some(cursor), Some(SOURCE_PAGE_LIMIT)).await?;
        if page.entries.len() > SOURCE_PAGE_LIMIT as usize {
            return Err(Error::custom("the node exceeded the source UTXO page limit"));
        }
        let truncated = page.next_cursor.as_ref().is_some_and(|next| next.cursor_key.starts_with(&prefix));
        let entries = page
            .entries
            .into_iter()
            .filter(|entry| entry.utxo_entry.script_public_key == script)
            .map(|entry| RpcUtxosByAddressesEntry {
                address: Some(source.clone()),
                outpoint: entry.outpoint,
                utxo_entry: entry.utxo_entry,
            })
            .collect();
        let owned = AHashMap::from_iter([(source.clone(), commitment)]);
        let (balance, entries) = self.pq_scan_entries(&owned, &inventory.reserved_outpoints(None), entries).await?;
        Ok((balance, entries, truncated))
    }

    async fn pq_scan_entries(
        &self,
        owned: &AHashMap<Address, [u8; 32]>,
        reserved: &std::collections::HashSet<([u8; 32], u32)>,
        entries: Vec<RpcUtxosByAddressesEntry>,
    ) -> Result<(PqBalance, Vec<RpcUtxosByAddressesEntry>)> {
        let profile = self.pq_profile()?;
        let rpc = self.rpc_api();
        let virtual_daa_score = rpc.get_block_dag_info().await?.virtual_daa_score;
        let maturity = profile.params().coinbase_maturity();
        let mut seen = AHashMap::new();
        let mut total = 0u64;
        let mut utxos = vec![];
        let mut kept = vec![];
        for entry in entries {
            let address = entry.address.clone().ok_or_else(|| Error::custom("the node returned an entry without an address"))?;
            let commitment = *owned.get(&address).ok_or_else(|| Error::custom(format!("the node returned {address}, not ours")))?;
            let script = extract_pq_commitment(&entry.utxo_entry.script_public_key).map_err(|e| Error::custom(e.to_string()))?;
            if script != commitment {
                return Err(Error::custom(format!("the node returned a script for {address} that is not its key")));
            }
            let outpoint = (entry.outpoint.transaction_id, entry.outpoint.index);
            let e = &entry.utxo_entry;
            let observed = (commitment, e.amount, e.block_daa_score, e.is_coinbase);
            if let Some(prior) = seen.insert(outpoint, observed) {
                if prior != observed {
                    return Err(Error::custom("the node returned conflicting entries for one outpoint"));
                }
                continue;
            }
            total = total
                .checked_add(e.amount)
                .filter(|sum| e.amount > 0 && *sum <= kaspa_consensus_core::constants::MAX_SOMPI)
                .ok_or_else(|| Error::custom("the node returned an invalid payment amount"))?;
            utxos.push(PqUtxo {
                transaction_id: outpoint.0,
                index: outpoint.1,
                amount: e.amount,
                address,
                commitment,
                block_daa_score: e.block_daa_score,
                is_coinbase: e.is_coinbase,
                mature: !e.is_coinbase || e.block_daa_score.saturating_add(maturity) <= virtual_daa_score,
                reserved: reserved.contains(&(outpoint.0.as_bytes(), outpoint.1)),
            });
            kept.push(entry);
        }
        utxos.sort_by(|a, b| b.amount.cmp(&a.amount).then(a.transaction_id.cmp(&b.transaction_id)).then(a.index.cmp(&b.index)));
        Ok((PqBalance { virtual_daa_score, destinations: owned.len(), utxos }, kept))
    }

    /// Follows the node's view of every retained destination for `seconds`, in the order the recovery plan requires:
    /// register a `UtxosChanged` subscription for all of them, take a UTXO snapshot, then apply buffered and live
    /// notifications with one record per outpoint (a repeated add, or a remove of an unknown outpoint, is counted as a
    /// duplicate and never double-counted). The client may deliver the subscription to the node after the snapshot
    /// request, so a gap is possible; it is never assumed away: whenever the view and a fresh query differ, pending
    /// notifications are drained and a new snapshot replaces the view, until they agree (`converged`) or time runs
    /// out. Each subscription uses a connection of its own to the wallet's node, closed when it ends. After a lost
    /// connection the node identity is checked again over the wallet's connection (retried until the node is back
    /// and synced) and a new connection, subscription and snapshot follow. Every notified entry must be an owned
    /// destination whose script commits to that key.
    pub async fn pq_watch(&self, secret: &Secret, seconds: u64, mut on_change: impl FnMut(String)) -> Result<PqWatchReport> {
        use kaspa_notify::connection::{ChannelConnection, ChannelType};
        use kaspa_rpc_core::Notification;
        use workflow_core::channel::Channel;

        let profile = self.pq_profile()?;
        let inventory = self.pq_inventory(secret).await?;
        let owned: AHashMap<Address, [u8; 32]> = inventory.addresses()?.into_iter().map(|(a, k)| (a, k.commitment)).collect();
        drop(inventory);
        let deadline = now_ms().saturating_add(seconds.saturating_mul(1000));
        let mut report = PqWatchReport::default();
        let mut view = UtxoView::new();
        // what the caller knows of: kept over a lost connection, so that a payment that came meanwhile is reported too
        let mut shown = None;
        let scope = || kaspa_notify::scope::UtxosChangedScope::new(owned.keys().cloned().collect());
        loop {
            // (re)subscribe: the wallet's connection must be back (re-established here: the client may not retry by
            // itself), and the node synced and on the expected chain
            loop {
                if self.pq_profile()? != profile {
                    return Err(Error::custom("the wallet's PQ profile changed during this watch; start a new watch"));
                }
                self.pq_reconnect(deadline).await?;
                match bounded(self.pq_verify_node(), deadline, "node identity check").await {
                    Ok(()) => break,
                    Err(err) if now_ms() >= deadline => return Err(err),
                    Err(_) => workflow_core::task::sleep(std::time::Duration::from_millis(500)).await,
                }
            }
            // Each subscription has a connection of its own to the same node. The wallet's client shares one
            // subscriber with the wallet's own processor, whose Unsubscribe queued on a dead socket at a transport
            // loss holds every later subscription back until it times out: a new subscription over it may not reach
            // the node for the whole watch. A fresh connection has no such queue and no stale subscription state.
            let (watch, transport) = match self.pq_watch_connection(deadline, profile).await {
                Ok(connection) => connection,
                Err(err) if now_ms() >= deadline => return Err(err),
                Err(_) => {
                    workflow_core::task::sleep(std::time::Duration::from_millis(500)).await;
                    continue;
                }
            };
            let channel = Channel::<Notification>::unbounded();
            let listener =
                watch.register_new_listener(ChannelConnection::new("pq watch", channel.sender.clone(), ChannelType::Persistent));
            let outcome = self
                .pq_watch_subscription(
                    &owned,
                    &watch,
                    &transport,
                    &channel,
                    listener,
                    &mut view,
                    &mut shown,
                    &mut report,
                    deadline,
                    &mut on_change,
                )
                .await;
            let lost = transport.lost() || matches!(outcome, Ok(WatchEnd::Disconnected));
            if !lost && watch.rpc_client().is_connected() {
                let _ = bounded(async { Ok(watch.stop_notify(listener, scope().into()).await?) }, deadline, "stop_notify").await;
                let _ = bounded(async { Ok(watch.unregister_listener(listener).await?) }, deadline, "unregister_listener").await;
            }
            // Every end of the subscription (deadline, lost transport, a start_notify that failed, an error) stops
            // the temporary client the same bounded way: transport, reconnect loop and both background services.
            let disconnect = stop_watch_client(&watch, &transport, lost).await;
            let end = match (outcome, disconnect) {
                (Err(err), Ok(())) => return Err(err),
                (Err(err), Err(cleanup)) => {
                    return Err(Error::custom(format!("{err}; watch disconnect failed: {cleanup}")));
                }
                (Ok(_), Err(cleanup)) => {
                    return Err(Error::custom(format!("watch disconnect failed: {cleanup}")));
                }
                (Ok(end), Ok(())) => end,
            };
            match end {
                WatchEnd::Deadline => break,
                WatchEnd::Disconnected => {
                    report.reconnects += 1;
                    on_change("connection lost; resubscribing".to_string());
                }
            }
        }
        let balance = bounded(self.pq_scan_owned(&owned), deadline.saturating_add(WATCH_STEP_MS), "final balance").await?;
        report.balance = Some(balance);
        Ok(report)
    }

    /// Wait for the existing wRPC client's background reconnect loop after a transport loss.
    ///
    /// The WebSocket client automatically retries a dropped connection. Calling the high-level
    /// `KaspaRpcClient::connect` here is incorrect: it first calls `disconnect`, which shuts down
    /// that background retry service and can hang while the old socket is closing. Wait for the
    /// normal Connected event to flow through UtxoProcessor instead.
    async fn pq_reconnect(&self, deadline: u64) -> Result<()> {
        let client = self.try_wrpc_client().ok_or_else(|| Error::custom("the wallet has no wRPC client to reconnect"))?;
        let url = client.url();
        if !self.keeps_connection() && !self.is_connected() && !client.rpc_client().is_connected() {
            // The CLI's initial connection uses Fallback. After the first transport loss its
            // WebSocket task may stop retrying, so merely waiting for a Connected event can
            // never recover. Reuse the live RPC control services and start a retrying transport
            // task without tearing those services down via KaspaRpcClient::connect().
            client.connect_as_task().map_err(|err| Error::custom(format!("could not start wRPC reconnect to {url:?}: {err}")))?;
        }
        while !self.is_connected() {
            if now_ms() >= deadline {
                return Err(Error::custom(format!(
                    "the node did not reconnect before the watch ended (transport_connected={}, url={url:?})",
                    client.rpc_client().is_connected()
                )));
            }
            workflow_core::task::sleep(std::time::Duration::from_millis(100)).await;
        }
        Ok(())
    }

    /// A new connection to the wallet's node, with the wallet's encoding, for one watch subscription. Every call
    /// verifies the new connection's own identity: nothing is carried over from an earlier connection.
    async fn pq_watch_connection(&self, deadline: u64, profile: PqProfile) -> Result<(Arc<KaspaRpcClient>, WatchTransport)> {
        let main = self.try_wrpc_client().ok_or_else(|| Error::custom("the wallet has no wRPC client to watch with"))?;
        let url = main.url().ok_or_else(|| Error::custom("the wallet's node has no URL"))?;
        open_watch_client(main.encoding(), url, deadline, profile).await
    }

    /// A UTXO query that ends the subscription as `Disconnected` when the connection is (about to be reported) lost:
    /// the wallet's connection flag is updated asynchronously, so a transport error waits briefly for it. The client may
    /// be connected again before the flag is looked at, so its disconnect events count as well. No answer at all is a
    /// lost connection too: when the node's server is gone without closing it, the transport notices much later.
    async fn pq_watch_scan(&self, owned: &AHashMap<Address, [u8; 32]>) -> Result<Option<UtxoView>> {
        let transport = self.try_wrpc_client().map(|client| WatchTransport::new(&client));
        let mut answered = false;
        let scan = async {
            let result = self.pq_scan_owned(owned).await;
            answered = true;
            result
        };
        match bounded(scan, u64::MAX, "UTXO query").await {
            Ok(balance) => Ok(Some(balance.utxos.iter().map(|u| ((u.transaction_id, u.index), u.amount)).collect())),
            Err(_) if !answered => Ok(None),
            Err(err) => {
                for _ in 0..8 {
                    if !self.is_connected() || transport.as_ref().is_some_and(|transport| transport.lost()) {
                        return Ok(None);
                    }
                    workflow_core::task::sleep(std::time::Duration::from_millis(250)).await;
                }
                Err(err)
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn pq_watch_subscription(
        &self,
        owned: &AHashMap<Address, [u8; 32]>,
        watch: &Arc<KaspaRpcClient>,
        transport: &WatchTransport,
        channel: &workflow_core::channel::Channel<kaspa_rpc_core::Notification>,
        listener: kaspa_notify::listener::ListenerId,
        view: &mut UtxoView,
        shown: &mut Option<UtxoView>,
        report: &mut PqWatchReport,
        deadline: u64,
        on_change: &mut impl FnMut(String),
    ) -> Result<WatchEnd> {
        use futures::{FutureExt, select_biased};
        use kaspa_notify::scope::UtxosChangedScope;
        use kaspa_rpc_core::Notification;

        // a start_notify that does not return (a connection half way down) counts as a lost connection
        if bounded(
            async { Ok(watch.start_notify(listener, UtxosChangedScope::new(owned.keys().cloned().collect()).into()).await?) },
            deadline,
            "start_notify",
        )
        .await
        .is_err()
        {
            return Ok(WatchEnd::Disconnected);
        }
        report.subscriptions += 1;
        // validated changes from one notification
        let changes = |notification: Notification| -> Result<Option<UtxoChanges>> {
            let Notification::UtxosChanged(changed) = notification else { return Ok(None) };
            let mut out = UtxoChanges::default();
            for (entries, removed) in [(&changed.removed, true), (&changed.added, false)] {
                for entry in entries.iter() {
                    let address = entry.address.as_ref().ok_or_else(|| Error::custom("a notified entry without an address"))?;
                    let commitment =
                        owned.get(address).ok_or_else(|| Error::custom(format!("the node notified {address}, not ours")))?;
                    let script =
                        extract_pq_commitment(&entry.utxo_entry.script_public_key).map_err(|e| Error::custom(e.to_string()))?;
                    if &script != commitment {
                        return Err(Error::custom(format!("the node notified a script for {address} that is not its key")));
                    }
                    let key = (entry.outpoint.transaction_id, entry.outpoint.index);
                    if removed { out.removed.push(key) } else { out.added.push((key, entry.utxo_entry.amount)) }
                }
            }
            Ok(Some(out))
        };
        // applies everything queued to the view (counted), and returns it for a candidate built from a fresh query
        let mut drain = |view: &mut UtxoView, report: &mut PqWatchReport| -> Result<Vec<UtxoChanges>> {
            let mut drained = vec![];
            // nothing relayed after a disconnect is applied: it may come from an unchecked, reconnected peer
            while !transport.lost()
                && let Ok(notification) = channel.receiver.try_recv()
            {
                let Some(change) = changes(notification)? else { continue };
                report.notifications += 1;
                report.notifications_last_subscription += 1;
                let (added, removed, duplicates) = apply_utxo_changes(view, &change);
                report.added += added;
                report.removed += removed;
                report.duplicates += duplicates;
                drained.push(change);
            }
            Ok(drained)
        };
        // the view against a fresh query: a change queued after the query is applied to both, so it is never lost and
        // never mistaken for a divergence
        let settle = async |view: &mut UtxoView,
                            report: &mut PqWatchReport,
                            drain: &mut (dyn FnMut(&mut UtxoView, &mut PqWatchReport) -> Result<Vec<UtxoChanges>> + Send)|
               -> Result<Option<UtxoView>> {
            drain(view, report)?;
            let Some(mut candidate) = self.pq_watch_scan(owned).await? else { return Ok(None) };
            for change in drain(view, report)? {
                apply_utxo_changes(&mut candidate, &change);
            }
            if transport.lost() {
                return Ok(None);
            }
            Ok(Some(candidate))
        };

        let Some(snapshot) = self.pq_watch_scan(owned).await? else { return Ok(WatchEnd::Disconnected) };
        *view = snapshot;
        let shown = shown.get_or_insert_with(|| view.clone());
        announce_utxo_changes(shown, view, on_change);
        report.notifications_last_subscription = 0;
        if report.subscriptions == 1 {
            report.initial = view.len();
        }
        let mut next_check = now_ms() + 5000;
        loop {
            if now_ms() >= deadline {
                // the final reconciliation compares the view as the notifications built it with fresh queries; it never
                // replaces it, so a missed or extra notification shows as converged = false
                for attempt in 0..3 {
                    let Some(candidate) = settle(view, report, &mut drain).await? else { return Ok(WatchEnd::Disconnected) };
                    announce_utxo_changes(shown, &candidate, on_change);
                    report.final_differences = utxo_view_differences(view, &candidate);
                    if report.final_differences == 0 {
                        report.converged = true;
                        break;
                    }
                    if attempt < 2 {
                        workflow_core::task::sleep(std::time::Duration::from_secs(2)).await;
                    }
                }
                return Ok(WatchEnd::Deadline);
            }
            // checked every iteration, so a stream of notifications cannot starve disconnect detection or the check
            if !self.is_connected() || !watch.rpc_client().is_connected() || transport.lost() {
                return Ok(WatchEnd::Disconnected);
            }
            if now_ms() >= next_check {
                // a gap between snapshot and subscription, or a missed reconnect, shows as a difference from a fresh
                // query: the view becomes that query plus the changes queued after it
                next_check = now_ms() + 5000;
                let Some(candidate) = settle(view, report, &mut drain).await? else { return Ok(WatchEnd::Disconnected) };
                if candidate != *view {
                    report.resnapshots += 1;
                    *view = candidate;
                }
                // also the notifications that were taken while the query ran
                announce_utxo_changes(shown, view, on_change);
            }
            select_biased! {
                notification = channel.receiver.recv().fuse() => {
                    if transport.lost() {
                        return Ok(WatchEnd::Disconnected);
                    }
                    if let Ok(notification) = notification
                        && let Some(change) = changes(notification)?
                    {
                        report.notifications += 1;
                        report.notifications_last_subscription += 1;
                        let (added, removed, duplicates) = apply_utxo_changes(view, &change);
                        report.added += added;
                        report.removed += removed;
                        report.duplicates += duplicates;
                        announce_utxo_changes(shown, view, on_change);
                    }
                }
                _ = workflow_core::task::sleep(std::time::Duration::from_millis(500)).fuse() => {}
            }
        }
    }

    // ~~~ ordinary send (P1-05)

    /// Revalidates the Accepted operations of this exact intent against the current selected chain, read by
    /// `read_chain` from each one's chain record, immediately before a new operation could be created. An unreadable
    /// chain is not evidence that the old payment is still accepted: an error, never a silent pass. No inventory
    /// snapshot or writer is held while the chain is read.
    async fn pq_revalidate_accepted_for_intent<R, Fut>(
        &self,
        secret: &Secret,
        destination: &str,
        amount: Option<u64>,
        sweep: bool,
        read_chain: &mut R,
    ) -> Result<()>
    where
        R: FnMut(TransactionId, OperationChain) -> Fut,
        Fut: std::future::Future<Output = Result<Option<ChainAcceptance>>>,
    {
        let candidates = {
            let inventory = self.pq_inventory(secret).await?;
            let mut candidates = Vec::new();
            for id in inventory.accepted_intent_ids(destination, amount, sweep) {
                let operation = inventory.operation(&id)?;
                let txid =
                    operation.txid().ok_or_else(|| Error::custom(format!("accepted payment {id} has no signed transaction")))?;
                let chain = inventory.operation_chain(&id).cloned().ok_or_else(|| {
                    Error::custom(format!("accepted payment {id} has no selected-chain anchor; refusing a duplicate send"))
                })?;
                candidates.push((id, txid, chain));
            }
            candidates
        };
        for (id, txid, chain) in candidates {
            let acceptance = read_chain(txid, chain).await?.ok_or_else(|| {
                Error::custom(format!("cannot verify selected-chain status for accepted payment {id}; refusing a duplicate send"))
            })?;
            self.pq_update(secret, |inv| inv.reconcile(&id, &NodeEvidence { chain: Some(acceptance), ..Default::default() })).await?;
        }
        Ok(())
    }

    /// The gate in front of every new payment ([`Self::pq_send`], [`Self::pq_send_all`]); it never relies on an earlier
    /// status or resume command. Accepted operations of the same intent are revalidated on the current selected chain
    /// first (one a reorg no longer accepts is unresolved again), then an unresolved operation of the same intent
    /// refuses the new one. `separate` is the caller's explicit confirmation of a second, independent payment: it is
    /// never blocked or delayed by an earlier operation, so nothing is read for it (not even an earlier operation whose
    /// chain status cannot be read); `pq status` and `pq resume` still reconcile those. Without it, anything that
    /// cannot be resolved fails closed.
    async fn pq_check_new_intent<R, Fut>(
        &self,
        secret: &Secret,
        destination: &str,
        amount: Option<u64>,
        sweep: bool,
        separate: bool,
        mut read_chain: R,
    ) -> Result<()>
    where
        R: FnMut(TransactionId, OperationChain) -> Fut,
        Fut: std::future::Future<Output = Result<Option<ChainAcceptance>>>,
    {
        if separate {
            return Ok(());
        }
        self.pq_revalidate_accepted_for_intent(secret, destination, amount, sweep, &mut read_chain).await?;
        let inventory = self.pq_inventory(secret).await?;
        match inventory.matching_unresolved(destination, amount.unwrap_or(0), sweep) {
            Some(pending) if sweep => Err(Error::custom(format!(
                "unresolved send-all {} to {destination} exists; resume it or confirm a separate one",
                pending.id
            ))),
            Some(pending) => Err(Error::custom(format!(
                "unresolved payment {} ({:?}) already pays {} sompi to {destination}: resume it, or confirm a separate payment (both may be accepted)",
                pending.id,
                pending.state,
                amount.unwrap_or(0)
            ))),
            None => Ok(()),
        }
    }

    /// The selected chain's answer for one operation's chain record, from a node whose identity is checked first.
    async fn pq_read_operation_chain(&self, txid: TransactionId, chain: OperationChain) -> Result<Option<ChainAcceptance>> {
        bounded(self.pq_verify_node(), now_ms() + WATCH_STEP_MS, "node identity check").await?;
        self.pq_chain_acceptance_for(txid, &chain).await
    }

    /// Starts a new payment of `amount` to `destination` and returns it. The wallet issues the operation id (in this
    /// profile's retry scope); retrying is [`Self::pq_resume`] with that id, never a second `pq_send`. If an unresolved
    /// operation already pays the same destination and amount, the send is refused unless `separate` confirms that a
    /// second, independent payment is intended (both may then be accepted). Before the first submission the original
    /// signed transaction is durable; a lost reply leaves the operation possibly submitted.
    pub async fn pq_send(
        &self,
        secret: &Secret,
        destination: &Address,
        amount: u64,
        max_fee: u64,
        separate: bool,
        from: Option<&[(TransactionId, u32)]>,
    ) -> Result<PaymentOperation> {
        Ok(self.pq_send_with_status(secret, destination, amount, max_fee, separate, from).await?.operation)
    }

    /// As for [`Self::pq_send`], also reporting any acceptance confirmed while resolving a submission error.
    pub async fn pq_send_with_status(
        &self,
        secret: &Secret,
        destination: &Address,
        amount: u64,
        max_fee: u64,
        separate: bool,
        from: Option<&[(TransactionId, u32)]>,
    ) -> Result<PqPaymentStatus> {
        self.pq_send_scoped(secret, destination, amount, max_fee, separate, from, None).await
    }

    pub async fn pq_send_from_address(
        &self,
        secret: &Secret,
        source: &Address,
        destination: &Address,
        amount: u64,
        max_fee: u64,
    ) -> Result<PqPaymentStatus> {
        self.pq_send_scoped(secret, destination, amount, max_fee, false, None, Some(source)).await
    }

    #[allow(clippy::too_many_arguments)]
    async fn pq_send_scoped(
        &self,
        secret: &Secret,
        destination: &Address,
        amount: u64,
        max_fee: u64,
        separate: bool,
        from: Option<&[(TransactionId, u32)]>,
        source: Option<&Address>,
    ) -> Result<PqPaymentStatus> {
        check_pq_destination(destination, self.pq_profile()?)?;
        // before any balance answer, as in pq_send_all
        self.pq_inventory(secret).await?.check_recovery_acknowledged()?;
        let to = destination.to_string();
        self.pq_check_new_intent(secret, &to, Some(amount), false, separate, |txid, chain| self.pq_read_operation_chain(txid, chain))
            .await?;
        // nothing is reserved for a payment the spendable funds (or the selected outputs) cannot cover
        let only: Option<AHashSet<(TransactionId, u32)>> = from.map(|f| f.iter().copied().collect());
        let limit = pq_standard_max_inputs(self.pq_profile()?.payment_suite());
        if let Some(only) = &only {
            if only.len() > limit {
                return Err(Error::custom(format!(
                    "coin control selects {} inputs; one standard PQ payment spends at most {limit}",
                    only.len()
                )));
            }
            if only.is_empty() || from.is_some_and(|requested| requested.len() != only.len()) {
                return Err(Error::custom("coin control requires a nonempty set of distinct outputs"));
            }
        }
        let (balance, source_truncated) = match source {
            Some(source) => {
                let (balance, _, truncated) = self.pq_scan_source(&self.pq_inventory(secret).await?, source).await?;
                (balance, truncated)
            }
            None => (self.pq_balance(secret).await?, false),
        };
        if let Some(only) = &only {
            // every requested output must be ours, mature and unreserved: nothing is silently dropped
            for outpoint in only {
                let output = balance.utxos.iter().find(|u| (u.transaction_id, u.index) == *outpoint);
                let reason = match output {
                    None => "is not an unspent output of this wallet",
                    Some(u) if !u.mature => "is a mining reward that is not mature yet",
                    Some(u) if u.reserved => "is held by an unfinished payment (see pq status)",
                    Some(_) => continue,
                };
                return Err(Error::PqInsufficientFunds(format!("the selected output {}:{} {reason}", outpoint.0, outpoint.1)));
            }
        }
        let spendable: u64 = balance
            .utxos
            .iter()
            .filter(|u| u.mature && !u.reserved && only.as_ref().is_none_or(|o| o.contains(&(u.transaction_id, u.index))))
            .map(|u| u.amount)
            .sum();
        if spendable < amount {
            return Err(match only {
                Some(_) => Error::PqInsufficientFunds(format!("{amount} sompi needed, {spendable} in the selected outputs")),
                None if source_truncated => Error::PqInsufficientFunds(format!(
                    "{amount} sompi needed, {spendable} spendable in the scanned page; the source holds more outputs than one bounded read returns"
                )),
                None => balance.insufficient(amount, spendable),
            });
        }
        let chain = self.pq_chain_id()?;
        let (operation, change_address) = self
            .pq_update(secret, |inv| {
                if !separate && let Some(pending) = inv.matching_unresolved(&to, amount, false) {
                    return Err(Error::custom(format!(
                        "unresolved payment {} ({:?}) already pays {amount} sompi to {to}: resume it, or confirm a separate payment (both may be accepted)",
                        pending.id, pending.state
                    )));
                }
                let id = inv.new_operation_id();
                let change = inv.begin_operation(&id, &chain, &to, amount, max_fee)?;
                if let Some(source) = source {
                    inv.set_operation_source(&id, source)?;
                }
                if let Some(only) = &only {
                    inv.set_operation_inputs(&id, only.iter().map(|(t, i)| (t.as_bytes(), *i)).collect())?;
                }
                Ok((id, change))
            })
            .await?;
        if let Err(err) =
            self.pq_prepare_from(secret, &operation, destination, amount, Some(change_address), only.as_ref(), source).await
        {
            self.pq_cancel_unsigned(secret, &operation).await;
            return Err(err);
        }
        self.pq_submit_scoped(secret, &operation, false, source.is_some()).await
    }

    /// Sends every mature unreserved output to `destination` in one transaction without change; the recipient's output
    /// pays the fee. Refused when that takes more inputs than this profile permits in one standard payment (no automatic
    /// splitting) or when an unresolved send-all to the same destination exists, unless `separate`.
    pub async fn pq_send_all(&self, secret: &Secret, destination: &Address, max_fee: u64, separate: bool) -> Result<PaymentOperation> {
        Ok(self.pq_send_all_with_status(secret, destination, max_fee, separate).await?.operation)
    }

    /// As for [`Self::pq_send_all`], also reporting any acceptance confirmed while resolving a submission error.
    pub async fn pq_send_all_with_status(
        &self,
        secret: &Secret,
        destination: &Address,
        max_fee: u64,
        separate: bool,
    ) -> Result<PqPaymentStatus> {
        check_pq_destination(destination, self.pq_profile()?)?;
        // before any balance or input-count answer: a recovered root pays only after the reuse acknowledgement (begin_sweep
        // checks it again when the operation is recorded)
        self.pq_inventory(secret).await?.check_recovery_acknowledged()?;
        let to = destination.to_string();
        self.pq_check_new_intent(secret, &to, None, true, separate, |txid, chain| self.pq_read_operation_chain(txid, chain)).await?;
        let balance = self.pq_balance(secret).await?;
        let spendable: Vec<&PqUtxo> = balance.utxos.iter().filter(|u| u.mature && !u.reserved).collect();
        if spendable.is_empty() {
            let needed = max_fee.checked_add(1).ok_or_else(|| Error::custom("the fee limit is too large"))?;
            return Err(balance.insufficient(needed, 0));
        }
        let limit = pq_standard_max_inputs(self.pq_profile()?.payment_suite());
        if spendable.len() > limit {
            return Err(Error::custom(format!(
                "send-all needs {} inputs; one compact PQ transaction spends at most {} and automatic splitting is unsupported",
                spendable.len(),
                limit
            )));
        }
        let total: u64 = spendable.iter().map(|u| u.amount).sum();
        let chain = self.pq_chain_id()?;
        let operation = self
            .pq_update(secret, |inv| {
                if !separate && let Some(pending) = inv.matching_unresolved(&to, total, true) {
                    return Err(Error::custom(format!(
                        "unresolved send-all {} to {to} exists; resume it or confirm a separate one",
                        pending.id
                    )));
                }
                let id = inv.new_operation_id();
                inv.begin_sweep(&id, &chain, &to, total, max_fee)?;
                inv.set_operation_inputs(&id, spendable.iter().map(|u| (u.transaction_id.as_bytes(), u.index)).collect())?;
                Ok(id)
            })
            .await?;
        if let Err(err) = self.pq_prepare(secret, &operation, destination, total, None).await {
            self.pq_cancel_unsigned(secret, &operation).await;
            return Err(err);
        }
        self.pq_submit(secret, &operation, false).await
    }

    /// After a failed preparation: an operation that is still unsigned is cancelled (releasing its change key) rather
    /// than left blocking the same intent. A crash instead leaves it preparing, and `pq resume` prepares it again.
    async fn pq_cancel_unsigned(&self, secret: &Secret, operation: &str) {
        let _ = self
            .pq_update(secret, |inv| match inv.operation(operation)?.state {
                OperationState::Preparing => inv.cancel_operation(operation),
                _ => Ok(()),
            })
            .await;
    }

    /// Selects mature unreserved inputs, builds and signs the transaction and durably records it as `Signed`.
    /// `change_address` is the reserved change destination, or `None` for a send-all: then every eligible output is
    /// spent, they must still total the confirmed `amount`, and the single output pays the fee.
    async fn pq_prepare(
        &self,
        secret: &Secret,
        operation: &str,
        destination: &Address,
        amount: u64,
        change_address: Option<Address>,
    ) -> Result<()> {
        self.pq_prepare_from(secret, operation, destination, amount, change_address, None, None).await
    }

    /// `only` restricts the inputs to those outputs (coin control), e.g. to spend one particular reward.
    #[allow(clippy::too_many_arguments)]
    async fn pq_prepare_from(
        &self,
        secret: &Secret,
        operation: &str,
        destination: &Address,
        amount: u64,
        change_address: Option<Address>,
        only: Option<&AHashSet<(TransactionId, u32)>>,
        source: Option<&Address>,
    ) -> Result<()> {
        let profile = self.pq_profile()?;
        check_pq_destination(destination, profile)?;
        let inventory = self.pq_inventory(secret).await?;
        let intent = inventory.operation(operation)?;
        if intent.state != OperationState::Preparing || intent.chain != profile.chain_id() {
            return Err(Error::custom("payment is no longer preparing on the selected profile"));
        }
        let (balance, entries) = match source {
            Some(source) => {
                let (balance, entries, _) = self.pq_scan_source(&inventory, source).await?;
                (balance, entries)
            }
            None => self.pq_scan(&inventory).await?,
        };
        let eligible: AHashSet<(TransactionId, u32)> = balance
            .utxos
            .iter()
            .filter(|u| u.mature && !u.reserved && only.is_none_or(|o| o.contains(&(u.transaction_id, u.index))))
            .map(|u| (u.transaction_id, u.index))
            .collect();
        let mut candidates: Vec<RpcUtxosByAddressesEntry> =
            entries.into_iter().filter(|e| eligible.contains(&(e.outpoint.transaction_id, e.outpoint.index))).collect();
        candidates.sort_by_key(|e| std::cmp::Reverse(e.utxo_entry.amount));
        let sweep = change_address.is_none();
        let required_inputs = if sweep || only.is_some() { eligible.len() } else { 0 };
        if required_inputs > pq_standard_max_inputs(profile.payment_suite()) {
            return Err(Error::custom("selected inputs exceed the standard relay limit for this profile"));
        }
        if !intent.from.is_empty()
            && (eligible.len() != intent.from.len()
                || !intent.from.iter().all(|(txid, index)| eligible.contains(&(TransactionId::from_bytes(*txid), *index))))
        {
            return Err(Error::custom("the selected spendable outputs changed since confirmation; cancel and confirm a new payment"));
        }
        if sweep {
            let total: u64 = candidates.iter().map(|e| e.utxo_entry.amount).sum();
            if total != amount {
                return Err(Error::custom("the spendable outputs changed since the send-all was confirmed; start a new one"));
            }
        }
        let change_address = change_address.unwrap_or_else(|| destination.clone());
        // only the selected outputs: the generator may spend nothing else
        let by_outpoint: AHashMap<(TransactionId, u32), &PqUtxo> = balance
            .utxos
            .iter()
            .filter(|u| eligible.contains(&(u.transaction_id, u.index)))
            .map(|u| ((u.transaction_id, u.index), u))
            .collect();

        let settings = GeneratorSettings::try_new_with_iterator(
            self.network_id()?,
            Box::new(candidates.into_iter().map(UtxoEntryReference::from)),
            None,
            change_address.clone(),
            1,
            1,
            PaymentDestination::from(PaymentOutput::new(destination.clone(), amount)),
            Some(PQ_FEE_RATE),
            if sweep { Fees::ReceiverPays(0) } else { Fees::SenderPays(0) },
            None,
            None,
            None,
        )?
        .with_include_delegation_id(false);
        let generator = Generator::try_new_with_required_inputs(settings, None, None, required_inputs)?;
        let pending = generator.generate_transaction()?.ok_or_else(|| Error::custom("no transaction was generated"))?;
        if !pending.is_final() || generator.generate_transaction()?.is_some() {
            return Err(Error::custom("this payment needs more than one transaction; unsupported"));
        }
        let fee_limit = intent.max_fee;
        if pending.fees() > fee_limit {
            return Err(Error::custom(format!("the fee {} exceeds the confirmed maximum {fee_limit}", pending.fees())));
        }
        let unsigned = pending.signable_transaction();
        if required_inputs != 0 && unsigned.tx.inputs.len() != required_inputs {
            return Err(Error::custom("the generator did not include every confirmed input"));
        }
        let mut keys = vec![];
        let mut seen = AHashSet::new();
        for input in &unsigned.tx.inputs {
            let outpoint = &input.previous_outpoint;
            let commitment = by_outpoint
                .get(&(outpoint.transaction_id, outpoint.index))
                .ok_or_else(|| Error::custom("the generator selected an unconfirmed input"))?
                .commitment;
            if seen.insert(commitment) {
                let record = inventory.find_key(&commitment).ok_or_else(|| Error::custom("an owned output without its key"))?;
                keys.push(record.reconstruct(&intent.chain)?);
            }
        }
        if self.pq_profile()? != profile {
            return Err(Error::custom("the selected payment profile changed before signing"));
        }
        let signer = PqPaymentSigner::new(intent.chain, keys)?;
        let signed: Transaction = signer.try_sign(unsigned, pending.addresses())?.tx;

        // the shape the operation confirmed: payment first, change (if any) to the reserved key; a send-all has one
        // output to the destination, worth the confirmed total minus the fee
        let to_script = kaspa_txscript::pay_to_address_script(destination).map_err(|e| Error::custom(e.to_string()))?;
        let paid = if sweep { signed.outputs.len() == 1 } else { signed.outputs.first().map(|o| o.value) == Some(amount) };
        if !paid || signed.outputs.first().map(|o| &o.script_public_key) != Some(&to_script) || signed.outputs.len() > 2 {
            return Err(Error::custom("the generated transaction does not pay the confirmed destination and amount"));
        }
        let change = match signed.outputs.get(1) {
            Some(output) => {
                let commitment = extract_pq_commitment(&output.script_public_key).map_err(|e| Error::custom(e.to_string()))?;
                if change_address.payload.as_slice() != commitment.as_slice() {
                    return Err(Error::custom("the change output is not the reserved change destination"));
                }
                Some((commitment, output.value))
            }
            None => None,
        };
        let inputs = signed
            .inputs
            .iter()
            .map(|input| {
                let u = by_outpoint
                    .get(&(input.previous_outpoint.transaction_id, input.previous_outpoint.index))
                    .ok_or_else(|| Error::custom("the generator spent an output the wallet did not select"))?;
                Ok(ReservedInput {
                    transaction_id: u.transaction_id.as_bytes(),
                    index: u.index,
                    amount: u.amount,
                    commitment: u.commitment,
                })
            })
            .collect::<Result<Vec<_>>>()?;
        let total_in: u64 = inputs.iter().map(|i| i.amount).sum();
        let total_out: u64 = signed.outputs.iter().map(|o| o.value).sum();
        let fee = total_in.checked_sub(total_out).ok_or_else(|| Error::custom("outputs exceed inputs"))?;
        if fee != pending.fees() || (sweep && amount.checked_sub(fee) != signed.outputs.first().map(|output| output.value)) {
            return Err(Error::custom("the signed payment does not match the confirmed fee and amount"));
        }
        self.pq_update(secret, |inv| inv.attach_signed(operation, inputs, change, fee, signed)).await
    }

    /// Submits the operation's original signed bytes after durably marking it possibly submitted.
    async fn pq_submit(&self, secret: &Secret, operation: &str, allow_restored: bool) -> Result<PqPaymentStatus> {
        self.pq_submit_scoped(secret, operation, allow_restored, false).await
    }

    async fn pq_submit_scoped(
        &self,
        secret: &Secret,
        operation: &str,
        allow_restored: bool,
        chain_only: bool,
    ) -> Result<PqPaymentStatus> {
        self.pq_verify_node().await?;
        // the selected chain from here on is where an acceptance of this transaction can appear; committed with the
        // possibly-submitted marker, before the first submission (a resubmission keeps the first anchor)
        let sink = self.rpc_api().get_block_dag_info().await?.sink.as_bytes();
        let transaction = self
            .pq_update(secret, |inv| {
                let transaction = inv.mark_submitting(operation, allow_restored)?;
                inv.anchor_operation(operation, sink)?;
                Ok(transaction)
            })
            .await?;
        // the writer is not held across the network call
        match self.rpc_api().submit_transaction((&transaction).into(), false).await {
            Ok(id) if id == transaction.id() => {
                self.pq_update(secret, |inv| inv.mark_submitted(operation)).await?;
            }
            Ok(id) => return Err(Error::custom(format!("the node reported transaction {id}, not {}", transaction.id()))),
            Err(err) => {
                // A refusal from this node does not prove that an earlier attempt never propagated: the operation
                // stays possibly submitted. Reconciliation may still find it accepted.
                let status = if chain_only {
                    self.pq_status_from_chain(secret, operation).await
                } else {
                    self.pq_status(secret, operation).await
                };
                if let Ok(reconciled) = status
                    && reconciled.accepted_now
                {
                    return Ok(reconciled);
                }
                return Err(Error::custom(format!("payment {operation} was not confirmed by the node ({err}); it stays pending")));
            }
        }
        Ok(PqPaymentStatus { operation: self.pq_operation(secret, operation).await?, accepted_now: false })
    }

    /// The only retry path: resubmits a signed or possibly submitted operation with its original bytes (never
    /// re-signs), or prepares an operation of this retry scope that was never signed. Unknown ids are refused. A
    /// restored operation that was only signed is resubmitted only with `allow_restored`.
    pub async fn pq_resume(&self, secret: &Secret, operation: &str, allow_restored: bool) -> Result<PaymentOperation> {
        Ok(self.pq_resume_with_status(secret, operation, allow_restored).await?.operation)
    }

    /// As for `pq_resume`, also reporting whether the node currently confirms acceptance.
    pub async fn pq_resume_with_status(&self, secret: &Secret, operation: &str, allow_restored: bool) -> Result<PqPaymentStatus> {
        let status = self.pq_status(secret, operation).await?;
        let op = &status.operation;
        match op.state {
            OperationState::Accepted | OperationState::Cancelled | OperationState::Abandoned => Ok(status),
            OperationState::Preparing if op.sweep => {
                let destination = Address::try_from(op.destination.as_str())?;
                self.pq_prepare(secret, operation, &destination, op.amount, None).await?;
                self.pq_submit(secret, operation, false).await
            }
            OperationState::Preparing => {
                let destination = Address::try_from(op.destination.as_str())?;
                let change = self
                    .pq_update(secret, |inv| inv.begin_operation(operation, &op.chain, &op.destination, op.amount, op.max_fee))
                    .await?;
                // a bounded-source payment resumes only from its confirmed source; it never falls back to the wallet
                let source = op.source.as_deref().map(Address::try_from).transpose()?;
                // the coin control confirmed with the intent still applies, and every selected output must still be
                // spendable (nothing is dropped silently on resume either)
                if source.is_none() && !op.from.is_empty() {
                    let balance = self.pq_balance(secret).await?;
                    for (txid, index) in &op.from {
                        let key = (TransactionId::from_bytes(*txid), *index);
                        if !balance.utxos.iter().any(|u| (u.transaction_id, u.index) == key && u.mature && !u.reserved) {
                            return Err(Error::custom(format!(
                                "a selected output of {operation} is no longer spendable; cancel it and confirm a new payment"
                            )));
                        }
                    }
                }
                let only: Option<AHashSet<(TransactionId, u32)>> =
                    (!op.from.is_empty()).then(|| op.from.iter().map(|(t, i)| (TransactionId::from_bytes(*t), *i)).collect());
                self.pq_prepare_from(secret, operation, &destination, op.amount, Some(change), only.as_ref(), source.as_ref()).await?;
                self.pq_submit_scoped(secret, operation, false, source.is_some()).await
            }
            _ => self.pq_submit(secret, operation, allow_restored).await,
        }
    }

    pub async fn pq_cancel(&self, secret: &Secret, operation: &str) -> Result<PaymentOperation> {
        self.pq_update(secret, |inv| inv.cancel_operation(operation)).await?;
        self.pq_operation(secret, operation).await
    }

    pub async fn pq_operation(&self, secret: &Secret, operation: &str) -> Result<PaymentOperation> {
        Ok(self.pq_inventory(secret).await?.operation(operation)?.clone())
    }

    /// Update the journal and return its last known state. Use `pq_status` for current confirmation.
    pub async fn pq_reconcile(&self, secret: &Secret, operation: &str) -> Result<PaymentOperation> {
        Ok(self.pq_status(secret, operation).await?.operation)
    }

    /// Retries only signed bytes from a bounded-source operation. An interrupted unsigned
    /// preparation must be cancelled and started again with an explicit source address.
    pub async fn pq_resume_from_chain(&self, secret: &Secret, operation: &str, allow_restored: bool) -> Result<PqPaymentStatus> {
        let status = self.pq_status_from_chain(secret, operation).await?;
        match status.operation.state {
            OperationState::Accepted | OperationState::Cancelled | OperationState::Abandoned => Ok(status),
            OperationState::Preparing => Err(Error::custom("the operation is unsigned; cancel it before selecting a source again")),
            _ => self.pq_submit_scoped(secret, operation, allow_restored, true).await,
        }
    }

    /// Reconciles a bounded-source payment without loading any address UTXO set.
    pub async fn pq_status_from_chain(&self, secret: &Secret, operation: &str) -> Result<PqPaymentStatus> {
        let inventory = self.pq_inventory(secret).await?;
        let stored = inventory.operation(operation)?.clone();
        if !matches!(stored.state, OperationState::Submitting | OperationState::Submitted | OperationState::Accepted) {
            return Ok(PqPaymentStatus { operation: stored, accepted_now: false });
        }
        let chain = match (stored.txid(), inventory.operation_chain(operation).cloned()) {
            (Some(txid), Some(chain)) => {
                bounded(self.pq_verify_node(), now_ms() + WATCH_STEP_MS, "node identity check").await?;
                match self.pq_chain_acceptance_for(txid, &chain).await {
                    Ok(acceptance) => acceptance,
                    Err(_) if matches!(stored.state, OperationState::Submitting | OperationState::Submitted) => None,
                    Err(err) => return Err(err),
                }
            }
            _ => None,
        };
        self.pq_update(secret, |inventory| {
            let accepted_now = inventory.reconcile_observed(operation, &NodeEvidence { chain, ..Default::default() })?;
            Ok(PqPaymentStatus { operation: inventory.operation(operation)?.clone(), accepted_now })
        })
        .await
    }

    /// Reads the node's current view of a submitted, possibly submitted or accepted operation. Require exact
    /// transaction evidence: an unspent output of this transaction or a descendant whose signed inputs link back
    /// to it. A conflicting spend or vanished outputs without a known descendant leave a not-yet-accepted outcome
    /// unknown; once accepted, an input back in the UTXO set or selected-chain evidence that it is no longer accepted reopens it. A mempool entry marks it
    /// submitted; absence from the mempool proves nothing.
    pub async fn pq_status(&self, secret: &Secret, operation: &str) -> Result<PqPaymentStatus> {
        let inventory = self.pq_inventory(secret).await?;
        let op = inventory.operation(operation)?.clone();
        let Some(txid) = op.txid() else { return Ok(PqPaymentStatus { operation: op, accepted_now: false }) };
        if !matches!(op.state, OperationState::Submitting | OperationState::Submitted | OperationState::Accepted) {
            return Ok(PqPaymentStatus { operation: op, accepted_now: false });
        }
        self.pq_verify_node().await?;
        let rpc = self.rpc_api();
        // one query over the inputs' keys, the destination and the change key: inputs and own outputs in one view
        let mut addresses = AHashSet::new();
        for input in &op.inputs {
            let key = inventory.find_key(&input.commitment).ok_or_else(|| Error::custom("an input without its key"))?;
            addresses.insert(key.address(&op.chain)?);
        }
        addresses.insert(Address::try_from(op.destination.as_str())?);
        if let Some((commitment, _)) = &op.change
            && let Some(key) = inventory.find_key(commitment)
        {
            addresses.insert(key.address(&op.chain)?);
        }
        // A stored descendant can have been signed but never accepted. Observe exact descendant outputs in
        // the same RPC snapshot; a local reservation or a historical Accepted marker alone is not proof.
        let descendants = inventory.descendant_operations(&op);
        for descendant in &descendants {
            addresses.insert(Address::try_from(descendant.destination.as_str())?);
            if let Some((commitment, _)) = &descendant.change
                && let Some(key) = inventory.find_key(commitment)
            {
                addresses.insert(key.address(&descendant.chain)?);
            }
        }
        let entries = rpc.get_utxos_by_addresses(addresses.into_iter().collect()).await?;
        let unspent: AHashSet<([u8; 32], u32)> =
            entries.iter().map(|e| (e.outpoint.transaction_id.as_bytes(), e.outpoint.index)).collect();
        let visible_txids: AHashSet<TransactionId> = entries.iter().map(|e| e.outpoint.transaction_id).collect();
        let mut evidence = NodeEvidence {
            any_input_unspent: op.inputs.iter().any(|i| unspent.contains(&(i.transaction_id, i.index))),
            own_output_present: visible_txids.contains(&txid),
            spent_by_later_operation: descendants.iter().any(|o| o.txid().is_some_and(|id| visible_txids.contains(&id))),
            in_mempool: false,
            chain: None,
        };
        if evidence.any_input_unspent || !(evidence.own_output_present || evidence.spent_by_later_operation) {
            evidence.in_mempool = rpc.get_mempool_entry(txid, false, false).await.is_ok();
        }
        // An unreadable chain (an anchor below the node's retention root, a chain changing while paged) gives no
        // answer: the UTXO evidence above decides alone, as for an operation without an anchor.
        if let Some(chain) = inventory.operation_chain(operation) {
            evidence.chain = self.pq_chain_acceptance_for(txid, chain).await.unwrap_or(None);
        }
        self.pq_update(secret, |inv| {
            let accepted_now = inv.reconcile_observed(operation, &evidence)?;
            Ok(PqPaymentStatus { operation: inv.operation(operation)?.clone(), accepted_now })
        })
        .await
    }

    /// The selected chain's answer for an operation's chain record: read from its accepting block or anchor or, for an
    /// acceptance dropped by a version 2 migration (neither is known, and none is invented), from the node's retention
    /// root. A transaction accepted before that root stays unproven: the operation stays unresolved.
    async fn pq_chain_acceptance_for(&self, txid: TransactionId, chain: &OperationChain) -> Result<Option<ChainAcceptance>> {
        let start = match chain.needs_chain_proof() {
            true => {
                let dag =
                    bounded(async { Ok(self.rpc_api().get_block_dag_info().await?) }, now_ms() + WATCH_STEP_MS, "DAG info").await?;
                Some(dag.pruning_point_hash.as_bytes())
            }
            false => chain.anchor,
        };
        self.pq_chain_acceptance(txid, chain.accepting_block, start).await
    }

    /// Whether the node's current selected chain accepts `txid`, read with `get_virtual_chain_from_block` from the
    /// block that last accepted it or else from the operation's anchor. Still on the chain, the accepting block still
    /// accepts it. Otherwise (it was reorganized away, or only the anchor is known) the chain blocks added since are
    /// searched, page by page from the last one returned, up to the current sink. None without a starting block.
    async fn pq_chain_acceptance(
        &self,
        txid: TransactionId,
        accepting: Option<[u8; 32]>,
        anchor: Option<[u8; 32]>,
    ) -> Result<Option<ChainAcceptance>> {
        const MAX_PAGES: usize = 64;
        // the whole read, every page included, ends within this; a longer one is unreadable, never an answer
        const CHAIN_READ_MS: u64 = 30_000;
        let Some(start) = accepting.or(anchor) else { return Ok(None) };
        let rpc = self.rpc_api();
        let mut from = kaspa_hashes::Hash::from_bytes(start);
        let read_deadline = now_ms() + CHAIN_READ_MS;
        for page in 0..MAX_PAGES {
            if now_ms() >= read_deadline {
                return Err(Error::custom(format!("the selected chain could not be read within {CHAIN_READ_MS} ms")));
            }
            let view = bounded(
                async { Ok(rpc.get_virtual_chain_from_block(from, true, None).await?) },
                read_deadline.min(now_ms() + WATCH_STEP_MS),
                "selected-chain acceptance query",
            )
            .await?;
            if page == 0 {
                if accepting.is_some() && !view.removed_chain_block_hashes.contains(&from) {
                    return Ok(Some(ChainAcceptance::AcceptedBy(start)));
                }
            } else if !view.removed_chain_block_hashes.is_empty() {
                return Err(Error::custom("the selected chain changed while it was read"));
            }
            if let Some(found) = view.accepted_transaction_ids.iter().find(|a| a.accepted_transaction_ids.contains(&txid)) {
                return Ok(Some(ChainAcceptance::AcceptedBy(found.accepting_block_hash.as_bytes())));
            }
            match view.added_chain_block_hashes.last() {
                Some(last) => from = *last,
                None => return Ok(Some(ChainAcceptance::NotAccepted)),
            }
        }
        Err(Error::custom("the selected chain since the operation is too long to read"))
    }

    /// Current milliseconds, for receipts.
    pub fn pq_now_ms(&self) -> u64 {
        now_ms()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(not(target_arch = "wasm32"))]
    use kaspa_wrpc_client::WrpcEncoding;

    // Existing durability and reconnect fixtures deliberately retain their original pilot identity.
    fn params() -> kaspa_consensus_core::config::params::Params {
        PqProfile::Devnet1.params()
    }

    fn chain_id() -> Result<[u8; 32]> {
        profile_chain_id(PqProfile::Devnet1)
    }

    fn valid_pq_server_info() -> kaspa_rpc_core::GetServerInfoResponse {
        let params = params();
        kaspa_rpc_core::GetServerInfoResponse {
            rpc_api_version: 1,
            rpc_api_revision: 1,
            server_version: "test".to_string(),
            network_id: params.net,
            has_utxo_index: true,
            is_synced: true,
            virtual_daa_score: 0,
            has_stealth_support: false,
            has_mldsa_master: false,
            mldsa_master_enabled: false,
            mldsa_master_activation_daa: None,
            pq_chain_id: Some(kaspa_hashes::Hash::from_bytes(chain_id().unwrap())),
            genesis_hash: Some(params.genesis.hash),
            pq_payment_version: Some(kaspa_consensus_core::constants::PQ_PAYMENT_CONTRACT_VERSION),
        }
    }

    #[test]
    fn a_payment_that_cannot_be_covered_says_why() {
        let utxo = |amount, mature, reserved| PqUtxo {
            transaction_id: TransactionId::from_bytes([1; 32]),
            index: 0,
            amount,
            address: Address::new(kaspa_addresses::Prefix::Testnet, kaspa_addresses::Version::PubKey, &[0; 32]),
            commitment: [0; 32],
            block_daa_score: 0,
            is_coinbase: true,
            mature,
            reserved,
        };
        let balance = |utxos| PqBalance { virtual_daa_score: 1, destinations: 1, utxos };
        let text = |b: PqBalance| b.insufficient(50, b.spendable()).to_string();
        assert_eq!(text(balance(vec![])), "Insufficient funds: 50 sompi needed, 0 spendable");
        assert_eq!(
            text(balance(vec![utxo(7, true, false), utxo(100, false, false), utxo(20, true, true)])),
            "Insufficient funds: 50 sompi needed, 7 spendable, 100 in mining rewards that are not mature yet, \
             20 held by unfinished payments (see pq status)"
        );
    }

    // ~~~ wrong-network refusal (Testnet consumer contract): every binding comes from the one profile lookup

    #[test]
    fn a_node_with_the_old_empty_payload_contract_is_refused() {
        let mut info = valid_pq_server_info();
        info.pq_payment_version = Some(1);
        assert!(verify_pq_server_info(&info, PqProfile::Devnet1).is_err());
    }

    /// The profile's identity is the only one accepted: a node of any other existing network (ordinary devnet with
    /// its own genesis and no PQ chain ID, simnet, testnet, mainnet), or one that claims the profile's chain ID and
    /// genesis under another network id, is refused before anything is read from it.
    #[test]
    fn a_node_of_another_network_is_refused() {
        use kaspa_consensus_core::config::params::{DEVNET_PARAMS, MAINNET_PARAMS, SIMNET_PARAMS, TESTNET_PARAMS};
        verify_pq_server_info(&valid_pq_server_info(), PqProfile::Devnet1).expect("the profile's own node");
        for other in [DEVNET_PARAMS, SIMNET_PARAMS, TESTNET_PARAMS, MAINNET_PARAMS] {
            let mut info = valid_pq_server_info();
            (info.network_id, info.genesis_hash, info.pq_chain_id, info.pq_payment_version) =
                (other.net, Some(other.genesis.hash), None, None);
            let err = verify_pq_server_info(&info, PqProfile::Devnet1).expect_err(&format!("{} node", other.net));
            assert!(err.to_string().contains("not on this wallet's PQ profile"), "{}: {err}", other.net);
            let mut claims = valid_pq_server_info();
            claims.network_id = other.net;
            if other.net != params().net {
                let err =
                    verify_pq_server_info(&claims, PqProfile::Devnet1).expect_err(&format!("profile identity under {}", other.net));
                assert!(err.to_string().contains("expected"), "{}: {err}", other.net);
            }
        }
    }

    /// The wallet's own network setting is checked before a node is asked: only the profile's network id passes.
    #[test]
    fn a_wallet_set_to_another_network_is_refused() {
        use kaspa_consensus_core::network::NetworkType;
        profile_for_network(params().net).expect("the profile's network");
        for other in [NetworkType::Simnet, NetworkType::Testnet, NetworkType::Mainnet] {
            let network = if other == NetworkType::Testnet { NetworkId::with_suffix(other, 10) } else { NetworkId::new(other) };
            let err = profile_for_network(network).expect_err(&format!("{network}"));
            assert!(err.to_string().contains("PQ payments need network"), "{err}");
        }
    }

    /// pq_send and pq_send_all refuse a destination of another network before any intent is recorded: the profile's
    /// prefix with the ML-DSA version is the only accepted form. (The address type itself already refuses to build a
    /// compact PQ version under any other prefix, or another version under the PQ prefix.)
    #[test]
    fn a_destination_of_another_network_is_refused() {
        let payload = [0x33; 32];
        let own = Address::new(params().prefix(), kaspa_addresses::Version::PubKeyMLDSAHash, &payload);
        check_pq_destination(&own, PqProfile::Devnet1).expect("the profile's compact PQ destination");
        check_pq_destination(&Address::try_from(String::from(&own).as_str()).unwrap(), PqProfile::Devnet1).expect("its parsed form");
        for prefix in [Prefix::Mainnet, Prefix::Testnet, Prefix::Simnet, Prefix::Devnet] {
            for version in [kaspa_addresses::Version::PubKey, kaspa_addresses::Version::ScriptHash] {
                let other = Address::try_from(String::from(&Address::new(prefix, version, &payload)).as_str()).unwrap();
                let err = check_pq_destination(&other, PqProfile::Devnet1).expect_err(&format!("{other}"));
                assert!(err.to_string().contains("is not a compact PQ destination on"), "{err}");
            }
        }
    }

    #[test]
    fn explicit_profiles_require_matching_network_identity_and_destinations() {
        for (profile, other) in [
            (PqProfile::Testnet2, PqProfile::Devnet1),
            (PqProfile::Devnet1, PqProfile::Testnet2),
            (PqProfile::Testnet3, PqProfile::Testnet2),
        ] {
            let params = profile.params();
            assert_eq!(profile_for_network(params.net).unwrap(), profile);
            let mut info = valid_pq_server_info();
            info.network_id = params.net;
            info.pq_payment_version = Some(profile.admission_version());
            info.genesis_hash = Some(params.genesis.hash);
            info.pq_chain_id = Some(kaspa_hashes::Hash::from_bytes(profile_chain_id(profile).unwrap()));
            verify_pq_server_info(&info, profile).unwrap();
            assert!(verify_pq_server_info(&info, other).is_err());
            info.pq_payment_version = Some(if profile == PqProfile::Devnet1 { 3 } else { 2 });
            assert!(verify_pq_server_info(&info, profile).is_err());
            let destination = Address::new(profile.prefix(), kaspa_addresses::Version::PubKeyMLDSAHash, &[0x33; 32]);
            check_pq_destination(&destination, profile).unwrap();
            assert!(check_pq_destination(&destination, other).is_err());
        }
        assert!(profile_for_network(NetworkId::with_suffix(NetworkType::Devnet, 31)).is_err());
        assert!(profile_for_network(NetworkId::with_suffix(NetworkType::Testnet, 1)).is_err());
        assert!(profile_for_network(NetworkId::with_suffix(NetworkType::Devnet, 32)).is_err());
    }

    #[test]
    fn a_stalled_stop_is_aborted_once_and_reported_within_its_bound() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
        // a stop that never finishes: one abort, then an error after two windows, never a hang
        let aborts = Arc::new(AtomicUsize::new(0));
        let counted = aborts.clone();
        let started = std::time::Instant::now();
        let stalled = runtime.block_on(stop_within_bound(futures::future::pending(), move || {
            counted.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }));
        let elapsed = started.elapsed();
        assert!(stalled.expect_err("a stop that never ends is reported").to_string().contains("did not stop"));
        assert_eq!(aborts.load(Ordering::SeqCst), 1, "the transport is aborted exactly once");
        assert!(elapsed >= std::time::Duration::from_millis(2 * WATCH_CLEANUP_MS), "{elapsed:?}");
        assert!(elapsed < std::time::Duration::from_millis(2 * WATCH_CLEANUP_MS + 1000), "{elapsed:?}");

        // a stop that finishes only after the abort is not cancelled and restarted: the same stop completes
        let (release, released) = workflow_core::channel::oneshot::<()>();
        let polls = Arc::new(AtomicUsize::new(0));
        let polled = polls.clone();
        let result = runtime.block_on(stop_within_bound(
            async move {
                polled.fetch_add(1, Ordering::SeqCst);
                released.recv().await.map_err(|e| Error::custom(e.to_string()))
            },
            move || {
                release.try_send(()).unwrap();
                Ok(())
            },
        ));
        assert!(result.is_ok(), "{result:?}");
        assert_eq!(polls.load(Ordering::SeqCst), 1, "one stop, never a second one after a cut-off first");

        // the stop's own failure is returned as it is
        let failed = runtime.block_on(stop_within_bound(async { Err(Error::custom("broken transport")) }, || Ok(())));
        assert!(failed.expect_err("a failed stop is not hidden").to_string().contains("broken transport"));
    }

    /// A minimal wRPC (JSON) peer on a local socket for the temporary watch client: real TCP, real WebSocket framing,
    /// scripted answers. It records every request method and when the client closed each connection.
    #[cfg(not(target_arch = "wasm32"))]
    mod peer {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};
        use std::sync::{Arc, Mutex};
        use std::time::Instant;

        #[derive(Clone)]
        pub enum Answer {
            /// accept TCP, never complete the WebSocket handshake
            StallHandshake,
            /// complete the handshake, never answer a request
            StallRpc,
            /// answer `getServerInfo` with this, every other request with `{}`
            Identity(Box<kaspa_rpc_core::GetServerInfoResponse>),
            /// answer `getServerInfo` with this, then drop the socket a moment later (mid-stream)
            IdentityThenDrop(Box<kaspa_rpc_core::GetServerInfoResponse>),
            /// a scripted node
            Node(Arc<Node>),
        }

        /// Replies by method (`{}` for any other), text frames sent unsolicited, and an optional drop.
        #[derive(Default)]
        pub struct Node {
            pub replies: Vec<(&'static str, serde_json::Value)>,
            /// given instead of `replies` once a test puts them here
            pub later: Mutex<Vec<(&'static str, serde_json::Value)>>,
            /// sent right after the WebSocket handshake
            pub on_open: Mutex<Vec<String>>,
            /// sent right after the reply to `subscribe`
            pub on_subscribe: Mutex<Vec<String>>,
            /// drop the socket this long after the reply to `subscribe`
            pub drop_after_subscribe_ms: Option<u64>,
            /// drop the socket instead of answering this method
            pub drop_on: Option<&'static str>,
        }

        #[derive(Default)]
        pub struct Log {
            pub methods: Vec<String>,
            /// every request's method and params
            pub requests: Vec<(String, serde_json::Value)>,
            /// unsolicited frames written: (connection number, frame)
            pub sent: Vec<(usize, String)>,
            /// connections the client closed (or that ended), when
            pub closed: Vec<Instant>,
            pub accepted: usize,
        }

        pub struct Peer {
            pub url: String,
            pub log: Arc<Mutex<Log>>,
        }

        /// Serves the next connection with `answers[0]`, the one after with `answers[1]`, ... (the last one repeats).
        pub fn start(answers: Vec<Answer>) -> Peer {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let url = format!("ws://{}", listener.local_addr().unwrap());
            let log = Arc::new(Mutex::new(Log::default()));
            let shared = log.clone();
            std::thread::spawn(move || {
                for (n, stream) in listener.incoming().enumerate() {
                    let Ok(stream) = stream else { return };
                    shared.lock().unwrap().accepted += 1;
                    let answer = answers[n.min(answers.len() - 1)].clone();
                    let log = shared.clone();
                    std::thread::spawn(move || {
                        serve(stream, n, answer, &log);
                        log.lock().unwrap().closed.push(Instant::now());
                    });
                }
            });
            Peer { url, log }
        }

        fn drain(mut stream: TcpStream) {
            let mut buf = [0u8; 1024];
            while matches!(stream.read(&mut buf), Ok(n) if n > 0) {}
        }

        fn serve(mut stream: TcpStream, connection: usize, answer: Answer, log: &Mutex<Log>) {
            let mut request = vec![];
            let mut byte = [0u8; 1];
            while !request.ends_with(b"\r\n\r\n") {
                match stream.read(&mut byte) {
                    Ok(1) => request.push(byte[0]),
                    _ => return,
                }
            }
            if matches!(answer, Answer::StallHandshake) {
                return drain(stream);
            }
            let request = String::from_utf8_lossy(&request).to_string();
            let key = request
                .lines()
                .find_map(|l| l.to_ascii_lowercase().starts_with("sec-websocket-key:").then(|| l[18..].trim().to_string()))
                .unwrap();
            use base64::Engine;
            use sha1::Digest;
            let accept = base64::engine::general_purpose::STANDARD
                .encode(sha1::Sha1::digest(format!("{key}258EAFA5-E914-47DA-95CA-C5AB0DC85B11").as_bytes()));
            let response = format!(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {accept}\r\n\r\n"
            );
            if stream.write_all(response.as_bytes()).is_err() {
                return;
            }
            let send = |stream: &mut TcpStream, frames: &[String]| {
                for frame in frames {
                    log.lock().unwrap().sent.push((connection, frame.clone()));
                    let _ = write_frame(stream, 0x1, frame.as_bytes());
                }
            };
            if let Answer::Node(node) = &answer {
                let frames = node.on_open.lock().unwrap().clone();
                send(&mut stream, &frames);
            }
            while let Some((opcode, payload)) = read_frame(&mut stream) {
                match opcode {
                    0x1 => {
                        let request: serde_json::Value = serde_json::from_slice(&payload).unwrap();
                        let method = request["method"].to_string().trim_matches('"').to_string();
                        log.lock().unwrap().methods.push(method.clone());
                        log.lock().unwrap().requests.push((method.clone(), request["params"].clone()));
                        if let Answer::Node(node) = &answer
                            && node.drop_on == Some(method.as_str())
                        {
                            let _ = stream.shutdown(std::net::Shutdown::Both);
                            return;
                        }
                        let params = match (&answer, method.to_ascii_lowercase().contains("serverinfo")) {
                            (Answer::StallRpc, _) => continue,
                            (Answer::Node(node), _) => node
                                .later
                                .lock()
                                .unwrap()
                                .iter()
                                .chain(&node.replies)
                                .find(|(m, _)| *m == method)
                                .map(|(_, v)| v.clone())
                                .unwrap_or(serde_json::json!({})),
                            (Answer::Identity(info) | Answer::IdentityThenDrop(info), true) => serde_json::to_value(&**info).unwrap(),
                            _ => serde_json::json!({}),
                        };
                        let reply = serde_json::json!({ "id": request["id"], "params": params }).to_string();
                        if write_frame(&mut stream, 0x1, reply.as_bytes()).is_err() {
                            return;
                        }
                        if let Answer::Node(node) = &answer
                            && method == "subscribe"
                        {
                            let frames = node.on_subscribe.lock().unwrap().clone();
                            send(&mut stream, &frames);
                            if let Some(ms) = node.drop_after_subscribe_ms {
                                std::thread::sleep(std::time::Duration::from_millis(ms));
                                let _ = stream.shutdown(std::net::Shutdown::Both);
                                return;
                            }
                        }
                        if matches!(answer, Answer::IdentityThenDrop(_)) {
                            std::thread::sleep(std::time::Duration::from_millis(300));
                            let _ = stream.shutdown(std::net::Shutdown::Both);
                            return;
                        }
                    }
                    0x8 => {
                        let _ = write_frame(&mut stream, 0x8, &payload);
                        return drain(stream);
                    }
                    0x9 => {
                        let _ = write_frame(&mut stream, 0xA, &payload);
                    }
                    _ => {}
                }
            }
        }

        fn read_frame(stream: &mut TcpStream) -> Option<(u8, Vec<u8>)> {
            let mut head = [0u8; 2];
            stream.read_exact(&mut head).ok()?;
            let mut len = (head[1] & 0x7f) as u64;
            if len == 126 {
                let mut b = [0u8; 2];
                stream.read_exact(&mut b).ok()?;
                len = u16::from_be_bytes(b) as u64;
            } else if len == 127 {
                let mut b = [0u8; 8];
                stream.read_exact(&mut b).ok()?;
                len = u64::from_be_bytes(b);
            }
            let mut mask = [0u8; 4];
            if head[1] & 0x80 != 0 {
                stream.read_exact(&mut mask).ok()?;
            }
            let mut payload = vec![0u8; len as usize];
            stream.read_exact(&mut payload).ok()?;
            payload.iter_mut().enumerate().for_each(|(i, b)| *b ^= mask[i % 4]);
            Some((head[0] & 0x0f, payload))
        }

        fn write_frame(stream: &mut TcpStream, opcode: u8, payload: &[u8]) -> std::io::Result<()> {
            let mut frame = vec![0x80 | opcode];
            match payload.len() {
                n if n < 126 => frame.push(n as u8),
                n if n <= u16::MAX as usize => {
                    frame.push(126);
                    frame.extend_from_slice(&(n as u16).to_be_bytes());
                }
                n => {
                    frame.push(127);
                    frame.extend_from_slice(&(n as u64).to_be_bytes());
                }
            }
            frame.extend_from_slice(payload);
            stream.write_all(&frame)
        }
    }

    /// Tasks alive on this test's own runtime: the temporary client's transport, reconnect, timeout, receiver,
    /// control and notifier tasks all run there, and nothing else does.
    #[cfg(not(target_arch = "wasm32"))]
    fn alive_tasks() -> usize {
        tokio::runtime::Handle::current().metrics().num_alive_tasks()
    }

    /// Waits up to `bound_ms` for every task of the runtime to end; returns how long that took.
    #[cfg(not(target_arch = "wasm32"))]
    async fn tasks_end_within(bound_ms: u64) -> std::time::Duration {
        let started = std::time::Instant::now();
        while alive_tasks() > 0 {
            assert!(
                started.elapsed() < std::time::Duration::from_millis(bound_ms),
                "{} temporary client tasks still alive after {bound_ms} ms",
                alive_tasks()
            );
            tokio::time::sleep(std::time::Duration::from_millis(10)).await;
        }
        started.elapsed()
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn watch_runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap()
    }

    /// A peer that accepts TCP and never completes the WebSocket handshake: the bounded connect gives up, and the real
    /// client's connect task, transport and background services all end within the connect budget plus the stop bound.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_stalled_watch_connect_stops_the_real_client_within_a_measured_bound() {
        let peer = peer::start(vec![peer::Answer::StallHandshake]);
        watch_runtime().block_on(async {
            assert_eq!(alive_tasks(), 0);
            let started = std::time::Instant::now();
            let Err(err) = open_watch_client(WrpcEncoding::SerdeJson, peer.url.clone(), now_ms() + 1000, PqProfile::Devnet1).await
            else {
                panic!("a stalled peer cannot become the watch connection")
            };
            assert!(err.to_string().contains("watch connect"), "{err}");
            let ended = tasks_end_within(WATCH_STOP_BOUND_MS).await;
            let total = started.elapsed();
            println!("stalled connect: error after {:?}, all client tasks ended {ended:?} later", total - ended);
            assert!(total < std::time::Duration::from_millis(1000 + WATCH_STOP_BOUND_MS), "{total:?}");
        });
        // the peer sees its socket closed: nothing is left connected to it
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while peer.log.lock().unwrap().closed.is_empty() {
            assert!(std::time::Instant::now() < deadline, "the stalled socket was never closed");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert!(peer.log.lock().unwrap().methods.is_empty());
    }

    /// The wallet's own RPC is on the expected chain, but the watch connection reaches another peer: wrong chain,
    /// wrong genesis or not synced. The actual second connection is checked; nothing is subscribed over it, and its
    /// client stops within the bound. A peer that never answers the check is treated the same way.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_watch_connection_to_another_chain_is_refused_before_any_subscription_and_stopped() {
        let valid = valid_pq_server_info();
        let mut wrong_chain = valid.clone();
        wrong_chain.pq_chain_id = Some(kaspa_hashes::Hash::from_bytes([0xA5; 32]));
        let mut wrong_genesis = valid.clone();
        wrong_genesis.genesis_hash = Some(kaspa_hashes::Hash::from_bytes([0x5A; 32]));
        let mut unsynced = valid.clone();
        unsynced.is_synced = false;
        for (name, answer, expected) in [
            ("wrong chain", peer::Answer::Identity(Box::new(wrong_chain)), "not on this wallet's PQ profile"),
            ("wrong genesis", peer::Answer::Identity(Box::new(wrong_genesis)), "not on this wallet's PQ profile"),
            ("unsynced", peer::Answer::Identity(Box::new(unsynced)), "not synced"),
            ("silent", peer::Answer::StallRpc, "watch node identity check did not return"),
        ] {
            let peer = peer::start(vec![answer]);
            watch_runtime().block_on(async {
                let Err(err) = open_watch_client(WrpcEncoding::SerdeJson, peer.url.clone(), now_ms() + 1500, PqProfile::Devnet1).await
                else {
                    panic!("{name}: a different peer must not become the watch connection")
                };
                assert!(err.to_string().contains(expected), "{name}: {err}");
                let ended = tasks_end_within(WATCH_STOP_BOUND_MS).await;
                println!("{name}: refused; all client tasks ended {ended:?} after the error");
            });
            let log = peer.log.lock().unwrap();
            assert_eq!(log.methods, vec!["getServerInfo".to_string()], "{name}: only the identity check reached the peer");
        }
    }

    /// Each (re)connection checks its own peer: after a valid connection served a subscription and was stopped,
    /// the next connection to the same URL reaches a peer on another chain and is refused. Trust is never reused.
    /// A peer that drops the socket mid-stream (a broken transport) is stopped within the same bound.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn every_watch_reconnect_revalidates_its_peer_and_every_end_stops_the_client() {
        let valid = valid_pq_server_info();
        let mut wrong_genesis = valid.clone();
        wrong_genesis.genesis_hash = Some(kaspa_hashes::Hash::from_bytes([0x5A; 32]));
        let peer = peer::start(vec![
            peer::Answer::Identity(Box::new(valid.clone())),
            peer::Answer::IdentityThenDrop(Box::new(valid)),
            peer::Answer::Identity(Box::new(wrong_genesis)),
        ]);
        watch_runtime().block_on(async {
            use kaspa_notify::connection::{ChannelConnection, ChannelType};
            use kaspa_notify::scope::UtxosChangedScope;
            // a valid peer: subscribed, then the normal end of the subscription
            let (watch, transport) = open_watch_client(WrpcEncoding::SerdeJson, peer.url.clone(), now_ms() + 3000, PqProfile::Devnet1)
                .await
                .expect("valid peer");
            let channel = workflow_core::channel::Channel::<kaspa_rpc_core::Notification>::unbounded();
            let listener =
                watch.register_new_listener(ChannelConnection::new("pq watch", channel.sender.clone(), ChannelType::Persistent));
            let owned = Address::new(params().prefix(), kaspa_addresses::Version::PubKeyMLDSAHash, &[7; 32]);
            watch.start_notify(listener, UtxosChangedScope::new(vec![owned]).into()).await.unwrap();
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while !peer.log.lock().unwrap().methods.iter().any(|m| m == "subscribe") {
                assert!(std::time::Instant::now() < deadline, "the subscription never reached the peer");
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            assert!(!transport.lost());
            let started = std::time::Instant::now();
            stop_watch_client(&watch, &transport, false).await.expect("normal stop");
            let ended = tasks_end_within(2 * WATCH_CLEANUP_MS).await;
            println!("normal end: stop returned after {:?}, all client tasks ended {ended:?} later", started.elapsed() - ended);
            drop(watch);

            // a broken transport: the peer drops the socket after the identity check. The WebSocket client then
            // reconnects by itself to whatever answers at the URL (here: a peer on another chain); that connection
            // is never trusted, and the stop also ends a reconnect attempt that is under way or has connected.
            let (watch, transport) = open_watch_client(WrpcEncoding::SerdeJson, peer.url.clone(), now_ms() + 3000, PqProfile::Devnet1)
                .await
                .expect("valid peer");
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while !transport.lost() {
                assert!(std::time::Instant::now() < deadline, "the dropped socket was never noticed");
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
            while !watch.rpc_client().is_connected() && std::time::Instant::now() < deadline {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            println!("broken transport: reconnected by itself = {}", watch.rpc_client().is_connected());
            assert!(transport.lost(), "a reconnected socket stays untrusted");
            let started = std::time::Instant::now();
            stop_watch_client(&watch, &transport, true).await.expect("stop after a broken transport");
            let ended = tasks_end_within(WATCH_STOP_BOUND_MS).await;
            println!("broken transport: stop returned after {:?}, all client tasks ended {ended:?} later", started.elapsed() - ended);
            drop(watch);

            // the reconnect reaches a peer on another chain: refused, nothing subscribed
            let Err(err) = open_watch_client(WrpcEncoding::SerdeJson, peer.url.clone(), now_ms() + 3000, PqProfile::Devnet1).await
            else {
                panic!("the reconnected peer must be checked again")
            };
            assert!(err.to_string().contains("not on this wallet's PQ profile"), "{err}");
            tasks_end_within(WATCH_STOP_BOUND_MS).await;
        });
        let log = peer.log.lock().unwrap();
        assert!(log.accepted >= 3);
        let subscriptions = log.methods.iter().filter(|m| *m == "subscribe").count();
        assert_eq!(log.methods.last().map(String::as_str), Some("getServerInfo"), "{:?}", log.methods);
        assert!(subscriptions >= 1, "{:?}", log.methods);
        // the last subscription request came before the refused peer's identity check
        let last_subscription = log.methods.iter().rposition(|m| m == "subscribe").unwrap();
        assert!(last_subscription < log.methods.len() - 1);
    }

    #[test]
    fn watch_connection_identity_rejects_wrong_chain_genesis_and_unsynced_peer() {
        let valid = valid_pq_server_info();
        assert!(verify_pq_server_info(&valid, PqProfile::Devnet1).is_ok());

        let mut wrong_chain = valid.clone();
        wrong_chain.pq_chain_id = Some(kaspa_hashes::Hash::from_bytes([0xA5; 32]));
        assert!(verify_pq_server_info(&wrong_chain, PqProfile::Devnet1).is_err());

        let mut wrong_genesis = valid.clone();
        wrong_genesis.genesis_hash = Some(kaspa_hashes::Hash::from_bytes([0x5A; 32]));
        assert!(verify_pq_server_info(&wrong_genesis, PqProfile::Devnet1).is_err());

        let mut unsynced = valid;
        unsynced.is_synced = false;
        assert!(verify_pq_server_info(&unsynced, PqProfile::Devnet1).is_err());
    }

    fn op(n: u8) -> (TransactionId, u32) {
        (TransactionId::from_bytes([n; 32]), 0)
    }

    #[test]
    fn repeated_and_unknown_changes_converge_to_one_record_per_outpoint() {
        let mut view = UtxoView::new();
        let add = UtxoChanges { added: vec![(op(1), 10), (op(2), 20)], removed: vec![] };
        assert_eq!(apply_utxo_changes(&mut view, &add), (2, 0, 0));
        assert_eq!(apply_utxo_changes(&mut view, &add), (0, 0, 2), "a repeated notification changes nothing");
        let spend = UtxoChanges { added: vec![(op(3), 5)], removed: vec![op(1), op(9)] };
        assert_eq!(apply_utxo_changes(&mut view, &spend), (1, 1, 1), "removing an unknown outpoint is a duplicate");
        assert_eq!(view, UtxoView::from_iter([(op(2), 20), (op(3), 5)]));
    }

    #[test]
    fn a_snapshot_plus_later_changes_loses_nothing_and_a_divergence_is_reported() {
        // the view follows notifications; a fresh query is taken while one more change is still queued
        let mut view = UtxoView::from_iter([(op(1), 10)]);
        let queued = UtxoChanges { added: vec![(op(2), 20)], removed: vec![] };
        let mut candidate = UtxoView::from_iter([(op(1), 10)]); // the query did not see op(2) yet
        apply_utxo_changes(&mut view, &queued);
        apply_utxo_changes(&mut candidate, &queued);
        assert_eq!(utxo_view_differences(&view, &candidate), 0, "a change queued after the query is no divergence");
        // a change the query already reflects is applied again as a duplicate, not twice
        let mut candidate = UtxoView::from_iter([(op(1), 10), (op(2), 20)]);
        assert_eq!(apply_utxo_changes(&mut candidate, &queued), (0, 0, 1));
        assert_eq!(utxo_view_differences(&view, &candidate), 0);
        // a missed notification, an extra one and a wrong amount are all counted
        let fresh = UtxoView::from_iter([(op(1), 10), (op(2), 21), (op(4), 1)]);
        let stale = UtxoView::from_iter([(op(1), 10), (op(2), 20), (op(3), 7)]);
        assert_eq!(utxo_view_differences(&stale, &fresh), 3);
        assert_eq!(utxo_view_differences(&fresh, &fresh), 0);
    }

    // ~~~ the gate in front of pq_send and pq_send_all (W0.8)

    /// A wallet on disk (its own durable writer) with no node: the selected chain's answers are scripted.
    #[cfg(not(target_arch = "wasm32"))]
    async fn wallet_on_disk(dir: &std::path::Path) -> (Wallet, Secret) {
        wallet_with_rpc(dir, None).await
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn wallet_with_rpc(dir: &std::path::Path, rpc: Option<Rpc>) -> (Wallet, Secret) {
        use crate::storage::interface::{CreateArgs, Interface};
        use crate::storage::local::interface::LocalStore;
        let secret = Secret::from("gate");
        let store = LocalStore::at_folder(dir.to_str().unwrap());
        let args = CreateArgs::new(Some("gate".into()), Some("gate".into()), EncryptionKind::XChaCha20Poly1305, None, false);
        store.create(&secret, args).await.unwrap();
        let wallet = Wallet::try_with_rpc(rpc, Arc::new(store), Some(params().net)).unwrap();
        wallet
            .pq_update(&secret, |inv| {
                let batch = inv.generate_batch(&chain_id()?, &[(KeyRole::Change, 4)])?;
                let digest = *inv.batch(batch)?.digest();
                inv.record_coverage(batch, &digest, [1; 32], 1)?;
                inv.acknowledge_custody(batch, &[1; 32], "kept offline", 2)
            })
            .await
            .unwrap();
        (wallet, secret)
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn candidate_refuses_every_root_command_without_changing_an_empty_wallet() {
        use crate::storage::interface::{CreateArgs, Interface};
        futures::executor::block_on(async {
            let dir = tempfile::tempdir().unwrap();
            let secret = Secret::from("gate");
            let store = LocalStore::at_folder(dir.path().to_str().unwrap());
            let args = CreateArgs::new(Some("gate".into()), Some("gate".into()), EncryptionKind::XChaCha20Poly1305, None, false);
            store.create(&secret, args).await.unwrap();
            store.commit(&secret).await.unwrap();
            let wallet = Wallet::try_with_rpc(None, Arc::new(store), Some(PqProfile::Testnet3.network_id())).unwrap();
            let path = dir.path().join("gate.wallet");
            let original = std::fs::read(&path).unwrap();
            for err in [
                wallet.pq_create_root(&secret).await.err().unwrap(),
                wallet.pq_pending_root_words(&secret).await.err().unwrap(),
                wallet.pq_restore_root(&secret, "").await.unwrap_err(),
                wallet.pq_confirm_root(&secret, "", "test").await.unwrap_err(),
            ] {
                assert!(err.to_string().contains("root is unsupported on pq-testnet-3"), "{err}");
            }
            assert!(wallet.pq_inventory(&secret).await.unwrap().is_empty());
            assert_eq!(std::fs::read(&path).unwrap(), original);
        });
    }

    /// Review of #165: the reuse acknowledgement is asked for before the node, the balance or the input count is
    /// consulted. This wallet has no node: reaching any later step would panic instead of answering.
    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn a_recovered_root_asks_for_the_acknowledgement_before_anything_else() {
        use crate::storage::interface::{CreateArgs, Interface};
        use crate::storage::local::interface::LocalStore;
        futures::executor::block_on(async {
            let dir = tempfile::tempdir().unwrap();
            let secret = Secret::from("gate");
            let store = LocalStore::at_folder(dir.path().to_str().unwrap());
            let args = CreateArgs::new(Some("gate".into()), Some("gate".into()), EncryptionKind::XChaCha20Poly1305, None, false);
            store.create(&secret, args).await.unwrap();
            let wallet = Wallet::try_with_rpc(None, Arc::new(store), Some(params().net)).unwrap();
            // public disposable test root
            let root = kaspa_wallet_keys::pq_payment_derivation::PqRoot::from_entropy(&[0x5a; 32]).unwrap();
            let words = root.words().unwrap();
            wallet.pq_restore_root(&secret, &words).await.unwrap();
            let to = Address::new(params().prefix(), kaspa_addresses::Version::PubKeyMLDSAHash, &[0x11; 32]);
            for err in [
                wallet.pq_send(&secret, &to, 100, 1000, false, None).await.expect_err("send"),
                wallet.pq_send_all(&secret, &to, 1000, false).await.expect_err("send-all"),
            ] {
                assert!(err.to_string().contains("pq root confirm"), "{err}");
            }
            assert!(wallet.pq_inventory(&secret).await.unwrap().operations().is_empty(), "nothing recorded");
            let mode = wallet.pq_confirm_root(&secret, &words, "reuse acknowledged").await.unwrap();
            assert_eq!(mode, crate::storage::payment_root::RootMode::Recovery);
            wallet.pq_inventory(&secret).await.unwrap().check_recovery_acknowledged().expect("acknowledged");
        });
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn switching_known_profiles_cannot_relabel_or_mutate_an_existing_wallet() {
        futures::executor::block_on(async {
            let dir = tempfile::tempdir().unwrap();
            let (wallet, secret) = wallet_on_disk(dir.path()).await;
            let path = dir.path().join("gate.wallet");
            let before = std::fs::read(&path).unwrap();
            let backup = wallet.store().wallet_export(&secret, WalletExportOptions { include_transactions: false }).await.unwrap();
            let original = borsh::to_vec(&wallet.pq_inventory(&secret).await.unwrap()).unwrap();
            wallet.pq_check_backup_profile(&secret, &backup).unwrap();

            for profile in [PqProfile::Testnet2, PqProfile::Testnet3] {
                wallet.set_network_id(&profile.network_id()).unwrap();
                assert!(wallet.pq_inventory(&secret).await.is_err());
                assert!(wallet.pq_generate_keys(&secret, 1, 0, 0).await.is_err());
                assert!(wallet.pq_receive_address(&secret, "foreign").await.is_err());
                assert!(wallet.pq_payout_address(&secret).await.is_err());
                assert!(wallet.pq_check_backup_profile(&secret, &backup).is_err());
                assert_eq!(std::fs::read(&path).unwrap(), before, "refusal and restore preflight must not write");
            }
            wallet.set_network_id(&PqProfile::Devnet1.network_id()).unwrap();
            assert_eq!(borsh::to_vec(&wallet.pq_inventory(&secret).await.unwrap()).unwrap(), original);
            wallet.pq_check_backup_profile(&secret, &backup).unwrap();
            wallet.store().close().await.unwrap();
        });
    }

    #[test]
    #[cfg(not(target_arch = "wasm32"))]
    fn compact_pq_profiles_refuse_ordinary_accounts_before_wallet_mutation() {
        use crate::account::variants::{
            keypair::Keypair,
            mldsa_master::{MasterStatus, MldsaMasterAccount},
            resident::Resident,
        };
        use crate::storage::PrvKeyDataId;
        use crate::wallet::args::{AccountCreateArgsBip32, AccountCreateArgsBip32Watch, WalletCreateArgs};
        use kaspa_mldsa::MlDsaLevel;
        use kaspa_wallet_keys::keypair_mldsa::MlDsaKeypair;

        futures::executor::block_on(async {
            let dir = tempfile::tempdir().unwrap();
            let (wallet, secret) = wallet_on_disk(dir.path()).await;
            let wallet = Arc::new(wallet);
            let path = dir.path().join("gate.wallet");
            let before = std::fs::read(&path).unwrap();
            let original = borsh::to_vec(&wallet.pq_inventory(&secret).await.unwrap()).unwrap();
            let key_id = PrvKeyDataId::new(7);
            let public_key =
                secp256k1::PublicKey::from_secret_key(secp256k1::SECP256K1, &secp256k1::SecretKey::from_slice(&[1; 32]).unwrap());
            // Construct supported legacy account objects before switching networks. Their
            // later address reads must also return errors rather than panic.
            let keypair = Keypair::try_new(&wallet, None, public_key, key_id, false).await.unwrap();
            let resident = Resident::try_load(&wallet, public_key, None).await.unwrap();
            let master_key = MlDsaKeypair::random(MlDsaLevel::Level2).unwrap();
            let master = MldsaMasterAccount::try_new(
                &wallet,
                None,
                key_id,
                master_key.anchor(),
                master_key.public_key_bytes().to_vec(),
                MlDsaLevel::Level2,
                0,
                MasterStatus::Active,
                vec![],
            )
            .await
            .unwrap();
            assert!(keypair.receive_address().is_ok() && resident.receive_address().is_ok() && master.receive_address().is_ok());

            wallet.set_network_id(&PqProfile::Testnet2.network_id()).unwrap();
            let results = [
                wallet.create_account_bip32(&secret, key_id, None, AccountCreateArgsBip32::new(None, None)).await,
                wallet.create_account_legacy(&secret, key_id, None).await,
                wallet.create_account_keypair(&secret, None, key_id, None, false).await,
                wallet.create_account_mldsa_master(&secret, key_id, MlDsaLevel::Level2, None).await,
                wallet.create_account_multisig(&secret, vec![], vec![], None, 1).await,
                wallet.create_account_bip32_watch(&secret, AccountCreateArgsBip32Watch::new(None, vec![])).await,
                wallet.create_account_stealth(&secret, key_id, None, None, None).await,
            ];
            for result in results {
                assert!(result.err().expect("ordinary account must be refused").to_string().contains("ordinary accounts"));
            }
            let args = WalletCreateArgs::new(None, Some("gate".into()), EncryptionKind::XChaCha20Poly1305, None, true);
            let error = wallet
                .create_wallet_with_accounts(&secret, args, None, None, kaspa_bip32::WordCount::Words12, None)
                .await
                .err()
                .expect("ordinary wallet creation must be refused before overwrite");
            assert!(error.to_string().contains("ordinary accounts"));
            assert!(Keypair::try_new(&wallet, None, public_key, key_id, false).await.is_err());
            assert!(Resident::try_load(&wallet, public_key, None).await.is_err());
            assert!(
                MldsaMasterAccount::try_new(
                    &wallet,
                    None,
                    key_id,
                    master_key.anchor(),
                    master_key.public_key_bytes().to_vec(),
                    MlDsaLevel::Level2,
                    0,
                    MasterStatus::Active,
                    vec![],
                )
                .await
                .is_err()
            );
            for account in [&keypair as &dyn Account, &resident as &dyn Account, &master as &dyn Account] {
                assert!(account.receive_address().is_err());
                assert!(account.change_address().is_err());
            }
            assert_eq!(std::fs::read(&path).unwrap(), before, "unsupported ordinary commands must preserve the wallet");
            wallet.set_network_id(&PqProfile::Devnet1.network_id()).unwrap();
            assert_eq!(borsh::to_vec(&wallet.pq_inventory(&secret).await.unwrap()).unwrap(), original);
            assert!(keypair.receive_address().is_ok() && resident.receive_address().is_ok() && master.receive_address().is_ok());
            wallet.store().close().await.unwrap();
        });
    }

    fn signed_tx(n: u8) -> Transaction {
        use kaspa_consensus_core::{subnets::SUBNETWORK_ID_NATIVE, tx::*};
        let input = TransactionInput::new(TransactionOutpoint::new(kaspa_hashes::Hash::from_bytes([n; 32]), 0), vec![n; 8], 0, 1);
        Transaction::new(
            0,
            vec![input],
            vec![TransactionOutput::new(1, ScriptPublicKey::from_vec(1, vec![n; 32]))],
            0,
            SUBNETWORK_ID_NATIVE,
            0,
            vec![],
        )
    }

    /// An ordinary payment (or a send-all) that was submitted at anchor [n; 32] and accepted by block [n + 100; 32].
    #[cfg(not(target_arch = "wasm32"))]
    async fn accepted_payment(wallet: &Wallet, secret: &Secret, id: &str, to: &str, amount: u64, sweep: bool, n: u8) -> TransactionId {
        let tx = signed_tx(n);
        let txid = tx.id();
        wallet
            .pq_update(secret, |inv| {
                let input = ReservedInput { transaction_id: [n; 32], index: 0, amount, commitment: inv.keys()[0].commitment };
                let chain = chain_id()?;
                match sweep {
                    true => inv.begin_sweep(id, &chain, to, amount, 50)?,
                    false => {
                        inv.begin_operation(id, &chain, to, amount, 50)?;
                    }
                }
                inv.attach_signed(id, vec![input], None, 10, tx)?;
                inv.mark_submitting(id, false)?;
                inv.anchor_operation(id, [n; 32])?;
                inv.reconcile(id, &NodeEvidence { chain: Some(ChainAcceptance::AcceptedBy([n + 100; 32])), ..Default::default() })
            })
            .await
            .unwrap();
        assert_eq!(wallet.pq_operation(secret, id).await.unwrap().state, OperationState::Accepted);
        txid
    }

    /// A scripted selected chain: records every read and gives `answer` for it.
    #[cfg(not(target_arch = "wasm32"))]
    fn scripted_chain(
        answer: impl Fn() -> Result<Option<ChainAcceptance>> + Clone,
        reads: Arc<std::sync::Mutex<Vec<(TransactionId, OperationChain)>>>,
    ) -> impl FnMut(TransactionId, OperationChain) -> futures::future::Ready<Result<Option<ChainAcceptance>>> {
        move |txid, chain| {
            reads.lock().unwrap().push((txid, chain));
            futures::future::ready(answer())
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    async fn operation_count(wallet: &Wallet, secret: &Secret) -> usize {
        wallet.pq_inventory(secret).await.unwrap().operations().len()
    }

    /// An accepted payment whose accepting block a conflicting reorg removed (the input stays spent by the conflicting
    /// transaction): calling the send path directly, with no status or resume first, re-reads the chain, reopens the
    /// old operation and refuses a duplicate, for pq_send and pq_send_all alike. Only an explicit separate payment
    /// proceeds.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_send_gate_reopens_a_payment_a_conflicting_reorg_removed_and_refuses_a_duplicate() {
        let dir = tempfile::tempdir().unwrap();
        watch_runtime().block_on(async {
            let (wallet, secret) = wallet_on_disk(dir.path()).await;
            let send = accepted_payment(&wallet, &secret, "send", "qaspa-dev1x", 100, false, 1).await;
            let sweep = accepted_payment(&wallet, &secret, "sweep", "qaspa-dev1y", 500, true, 2).await;
            let before = operation_count(&wallet, &secret).await;
            let reads = Arc::new(std::sync::Mutex::new(vec![]));
            let reorged = || Ok(Some(ChainAcceptance::NotAccepted));

            let err = wallet
                .pq_check_new_intent(&secret, "qaspa-dev1x", Some(100), false, false, scripted_chain(reorged, reads.clone()))
                .await
                .expect_err("a duplicate send is refused");
            assert!(err.to_string().contains("unresolved payment send"), "{err}");
            let err = wallet
                .pq_check_new_intent(&secret, "qaspa-dev1y", None, true, false, scripted_chain(reorged, reads.clone()))
                .await
                .expect_err("a duplicate send-all is refused");
            assert!(err.to_string().contains("unresolved send-all sweep"), "{err}");

            // each read started from the operation's own record: its accepting block and its anchor
            let reads = reads.lock().unwrap().clone();
            assert_eq!(reads.len(), 2);
            assert_eq!((reads[0].0, reads[0].1.accepting_block, reads[0].1.anchor), (send, Some([101; 32]), Some([1; 32])));
            assert_eq!((reads[1].0, reads[1].1.accepting_block, reads[1].1.anchor), (sweep, Some([102; 32]), Some([2; 32])));
            let inventory = wallet.pq_inventory(&secret).await.unwrap();
            for id in ["send", "sweep"] {
                let op = inventory.operation(id).unwrap();
                assert_eq!(op.state, OperationState::Submitted, "{id} is unresolved again");
                assert!(op.holds_inputs(), "{id} keeps its input reservations");
                assert_eq!(inventory.operation_chain(id).unwrap().accepting_block, None);
            }
            assert_eq!(inventory.operations().len(), before, "no operation was created");

            // the caller's explicit confirmation of a second, independent payment passes the gate
            let none = Arc::new(std::sync::Mutex::new(vec![]));
            wallet
                .pq_check_new_intent(&secret, "qaspa-dev1x", Some(100), false, true, scripted_chain(reorged, none.clone()))
                .await
                .unwrap();
            wallet.pq_check_new_intent(&secret, "qaspa-dev1y", None, true, true, scripted_chain(reorged, none)).await.unwrap();
        });
    }

    /// The positive control: a payment the selected chain still accepts (exact proof from its accepting block) is
    /// resolved; it does not block a new payment of the same intent, and a different intent never reads it.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_send_gate_treats_a_still_accepted_payment_as_resolved_and_ignores_unrelated_intents() {
        let dir = tempfile::tempdir().unwrap();
        watch_runtime().block_on(async {
            let (wallet, secret) = wallet_on_disk(dir.path()).await;
            accepted_payment(&wallet, &secret, "send", "qaspa-dev1x", 100, false, 1).await;
            accepted_payment(&wallet, &secret, "sweep", "qaspa-dev1y", 500, true, 2).await;
            let reads = Arc::new(std::sync::Mutex::new(vec![]));
            let still = |block: u8| move || Ok(Some(ChainAcceptance::AcceptedBy([block; 32])));
            wallet
                .pq_check_new_intent(&secret, "qaspa-dev1x", Some(100), false, false, scripted_chain(still(101), reads.clone()))
                .await
                .unwrap();
            wallet
                .pq_check_new_intent(&secret, "qaspa-dev1y", None, true, false, scripted_chain(still(102), reads.clone()))
                .await
                .unwrap();
            assert_eq!(reads.lock().unwrap().len(), 2);
            let inventory = wallet.pq_inventory(&secret).await.unwrap();
            assert_eq!(inventory.operation("send").unwrap().state, OperationState::Accepted);
            assert_eq!(inventory.operation_chain("send").unwrap().accepting_block, Some([101; 32]));
            assert_eq!(inventory.operation("sweep").unwrap().state, OperationState::Accepted);

            // unrelated intents (another amount, another destination, a send-all elsewhere) are not read and pass,
            // even while the chain cannot be read at all
            let unreadable = || Err(Error::custom("chain unavailable"));
            let none = Arc::new(std::sync::Mutex::new(vec![]));
            for (to, amount, sweep) in
                [("qaspa-dev1x", Some(99), false), ("qaspa-dev1z", Some(100), false), ("qaspa-dev1z", None, true)]
            {
                wallet.pq_check_new_intent(&secret, to, amount, sweep, false, scripted_chain(unreadable, none.clone())).await.unwrap();
            }
            assert!(none.lock().unwrap().is_empty());
        });
    }

    /// An unreadable or unproven selected chain fails closed: the old operation is not resolved by assumption, nothing
    /// is created, and it keeps its state. An explicit separate payment still proceeds (W0.8 item 8), including for an
    /// accepted operation with no chain record at all (accepted by UTXO evidence when no chain answer was available).
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn the_send_gate_fails_closed_on_an_unreadable_chain_unless_a_separate_payment_is_confirmed() {
        let dir = tempfile::tempdir().unwrap();
        watch_runtime().block_on(async {
            let (wallet, secret) = wallet_on_disk(dir.path()).await;
            accepted_payment(&wallet, &secret, "send", "qaspa-dev1x", 100, false, 1).await;
            accepted_payment(&wallet, &secret, "sweep", "qaspa-dev1y", 500, true, 2).await;
            let before = operation_count(&wallet, &secret).await;
            let reads = Arc::new(std::sync::Mutex::new(vec![]));
            let unreadable = || Err(Error::custom("the selected chain changed while it was read"));
            let unproven = || Ok(None);
            for (to, amount, sweep) in [("qaspa-dev1x", Some(100), false), ("qaspa-dev1y", None, true)] {
                let err = wallet
                    .pq_check_new_intent(&secret, to, amount, sweep, false, scripted_chain(unreadable, reads.clone()))
                    .await
                    .expect_err("an unreadable chain fails closed");
                assert!(err.to_string().contains("changed while it was read"), "{err}");
                let err = wallet
                    .pq_check_new_intent(&secret, to, amount, sweep, false, scripted_chain(unproven, reads.clone()))
                    .await
                    .expect_err("no answer fails closed");
                assert!(err.to_string().contains("cannot verify selected-chain status"), "{err}");
                // a deliberate second payment is not blocked by the unknown status of the first
                wallet.pq_check_new_intent(&secret, to, amount, sweep, true, scripted_chain(unreadable, reads.clone())).await.unwrap();
            }
            let inventory = wallet.pq_inventory(&secret).await.unwrap();
            assert_eq!(inventory.operations().len(), before, "no operation was created");
            assert_eq!(inventory.operation("send").unwrap().state, OperationState::Accepted, "an unknown answer changes nothing");
            assert_eq!(inventory.operation("sweep").unwrap().state, OperationState::Accepted);

            // accepted by UTXO evidence alone, with no chain record: default path refuses, separate proceeds
            wallet
                .pq_update(&secret, |inv| {
                    let chain = chain_id()?;
                    inv.begin_operation("utxo", &chain, "qaspa-dev1w", 5, 50)?;
                    let input = ReservedInput { transaction_id: [3; 32], index: 0, amount: 5, commitment: [0; 32] };
                    inv.attach_signed("utxo", vec![input], None, 1, signed_tx(3))?;
                    inv.mark_submitting("utxo", false)?;
                    inv.reconcile("utxo", &NodeEvidence { own_output_present: true, ..Default::default() })
                })
                .await
                .unwrap();
            let utxo = wallet.pq_inventory(&secret).await.unwrap();
            assert_eq!(utxo.operation("utxo").unwrap().state, OperationState::Accepted);
            assert!(utxo.operation_chain("utxo").is_none());
            let never = Arc::new(std::sync::Mutex::new(vec![]));
            let err = wallet
                .pq_check_new_intent(&secret, "qaspa-dev1w", Some(5), false, false, scripted_chain(unproven, never.clone()))
                .await
                .expect_err("no chain record: refused by default");
            assert!(err.to_string().contains("no selected-chain anchor"), "{err}");
            wallet
                .pq_check_new_intent(&secret, "qaspa-dev1w", Some(5), false, true, scripted_chain(unproven, never.clone()))
                .await
                .unwrap();
            assert!(never.lock().unwrap().is_empty());
        });
    }

    // ~~~ the real send, chain-read and watch paths against a scripted node over the wallet's own wRPC client

    /// The replies every scripted node gives: its identity, no UTXOs, and its DAG (retention root [0x77; 32]).
    #[cfg(not(target_arch = "wasm32"))]
    fn node_replies(extra: Vec<(&'static str, serde_json::Value)>) -> Vec<(&'static str, serde_json::Value)> {
        let h = |b: u8| kaspa_hashes::Hash::from_bytes([b; 32]);
        let dag = kaspa_rpc_core::GetBlockDagInfoResponse::new(
            params().net,
            1,
            1,
            vec![h(0x78)],
            1.0,
            0,
            vec![h(0x78)],
            h(0x77),
            1000,
            h(0x78),
        );
        let mut replies = extra;
        replies.extend([
            ("getServerInfo", serde_json::to_value(valid_pq_server_info()).unwrap()),
            ("getUtxosByAddresses", serde_json::to_value(kaspa_rpc_core::GetUtxosByAddressesResponse::new(vec![])).unwrap()),
            ("getBlockDagInfo", serde_json::to_value(dag).unwrap()),
        ]);
        replies
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn node(extra: Vec<(&'static str, serde_json::Value)>) -> peer::Answer {
        peer::Answer::Node(Arc::new(peer::Node { replies: node_replies(extra), ..Default::default() }))
    }

    /// A wallet on disk whose RPC is a real wRPC client connected to `url`, marked connected for its processor.
    #[cfg(not(target_arch = "wasm32"))]
    async fn wallet_on_node(dir: &std::path::Path, url: &str) -> (Wallet, Secret, Arc<KaspaRpcClient>) {
        use kaspa_wrpc_client::prelude::{ConnectOptions, ConnectStrategy};
        let client = Arc::new(KaspaRpcClient::new_with_args(WrpcEncoding::SerdeJson, Some(url), None, None, None).unwrap());
        let options = ConnectOptions {
            block_async_connect: true,
            strategy: ConnectStrategy::Fallback,
            url: Some(url.to_string()),
            ..Default::default()
        };
        client.connect(Some(options)).await.unwrap();
        let rpc = Rpc::new(client.clone() as Arc<DynRpcApi>, client.ctl().clone());
        let (wallet, secret) = wallet_with_rpc(dir, Some(rpc)).await;
        wallet.utxo_processor().mock_set_connected(true);
        (wallet, secret, client)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn chain_reads(peer: &peer::Peer) -> Vec<String> {
        let log = peer.log.lock().unwrap();
        log.requests
            .iter()
            .filter(|(m, _)| m == "getVirtualChainFromBlock")
            .map(|(_, p)| p["startHash"].as_str().unwrap().to_string())
            .collect()
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn bounded_source_send_never_falls_back_to_reading_all_wallet_utxos() {
        let empty = kaspa_rpc_core::GetUtxosByScriptVersionResponse::new(vec![], None);
        let peer = peer::start(vec![node(vec![("getUtxosByScriptVersion", serde_json::to_value(empty).unwrap())])]);
        let dir = tempfile::tempdir().unwrap();
        watch_runtime().block_on(async {
            let (wallet, secret, client) = wallet_on_node(dir.path(), &peer.url).await;
            let owned = wallet.pq_inventory(&secret).await.unwrap().addresses().unwrap()[0].0.clone();
            let error = wallet.pq_send_from_address(&secret, &owned, &owned, 1, 100_000).await.unwrap_err();
            assert!(error.to_string().contains("0 spendable"), "{error}");
            {
                let log = peer.log.lock().unwrap();
                let reads: Vec<_> = log.requests.iter().filter(|(method, _)| method.starts_with("getUtxos")).collect();
                assert_eq!(reads.len(), 1);
                assert_eq!(reads[0].0, "getUtxosByScriptVersion");
                assert_eq!(reads[0].1["limit"], 32);
                assert!(!reads[0].1["cursor"]["cursorKey"].is_null());
            }
            client.disconnect().await.unwrap();
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn resume_of_interrupted_source_payment_stays_on_its_saved_source() {
        let empty = kaspa_rpc_core::GetUtxosByScriptVersionResponse::new(vec![], None);
        let peer = peer::start(vec![node(vec![("getUtxosByScriptVersion", serde_json::to_value(empty).unwrap())])]);
        let dir = tempfile::tempdir().unwrap();
        watch_runtime().block_on(async {
            let (wallet, secret, client) = wallet_on_node(dir.path(), &peer.url).await;
            let source = wallet.pq_inventory(&secret).await.unwrap().addresses().unwrap()[0].0.clone();
            let chain = wallet.pq_chain_id().unwrap();
            let id = wallet
                .pq_update(&secret, |inv| {
                    let id = inv.new_operation_id();
                    inv.begin_operation(&id, &chain, &source.to_string(), 100_000, 100_000)?;
                    inv.set_operation_source(&id, &source)?;
                    Ok(id)
                })
                .await
                .unwrap();
            let error = wallet.pq_resume(&secret, &id, false).await.unwrap_err();
            assert!(error.to_string().contains("Insufficient funds"), "the empty source cannot fund the resumed payment: {error}");
            {
                let log = peer.log.lock().unwrap();
                let reads: Vec<_> = log.requests.iter().filter(|(method, _)| method.starts_with("getUtxos")).collect();
                assert_eq!(reads.len(), 1);
                assert_eq!(reads[0].0, "getUtxosByScriptVersion");
                assert_eq!(reads[0].1["limit"], 32);
            }
            client.disconnect().await.unwrap();
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn pq_status_and_resume_distinguish_cached_acceptance_from_live_proof() {
        let h = |b: u8| kaspa_hashes::Hash::from_bytes([b; 32]);
        for confirmed in [false, true] {
            // No visible outputs. The accepting block either stays selected, or the chain changes while
            // paging (a removal on page two), leaving no reliable answer even with a mempool entry.
            let view = kaspa_rpc_core::GetVirtualChainFromBlockResponse {
                removed_chain_block_hashes: if confirmed { vec![] } else { vec![h(101)] },
                added_chain_block_hashes: vec![h(0x78)],
                accepted_transaction_ids: vec![],
            };
            let entry = kaspa_rpc_core::RpcMempoolEntry::new(10, (&signed_tx(1)).into(), false);
            let peer = peer::start(vec![node(vec![
                ("getVirtualChainFromBlock", serde_json::to_value(view).unwrap()),
                ("getMempoolEntry", serde_json::to_value(kaspa_rpc_core::GetMempoolEntryResponse::new(entry)).unwrap()),
            ])]);
            let dir = tempfile::tempdir().unwrap();
            watch_runtime().block_on(async {
                let (wallet, secret, client) = wallet_on_node(dir.path(), &peer.url).await;
                let to = Address::new(params().prefix(), kaspa_addresses::Version::PubKeyMLDSAHash, &[0x11; 32]);
                accepted_payment(&wallet, &secret, "send", &to.to_string(), 100, false, 1).await;
                let before = borsh::to_vec(&wallet.pq_inventory(&secret).await.unwrap()).unwrap();
                for status in [
                    wallet.pq_status(&secret, "send").await.unwrap(),
                    wallet.pq_resume_with_status(&secret, "send", false).await.unwrap(),
                ] {
                    assert_eq!(status.accepted_now, confirmed);
                    assert_eq!(status.operation.state, OperationState::Accepted);
                }
                assert!(before == borsh::to_vec(&wallet.pq_inventory(&secret).await.unwrap()).unwrap());
                assert_eq!(chain_reads(&peer).len(), if confirmed { 2 } else { 4 });
                assert!(!peer.log.lock().unwrap().methods.iter().any(|m| m == "submitTransaction"));
                client.disconnect().await.unwrap();
            });
        }
    }

    /// pq_send and pq_send_all themselves (no status or resume first) read the node's selected chain for the earlier
    /// accepted payment of the same intent, find its accepting block reorganized away, and refuse the duplicate before
    /// they look at any funds.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn pq_send_and_pq_send_all_refuse_a_duplicate_after_a_conflicting_reorg() {
        let h = |b: u8| kaspa_hashes::Hash::from_bytes([b; 32]);
        let reorged = kaspa_rpc_core::GetVirtualChainFromBlockResponse {
            removed_chain_block_hashes: vec![h(101), h(102)],
            added_chain_block_hashes: vec![],
            accepted_transaction_ids: vec![],
        };
        let peer = peer::start(vec![node(vec![("getVirtualChainFromBlock", serde_json::to_value(reorged).unwrap())])]);
        let dir = tempfile::tempdir().unwrap();
        watch_runtime().block_on(async {
            let (wallet, secret, client) = wallet_on_node(dir.path(), &peer.url).await;
            let to = Address::new(params().prefix(), kaspa_addresses::Version::PubKeyMLDSAHash, &[0x11; 32]);
            let all = Address::new(params().prefix(), kaspa_addresses::Version::PubKeyMLDSAHash, &[0x22; 32]);
            accepted_payment(&wallet, &secret, "send", &to.to_string(), 100, false, 1).await;
            accepted_payment(&wallet, &secret, "sweep", &all.to_string(), 500, true, 2).await;
            let before = operation_count(&wallet, &secret).await;

            let err = wallet.pq_send(&secret, &to, 100, 1000, false, None).await.expect_err("duplicate send");
            assert!(err.to_string().contains("unresolved payment send"), "{err}");
            let err = wallet.pq_send_all(&secret, &all, 1000, false).await.expect_err("duplicate send-all");
            assert!(err.to_string().contains("unresolved send-all sweep"), "{err}");

            assert_eq!(chain_reads(&peer), vec![h(101).to_string(), h(102).to_string()], "read from each accepting block");
            let methods = peer.log.lock().unwrap().methods.clone();
            assert!(!methods.iter().any(|m| m == "getUtxosByAddresses" || m == "submitTransaction"), "{methods:?}");
            let inventory = wallet.pq_inventory(&secret).await.unwrap();
            assert_eq!(inventory.operations().len(), before, "no operation was created");
            assert_eq!(inventory.operation("send").unwrap().state, OperationState::Submitted);
            assert_eq!(inventory.operation("sweep").unwrap().state, OperationState::Submitted);
            client.disconnect().await.unwrap();
        });
    }

    /// The node read behind the gate and pq_reconcile: a migrated record (no anchor, no accepting block) is read from
    /// the node's retention root, an anchored one from its anchor.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_migrated_record_is_read_from_the_nodes_retention_root() {
        let h = |b: u8| kaspa_hashes::Hash::from_bytes([b; 32]);
        let txid = signed_tx(9).id();
        let found = kaspa_rpc_core::GetVirtualChainFromBlockResponse {
            removed_chain_block_hashes: vec![],
            added_chain_block_hashes: vec![h(0x99)],
            accepted_transaction_ids: vec![kaspa_rpc_core::RpcAcceptedTransactionIds {
                accepting_block_hash: h(0x99),
                accepted_transaction_ids: vec![txid],
            }],
        };
        let peer = peer::start(vec![node(vec![("getVirtualChainFromBlock", serde_json::to_value(found).unwrap())])]);
        let dir = tempfile::tempdir().unwrap();
        watch_runtime().block_on(async {
            let (wallet, _secret, client) = wallet_on_node(dir.path(), &peer.url).await;
            let migrated = OperationChain { id: "m".into(), anchor: None, accepting_block: None };
            let answer = wallet.pq_read_operation_chain(txid, migrated).await.unwrap();
            assert_eq!(answer, Some(ChainAcceptance::AcceptedBy([0x99; 32])));
            assert_eq!(chain_reads(&peer), vec![h(0x77).to_string()], "from the retention root");

            let anchored = OperationChain { id: "a".into(), anchor: Some([5; 32]), accepting_block: None };
            let dag_reads = || peer.log.lock().unwrap().methods.iter().filter(|m| *m == "getBlockDagInfo").count();
            let before = dag_reads();
            assert_eq!(wallet.pq_read_operation_chain(txid, anchored).await.unwrap(), Some(ChainAcceptance::AcceptedBy([0x99; 32])));
            assert_eq!(chain_reads(&peer)[1], h(5).to_string(), "from its anchor");
            assert_eq!(dag_reads(), before, "an anchored record needs no retention root");
            client.disconnect().await.unwrap();
        });
    }

    /// A node that is gone without closing the connection: the query gets no answer, and the watch has to subscribe
    /// again instead of ending with an error.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_query_without_an_answer_is_a_lost_connection() {
        let peer = peer::start(vec![peer::Answer::StallRpc]);
        let dir = tempfile::tempdir().unwrap();
        watch_runtime().block_on(async {
            let (wallet, secret, client) = wallet_on_node(dir.path(), &peer.url).await;
            let inventory = wallet.pq_inventory(&secret).await.unwrap();
            let owned = inventory.addresses().unwrap().into_iter().map(|(address, key)| (address, key.commitment)).collect();
            assert!(wallet.is_connected());
            assert!(matches!(wallet.pq_watch_scan(&owned).await, Ok(None)));
            client.disconnect().await.unwrap();
        });
    }

    /// The connection drops under a query and the client is connected again before the flag shows it (here it never
    /// does): still a lost connection, not an error that ends the watch.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_query_cut_off_by_a_quick_reconnect_is_a_lost_connection() {
        let dropping =
            Arc::new(peer::Node { replies: node_replies(vec![]), drop_on: Some("getUtxosByAddresses"), ..Default::default() });
        let peer = peer::start(vec![peer::Answer::Node(dropping), node(vec![])]);
        let dir = tempfile::tempdir().unwrap();
        watch_runtime().block_on(async {
            let (wallet, secret, client) = wallet_on_node(dir.path(), &peer.url).await;
            let inventory = wallet.pq_inventory(&secret).await.unwrap();
            let owned = inventory.addresses().unwrap().into_iter().map(|(address, key)| (address, key.commitment)).collect();
            assert!(matches!(wallet.pq_watch_scan(&owned).await, Ok(None)));
            assert!(wallet.is_connected());
            client.disconnect().await.unwrap();
        });
    }

    /// The whole pq_watch over the wallet's own client: the first watch connection delivers one valid notification,
    /// then drops mid-stream. The WebSocket client reconnects by itself and the peer it reaches sends another
    /// notification at once: it is never applied. The watch resubscribes over a new, checked connection.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_notification_after_the_watch_transport_dropped_is_never_applied() {
        let first_watch =
            Arc::new(peer::Node { replies: node_replies(vec![]), drop_after_subscribe_ms: Some(300), ..Default::default() });
        let reconnected = Arc::new(peer::Node { replies: node_replies(vec![]), ..Default::default() });
        let plain = node(vec![]);
        let peer =
            peer::start(vec![plain.clone(), peer::Answer::Node(first_watch.clone()), peer::Answer::Node(reconnected.clone()), plain]);
        let dir = tempfile::tempdir().unwrap();
        watch_runtime().block_on(async {
            let (wallet, secret, client) = wallet_on_node(dir.path(), &peer.url).await;
            let owned = wallet.pq_inventory(&secret).await.unwrap().addresses().unwrap()[0].0.clone();
            let notification = |n: u8| {
                let entry = kaspa_rpc_core::RpcUtxosByAddressesEntry {
                    address: Some(owned.clone()),
                    outpoint: kaspa_rpc_core::RpcTransactionOutpoint { transaction_id: TransactionId::from_bytes([n; 32]), index: 0 },
                    utxo_entry: kaspa_rpc_core::RpcUtxoEntry::new(5, kaspa_txscript::pay_to_address_script(&owned).unwrap(), 1, false),
                };
                let changed = kaspa_rpc_core::UtxosChangedNotification { added: Arc::new(vec![entry]), removed: Arc::new(vec![]) };
                let params = serde_json::to_value(kaspa_rpc_core::Notification::UtxosChanged(changed)).unwrap();
                serde_json::json!({ "method": "utxosChangedNotification", "params": params }).to_string()
            };
            first_watch.on_subscribe.lock().unwrap().push(notification(0xA1));
            reconnected.on_open.lock().unwrap().push(notification(0xB2));

            let report = wallet.pq_watch(&secret, 4, |_| {}).await.unwrap();
            let sent = peer.log.lock().unwrap().sent.clone();
            println!(
                "watch report: {report:?}; unsolicited frames sent on connections {:?}",
                sent.iter().map(|(c, _)| *c).collect::<Vec<_>>()
            );
            assert!(sent.iter().any(|(c, _)| *c == 2), "the reconnected peer sent its notification");
            assert_eq!(report.notifications, 1, "only the notification of the checked connection");
            assert_eq!(report.added, 1);
            assert!(report.reconnects >= 1 && report.subscriptions >= 2, "{report:?}");
            assert!(report.converged, "{report:?}");
            client.disconnect().await.unwrap();
        });
    }

    /// A payment that comes while the watch has no connection is in no notification: the first query afterwards finds
    /// it, and it is reported then, once.
    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn a_payment_during_a_lost_connection_is_reported_once() {
        let main = Arc::new(peer::Node { replies: node_replies(vec![]), ..Default::default() });
        let first_watch =
            Arc::new(peer::Node { replies: node_replies(vec![]), drop_after_subscribe_ms: Some(1000), ..Default::default() });
        let peer = peer::start(vec![peer::Answer::Node(main.clone()), peer::Answer::Node(first_watch), node(vec![])]);
        let dir = tempfile::tempdir().unwrap();
        watch_runtime().block_on(async {
            let (wallet, secret, client) = wallet_on_node(dir.path(), &peer.url).await;
            let owned = wallet.pq_inventory(&secret).await.unwrap().addresses().unwrap()[0].0.clone();
            let entry = kaspa_rpc_core::RpcUtxosByAddressesEntry {
                address: Some(owned.clone()),
                outpoint: kaspa_rpc_core::RpcTransactionOutpoint { transaction_id: TransactionId::from_bytes([0xC3; 32]), index: 0 },
                utxo_entry: kaspa_rpc_core::RpcUtxoEntry::new(5, kaspa_txscript::pay_to_address_script(&owned).unwrap(), 1, false),
            };
            let paid = serde_json::to_value(kaspa_rpc_core::GetUtxosByAddressesResponse::new(vec![entry])).unwrap();
            let mut lines = vec![];
            // the check against a fresh query after five seconds must not report it again
            let report = wallet
                .pq_watch(&secret, 8, |line| {
                    if line.starts_with("connection lost") {
                        main.later.lock().unwrap().push(("getUtxosByAddresses", paid.clone()));
                    }
                    lines.push(line);
                })
                .await
                .unwrap();
            let added = format!("added {}:0 5", TransactionId::from_bytes([0xC3; 32]));
            assert_eq!(lines, ["connection lost; resubscribing".to_string(), added], "{report:?}");
            assert_eq!(report.initial, 0);
            assert!(report.converged, "{report:?}");
            client.disconnect().await.unwrap();
        });
    }

    #[test]
    fn every_change_of_the_coins_is_announced_once() {
        let key = |n: u8| (TransactionId::from_bytes([n; 32]), 0);
        let (mut shown, mut lines) = (UtxoView::from([(key(1), 10), (key(2), 20)]), vec![]);
        let view = UtxoView::from([(key(2), 20), (key(3), 30)]);
        for _ in 0..2 {
            announce_utxo_changes(&mut shown, &view, &mut |line| lines.push(line));
        }
        assert_eq!(lines, [format!("added {}:0 30", key(3).0), format!("removed {}:0", key(1).0)]);
        assert_eq!(shown, view);
    }
}
