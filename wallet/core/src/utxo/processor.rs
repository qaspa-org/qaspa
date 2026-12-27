//!
//! Implements [`UtxoProcessor`], which is the main component
//! of the UTXO subsystem. It is responsible for managing and
//! coordinating multiple [`UtxoContext`] instances acting as
//! a hub for UTXO event dispersal and related processing.
//!

use crate::imports::*;
// use futures::pin_mut;
use kaspa_notify::{
    listener::ListenerId,
    scope::{Scope, StealthUtxosChangedScope, UtxosChangedScope, VirtualDaaScoreChangedScope},
};
use kaspa_rpc_core::{
    GetServerInfoResponse, RpcFeeEstimate,
    api::{
        ctl::{RpcCtl, RpcState},
        ops::{RPC_API_REVISION, RPC_API_VERSION},
    },
    message::{StealthUtxosChangedNotification, UtxosChangedNotification},
};
use kaspa_txscript::STEALTH_SCRIPT_VERSION;
use kaspa_wrpc_client::KaspaRpcClient;
use workflow_core::channel::{Channel, DuplexChannel, Sender};
use workflow_core::task::spawn;

use crate::deterministic::AccountId;
use crate::events::Events;
use crate::metrics::{MasterMetrics, MetricsUpdate, MetricsUpdateKind};
use crate::result::Result;
use crate::utxo::stealth_handler::DynStealthUtxoHandler;
use crate::utxo::{Maturity, OutgoingTransaction, PendingUtxoEntryReference, SyncMonitor, UtxoContext, UtxoEntryId};
use crate::wallet::WalletBusMessage;
use kaspa_consensus_core::tx::TransactionOutpoint;
use kaspa_rpc_core::{
    Notification, RpcUtxosByAddressesEntry,
    notify::connection::{ChannelConnection, ChannelType},
};

/// Separate outpoints present in both lists for a single address.
fn take_common_added(
    added: &mut Vec<RpcUtxosByAddressesEntry>,
    removed: &mut Vec<RpcUtxosByAddressesEntry>,
) -> Vec<UtxoEntryReference> {
    let mut outpoints = HashMap::with_capacity(added.len());
    for (index, entry) in added.iter().enumerate() {
        // Preserve the first added entry when an outpoint occurs more than once.
        outpoints.entry(entry.outpoint).or_insert((index, None));
    }

    let mut common_added = Vec::new();
    removed.retain(|entry| {
        if let Some((index, matched)) = outpoints.get_mut(&entry.outpoint) {
            // Keep updates in removal order, including repeated removals.
            let entry: &mut UtxoEntryReference = matched.get_or_insert_with(|| (&added[*index]).into());
            common_added.push(entry.clone());
            false
        } else {
            true
        }
    });

    if !common_added.is_empty() {
        added.retain(|entry| outpoints[&entry.outpoint].1.is_none());
    }

    common_added
}

/// Stealth handler storage - separate struct to avoid lifetime issues with DashMap in async contexts
pub struct StealthHandlerStore {
    handlers: RwLock<HashMap<AccountId, DynStealthUtxoHandler>>,
    outpoint_index: RwLock<HashMap<TransactionOutpoint, AccountId>>,
}

impl StealthHandlerStore {
    pub fn new() -> Self {
        Self { handlers: RwLock::new(HashMap::new()), outpoint_index: RwLock::new(HashMap::new()) }
    }

    pub fn register(&self, account_id: AccountId, handler: DynStealthUtxoHandler) {
        self.handlers.write().unwrap().insert(account_id, handler);
    }

    pub fn unregister(&self, account_id: &AccountId) {
        self.handlers.write().unwrap().remove(account_id);
        self.outpoint_index.write().unwrap().retain(|_, id| id != account_id);
    }

    pub fn register_outpoint(&self, outpoint: TransactionOutpoint, account_id: AccountId) {
        self.outpoint_index.write().unwrap().insert(outpoint, account_id);
    }

    pub fn unregister_outpoint(&self, outpoint: &TransactionOutpoint) {
        self.outpoint_index.write().unwrap().remove(outpoint);
    }

    pub fn get_handler_for_outpoint(&self, outpoint: &TransactionOutpoint) -> Option<DynStealthUtxoHandler> {
        let index = self.outpoint_index.read().unwrap();
        let account_id = index.get(outpoint)?;
        let handlers = self.handlers.read().unwrap();
        handlers.get(account_id).cloned()
    }

    pub fn handlers(&self) -> Vec<DynStealthUtxoHandler> {
        self.handlers.read().unwrap().values().cloned().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.handlers.read().unwrap().is_empty()
    }

    pub fn clear(&self) {
        self.handlers.write().unwrap().clear();
        self.outpoint_index.write().unwrap().clear();
    }
}

impl Default for StealthHandlerStore {
    fn default() -> Self {
        Self::new()
    }
}

pub struct Inner {
    /// Coinbase UTXOs in stasis
    stasis: DashMap<UtxoEntryId, PendingUtxoEntryReference>,
    /// UTXOs pending maturity
    pending: DashMap<UtxoEntryId, PendingUtxoEntryReference>,
    /// Outgoing Transactions
    outgoing: DashMap<TransactionId, OutgoingTransaction>,
    /// Address to UtxoContext map (maps all addresses used by
    /// all UtxoContexts to their respective UtxoContexts)
    address_to_utxo_context_map: DashMap<Arc<Address>, UtxoContext>,
    // ---
    current_daa_score: Arc<AtomicU64>,
    network_id: Arc<Mutex<Option<NetworkId>>>,
    rpc: Mutex<Option<Rpc>>,
    is_connected: AtomicBool,
    listener_id: Mutex<Option<ListenerId>>,
    task_ctl: DuplexChannel,
    task_is_running: AtomicBool,
    notification_channel: Channel<Notification>,
    sync_proc: SyncMonitor,
    multiplexer: Multiplexer<Box<Events>>,
    wallet_bus: Option<Channel<WalletBusMessage>>,
    notification_guard: AsyncRwLock<()>,
    connect_disconnect_guard: AsyncMutex<()>,
    metrics: Arc<Metrics>,
    metrics_kinds: Mutex<Vec<MetricsUpdateKind>>,
    connection_signaler: Mutex<Option<Sender<std::result::Result<(), String>>>>,
    fee_rate_task_ctl: DuplexChannel,
    fee_rate_task_is_running: AtomicBool,
    /// Stealth handler storage
    stealth_store: StealthHandlerStore,
}

impl Inner {
    pub fn new(
        rpc: Option<Rpc>,
        network_id: Option<NetworkId>,
        multiplexer: Multiplexer<Box<Events>>,
        wallet_bus: Option<Channel<WalletBusMessage>>,
    ) -> Self {
        Self {
            stasis: DashMap::new(),
            pending: DashMap::new(),
            outgoing: DashMap::new(),
            address_to_utxo_context_map: DashMap::new(),
            current_daa_score: Arc::new(AtomicU64::new(0)),
            network_id: Arc::new(Mutex::new(network_id)),
            rpc: Mutex::new(rpc.clone()),
            is_connected: AtomicBool::new(false),
            listener_id: Mutex::new(None),
            task_ctl: DuplexChannel::oneshot(),
            task_is_running: AtomicBool::new(false),
            notification_channel: Channel::<Notification>::unbounded(),
            sync_proc: SyncMonitor::new(rpc.clone(), &multiplexer),
            multiplexer,
            wallet_bus,
            notification_guard: Default::default(),
            connect_disconnect_guard: Default::default(),
            metrics: Arc::new(Metrics::default()),
            metrics_kinds: Mutex::new(vec![]),
            connection_signaler: Mutex::new(None),
            fee_rate_task_ctl: DuplexChannel::oneshot(),
            fee_rate_task_is_running: AtomicBool::new(false),
            stealth_store: StealthHandlerStore::new(),
        }
    }
}

#[derive(Clone)]
pub struct UtxoProcessor {
    inner: Arc<Inner>,
}

// Removed on subscription failure or cancellation while the registration lock is held.
struct AddressReservation<'a> {
    processor: &'a UtxoProcessor,
    addresses: Vec<Arc<Address>>,
    committed: bool,
}

impl Drop for AddressReservation<'_> {
    fn drop(&mut self) {
        if !self.committed {
            for address in &self.addresses {
                self.processor.inner.address_to_utxo_context_map.remove(address);
            }
        }
    }
}

impl UtxoProcessor {
    pub fn new(
        rpc: Option<Rpc>,
        network_id: Option<NetworkId>,
        multiplexer: Option<Multiplexer<Box<Events>>>,
        wallet_bus: Option<Channel<WalletBusMessage>>,
    ) -> Self {
        let multiplexer = multiplexer.unwrap_or_default();
        UtxoProcessor { inner: Arc::new(Inner::new(rpc, network_id, multiplexer, wallet_bus)) }
    }

    pub fn rpc_api(&self) -> Arc<DynRpcApi> {
        self.inner.rpc.lock().unwrap().as_ref().expect("UtxoProcessor RPC not initialized").rpc_api().clone()
    }

    pub fn try_rpc_api(&self) -> Option<Arc<DynRpcApi>> {
        self.inner.rpc.lock().unwrap().as_ref().map(|rpc| rpc.rpc_api()).cloned()
    }

    pub fn rpc_ctl(&self) -> RpcCtl {
        self.inner.rpc.lock().unwrap().as_ref().expect("UtxoProcessor RPC not initialized").rpc_ctl().clone()
    }

    pub fn try_rpc_ctl(&self) -> Option<RpcCtl> {
        self.inner.rpc.lock().unwrap().as_ref().map(|rpc| rpc.rpc_ctl()).cloned()
    }

    pub fn rpc_url(&self) -> Option<String> {
        self.try_rpc_ctl().and_then(|ctl| ctl.descriptor())
    }

    pub fn rpc_client(&self) -> Option<Arc<KaspaRpcClient>> {
        self.try_rpc_api().and_then(|api| api.downcast_arc::<KaspaRpcClient>().ok())
    }

    pub async fn bind_rpc(&self, rpc: Option<Rpc>) -> Result<()> {
        self.inner.rpc.lock().unwrap().clone_from(&rpc);
        let rpc_api = rpc.as_ref().map(|rpc| rpc.rpc_api().clone());
        self.metrics().bind_rpc(rpc_api);
        self.sync_proc().bind_rpc(rpc).await?;
        Ok(())
    }

    pub fn metrics(&self) -> &Arc<Metrics> {
        &self.inner.metrics
    }

    pub fn wallet_bus(&self) -> &Option<Channel<WalletBusMessage>> {
        &self.inner.wallet_bus
    }

    pub fn has_rpc(&self) -> bool {
        self.inner.rpc.lock().unwrap().is_some()
    }

    pub fn multiplexer(&self) -> &Multiplexer<Box<Events>> {
        &self.inner.multiplexer
    }

    pub async fn notification_lock(&self) -> AsyncRwLockReadGuard<'_, ()> {
        self.inner.notification_guard.read().await
    }

    pub fn sync_proc(&self) -> &SyncMonitor {
        &self.inner.sync_proc
    }

    pub fn listener_id(&self) -> Result<ListenerId> {
        self.inner.listener_id.lock().unwrap().ok_or(Error::ListenerId)
    }

    pub fn set_network_id(&self, network_id: &NetworkId) {
        self.inner.network_id.lock().unwrap().replace(*network_id);
    }

    pub fn network_id(&self) -> Result<NetworkId> {
        (*self.inner.network_id.lock().unwrap()).ok_or(Error::MissingNetworkId)
    }

    pub fn network_params(&self) -> Result<&'static NetworkParams> {
        // pub fn network_params(&self) -> Result<NetworkParams> {
        let network_id = (*self.inner.network_id.lock().unwrap()).ok_or(Error::MissingNetworkId)?;
        Ok(NetworkParams::from(network_id))
        // Ok(network_id.into())
    }

    pub fn pending(&self) -> &DashMap<UtxoEntryId, PendingUtxoEntryReference> {
        &self.inner.pending
    }

    pub fn outgoing(&self) -> &DashMap<TransactionId, OutgoingTransaction> {
        &self.inner.outgoing
    }

    pub fn stasis(&self) -> &DashMap<UtxoEntryId, PendingUtxoEntryReference> {
        &self.inner.stasis
    }

    pub fn current_daa_score(&self) -> Option<u64> {
        self.is_connected().then_some(self.inner.current_daa_score.load(Ordering::SeqCst))
    }

    // Serialize address ownership and subscription changes with listener lifecycle changes.
    pub(super) async fn address_registration_lock(&self) -> AsyncMutexGuard<'_, ()> {
        self.inner.connect_disconnect_guard.lock().await
    }

    pub fn address_to_utxo_context(&self, address: &Address) -> Option<UtxoContext> {
        self.inner.address_to_utxo_context_map.get(address).map(|v| v.clone())
    }

    // The caller holds the address registration lock through the local membership update.
    pub(super) async fn register_addresses(&self, addresses: &HashSet<Arc<Address>>, utxo_context: &UtxoContext) -> Result<()> {
        let mut new_addresses = Vec::new();
        for address in addresses {
            match self.address_to_utxo_context(address) {
                Some(owner) if owner.same_instance(utxo_context) => {}
                Some(_) => return Err(Error::AddressAlreadyTracked(address.to_string())),
                None => new_addresses.push(address.clone()),
            }
        }

        let mut reservation = AddressReservation { processor: self, addresses: new_addresses, committed: false };
        // Notifications may arrive before start_notify returns. Publish their destination first.
        for address in &reservation.addresses {
            self.inner.address_to_utxo_context_map.insert(address.clone(), utxo_context.clone());
        }
        if self.is_connected() && !reservation.addresses.is_empty() {
            let scope = UtxosChangedScope::new(reservation.addresses.iter().map(|address| (**address).clone()).collect());
            self.rpc_api().start_notify(self.listener_id()?, scope.into()).await?;
        }
        reservation.committed = true;
        Ok(())
    }

    // The caller supplies only addresses in its local set and holds the address registration lock.
    pub(super) async fn unregister_addresses(&self, addresses: &[Arc<Address>], utxo_context: &UtxoContext) -> Result<()> {
        let owned = addresses
            .iter()
            .filter(|address| self.address_to_utxo_context(address).is_some_and(|owner| owner.same_instance(utxo_context)))
            .collect::<Vec<_>>();
        // Release ownership even if the node does not answer, or no other context could track these addresses.
        for address in &owned {
            self.inner.address_to_utxo_context_map.remove(*address);
        }
        self.unsubscribe_addresses(owned.iter().map(|address| address.as_ref().clone()).collect()).await
    }

    async fn unsubscribe_addresses(&self, addresses: Vec<Address>) -> Result<()> {
        // An empty RPC scope would stop the entire UTXO subscription.
        if self.is_connected() && !addresses.is_empty() {
            let scope = UtxosChangedScope::new(addresses);
            self.rpc_api().stop_notify(self.listener_id()?, scope.into()).await?;
        }
        Ok(())
    }

    // ========================================================================
    // STEALTH HANDLER MANAGEMENT
    // ========================================================================

    /// Registers a stealth handler for receiving UTXO notifications.
    /// Stealth handlers are used to process stealth UTXOs which don't have
    /// a traditional address association.
    ///
    /// Automatically subscribes to stealth notifications when the first handler is registered.
    pub async fn register_stealth_handler(&self, handler: DynStealthUtxoHandler) -> Result<()> {
        let account_id = *handler.account_id();
        let was_empty = self.inner.stealth_store.is_empty();
        self.inner.stealth_store.register(account_id, handler);
        log_info!("Registered stealth handler for account {}", account_id.to_hex());

        // Subscribe to stealth notifications when first handler is registered
        if was_empty {
            self.register_stealth_notifications().await?;
        }
        Ok(())
    }

    /// Unregisters a stealth handler.
    ///
    /// Automatically unsubscribes from stealth notifications when the last handler is removed.
    pub async fn unregister_stealth_handler(&self, account_id: &AccountId) -> Result<()> {
        self.inner.stealth_store.unregister(account_id);
        log_info!("Unregistered stealth handler for account {}", account_id.to_hex());

        // Unsubscribe from stealth notifications when last handler is removed
        if self.inner.stealth_store.is_empty() {
            self.unregister_stealth_notifications().await?;
        }
        Ok(())
    }

    /// Registers an outpoint in the stealth reverse index
    pub fn register_stealth_outpoint(&self, outpoint: TransactionOutpoint, account_id: AccountId) {
        self.inner.stealth_store.register_outpoint(outpoint, account_id);
    }

    /// Unregisters an outpoint from the stealth reverse index
    pub fn unregister_stealth_outpoint(&self, outpoint: &TransactionOutpoint) {
        self.inner.stealth_store.unregister_outpoint(outpoint);
    }

    /// Gets the handler for an outpoint (if registered)
    fn get_handler_for_outpoint(&self, outpoint: &TransactionOutpoint) -> Option<DynStealthUtxoHandler> {
        self.inner.stealth_store.get_handler_for_outpoint(outpoint)
    }

    /// Returns true if there are any registered stealth handlers
    pub fn has_stealth_handlers(&self) -> bool {
        !self.inner.stealth_store.is_empty()
    }

    /// Returns all registered stealth handlers
    fn stealth_handlers(&self) -> Vec<DynStealthUtxoHandler> {
        self.inner.stealth_store.handlers()
    }

    /// Registers for stealth UTXO notifications with the RPC server.
    /// Should be called when the first stealth handler is registered.
    ///
    /// This method registers for both:
    /// 1. StealthUtxosChanged notifications (for wRPC which supports it natively)
    /// 2. Wildcard UtxosChanged notifications (for gRPC which doesn't support StealthUtxosChanged)
    ///
    /// The handle_utxo_changed method filters UtxosChanged for stealth UTXOs,
    /// so stealth UTXOs will be processed regardless of which notification type is used.
    pub async fn register_stealth_notifications(&self) -> Result<()> {
        if self.is_connected() {
            // Subscribe to StealthUtxosChanged (works with wRPC)
            let stealth_scope = StealthUtxosChangedScope::new(vec![STEALTH_SCRIPT_VERSION]);
            self.rpc_api().start_notify(self.listener_id()?, stealth_scope.into()).await?;
            log_info!("Registered for stealth UTXO notifications (script version {})", STEALTH_SCRIPT_VERSION);

            // Also subscribe to wildcard UtxosChanged (needed for gRPC fallback)
            // gRPC doesn't support StealthUtxosChanged, so it converts to UtxosChanged with empty addresses
            // But the notification type sent back is still UtxosChanged, so we need to listen for that too
            let utxos_scope = UtxosChangedScope::new(vec![]); // Empty = wildcard (all UTXOs)
            self.rpc_api().start_notify(self.listener_id()?, utxos_scope.into()).await?;
            log_info!("Also registered for wildcard UtxosChanged (gRPC fallback)");
        }
        Ok(())
    }

    /// Unregisters from stealth UTXO notifications.
    /// Should be called when the last stealth handler is unregistered.
    pub async fn unregister_stealth_notifications(&self) -> Result<()> {
        if self.is_connected() {
            // Unsubscribe from StealthUtxosChanged
            let stealth_scope = StealthUtxosChangedScope::new(vec![STEALTH_SCRIPT_VERSION]);
            self.rpc_api().stop_notify(self.listener_id()?, stealth_scope.into()).await?;
            log_info!("Unregistered from stealth UTXO notifications");

            // Unsubscribe from wildcard UtxosChanged
            let utxos_scope = UtxosChangedScope::new(vec![]);
            self.rpc_api().stop_notify(self.listener_id()?, utxos_scope.into()).await?;
            log_info!("Unregistered from wildcard UtxosChanged");
        }
        Ok(())
    }

    pub async fn notify(&self, event: Events) -> Result<()> {
        self.multiplexer()
            .try_broadcast(Box::new(event))
            .map_err(|_| Error::Custom("multiplexer channel error during notify".to_string()))?;
        Ok(())
    }

    pub fn try_notify(&self, event: Events) -> Result<()> {
        self.multiplexer()
            .try_broadcast(Box::new(event))
            .map_err(|_| Error::Custom("multiplexer channel error during try_notify".to_string()))?;
        Ok(())
    }

    pub async fn handle_daa_score_change(&self, current_daa_score: u64) -> Result<()> {
        self.inner.current_daa_score.store(current_daa_score, Ordering::SeqCst);
        self.notify(Events::DaaScoreChange { current_daa_score }).await?;
        self.handle_pending(current_daa_score).await?;
        self.handle_outgoing(current_daa_score).await?;

        // Stealth-specific DAA hooks
        for handler in self.inner.stealth_store.handlers() {
            handler.on_daa_score_changed(current_daa_score).await?;
        }
        Ok(())
    }

    #[allow(clippy::mutable_key_type)]
    pub async fn handle_pending(&self, current_daa_score: u64) -> Result<()> {
        let params = self.network_params()?;

        let (mature_entries, revived_entries) = {
            // scan and remove any pending entries that gained maturity
            let mut mature_entries = vec![];
            let pending_entries = &self.inner.pending;
            pending_entries.retain(|_id, pending_entry| {
                let maturity = pending_entry.maturity(params, current_daa_score);
                match maturity {
                    Maturity::Confirmed => {
                        mature_entries.push(pending_entry.clone());
                        false
                    }
                    _ => true,
                }
            });

            // scan and remove any stasis entries that can now become pending
            // or gained maturity
            let mut revived_entries = vec![];
            let stasis_entries = &self.inner.stasis;
            stasis_entries.retain(|_, stasis_entry| {
                match stasis_entry.maturity(params, current_daa_score) {
                    Maturity::Confirmed => {
                        mature_entries.push(stasis_entry.clone());
                        false
                    }
                    Maturity::Pending => {
                        revived_entries.push(stasis_entry.clone());
                        // relocate from stasis to pending ...
                        pending_entries.insert(stasis_entry.id(), stasis_entry.clone());
                        false
                    }
                    Maturity::Stasis => true,
                }
            });
            (mature_entries, revived_entries)
        };

        // ------

        let promotions =
            HashMap::group_from(mature_entries.into_iter().map(|utxo| (utxo.inner.utxo_context.clone(), utxo.inner.entry.clone())));
        let mut updated_contexts: HashSet<UtxoContext> = HashSet::from_iter(promotions.keys().cloned());

        for (context, utxos) in promotions.into_iter() {
            context.promote(utxos).await?;
        }

        // ------

        let revivals =
            HashMap::group_from(revived_entries.into_iter().map(|utxo| (utxo.inner.utxo_context.clone(), utxo.inner.entry.clone())));
        updated_contexts.extend(revivals.keys().cloned());

        for (context, utxos) in revivals.into_iter() {
            context.revive(utxos).await?;
        }

        for context in updated_contexts.into_iter() {
            context.update_balance().await?;
        }

        Ok(())
    }

    async fn handle_outgoing(&self, current_daa_score: u64) -> Result<()> {
        let longevity = self.network_params()?.user_transaction_maturity_period_daa();

        self.inner.outgoing.retain(|_, outgoing| {
            if outgoing.acceptance_daa_score() != 0 && (outgoing.acceptance_daa_score() + longevity) < current_daa_score {
                outgoing.originating_context().remove_outgoing_transaction(&outgoing.id());
                false
            } else {
                true
            }
        });

        Ok(())
    }

    pub fn register_outgoing_transaction(&self, outgoing_transaction: OutgoingTransaction) {
        self.inner.outgoing.insert(outgoing_transaction.id(), outgoing_transaction);
    }

    pub fn cancel_outgoing_transaction(&self, transaction_id: TransactionId) {
        self.inner.outgoing.remove(&transaction_id);
    }

    pub async fn handle_discovery(&self, record: TransactionRecord) -> Result<()> {
        if let Some(wallet_bus) = self.wallet_bus() {
            // if UtxoProcessor has an associated wallet_bus installed
            // by the wallet, cascade the discovery to the wallet so that
            // it can check if the record exists in its storage and handle
            // it in accordance to its policies.
            wallet_bus.sender.send(WalletBusMessage::Discovery { record }).await?;
        } else {
            // otherwise we fetch the unixtime and broadcast the discovery event
            let transaction_daa_score = record.block_daa_score();
            match self.rpc_api().get_daa_score_timestamp_estimate(vec![transaction_daa_score]).await {
                Ok(timestamps) => {
                    if let Some(timestamp) = timestamps.first() {
                        let mut record = record.clone();
                        record.set_unixtime(*timestamp);
                        self.notify(Events::Discovery { record }).await?;
                    } else {
                        self.notify(Events::Error {
                            message: format!(
                                "Unable to obtain DAA to unixtime for DAA {transaction_daa_score}, timestamp data is empty"
                            ),
                        })
                        .await?;
                    }
                }
                Err(err) => {
                    self.notify(Events::Error { message: format!("Unable to resolve DAA to unixtime: {err}") }).await?;
                }
            }
        }

        Ok(())
    }

    pub async fn handle_utxo_changed(&self, utxos: UtxosChangedNotification) -> Result<()> {
        use kaspa_txscript::STEALTH_SCRIPT_VERSION;

        let Some(current_daa_score) = self.current_daa_score() else {
            // Defensive: notifications can race with disconnect/shutdown and arrive after `is_connected` is cleared.
            // In that case we don't have a reliable DAA score to classify maturity, so we ignore the notification.
            log_warn!("Ignoring UTXO Changed notification while disconnected");
            return Ok(());
        };

        #[allow(clippy::mutable_key_type)]
        let mut updated_contexts: HashSet<UtxoContext> = HashSet::default();

        // ========================================================================
        // SPLIT: Entries with address vs without address (stealth)
        // ========================================================================

        let (added_with_address, added_without_address): (Vec<_>, Vec<_>) =
            (*utxos.added).clone().into_iter().partition(|entry| entry.address.is_some());

        let (removed_with_address, removed_without_address): (Vec<_>, Vec<_>) =
            (*utxos.removed).clone().into_iter().partition(|entry| entry.address.is_some());

        // ========================================================================
        // STEALTH UTXO PROCESSING (without address)
        // ========================================================================

        // Process added stealth UTXOs
        for entry in added_without_address {
            if entry.utxo_entry.script_public_key.version() != STEALTH_SCRIPT_VERSION {
                continue;
            }

            let outpoint = TransactionOutpoint::new(entry.outpoint.transaction_id, entry.outpoint.index);

            // First try: lookup in outpoint index (O(1))
            if let Some(handler) = self.get_handler_for_outpoint(&outpoint) {
                // Already known outpoint - just update context
                let context = handler.utxo_context();
                updated_contexts.insert(context.clone());

                let utxo_ref: UtxoEntryReference = (&entry).into();
                context.handle_utxo_added(vec![utxo_ref], current_daa_score).await?;
                continue;
            }

            // Second try: iterate handlers and try to claim (rare case - first discovery)
            let handlers = self.stealth_handlers();
            for handler in handlers {
                if let Some(context) = handler.try_claim_utxo(&entry).await {
                    updated_contexts.insert(context.clone());

                    // Register in outpoint index for future lookups
                    self.register_stealth_outpoint(outpoint, *handler.account_id());

                    let utxo_ref: UtxoEntryReference = (&entry).into();
                    context.handle_utxo_added(vec![utxo_ref], current_daa_score).await?;

                    break;
                }
            }
        }

        // Process removed stealth UTXOs
        for entry in removed_without_address {
            if entry.utxo_entry.script_public_key.version() != STEALTH_SCRIPT_VERSION {
                continue;
            }

            let outpoint = TransactionOutpoint::new(entry.outpoint.transaction_id, entry.outpoint.index);

            // Lookup handler by outpoint
            if let Some(handler) = self.get_handler_for_outpoint(&outpoint) {
                let context = handler.utxo_context();
                updated_contexts.insert(context.clone());

                // Remove ephemeral key
                handler.handle_utxo_removed(&outpoint).await?;

                // Remove from outpoint index
                self.unregister_stealth_outpoint(&outpoint);

                // Remove from UTXO context
                let utxo_ref: UtxoEntryReference = (&entry).into();
                context.handle_utxo_removed(vec![utxo_ref], current_daa_score).await?;
            }
        }

        // ========================================================================
        // STANDARD UTXO PROCESSING (with address)
        // ========================================================================

        let added = added_with_address.into_iter().filter_map(|entry| entry.address.clone().map(|address| (address, entry)));
        let mut added = HashMap::group_from(added);

        let removed = removed_with_address.into_iter().filter_map(|entry| entry.address.clone().map(|address| (address, entry)));
        let mut removed = HashMap::group_from(removed);

        // Separate entries that appear in both lists for the same address.
        let mut common_added = HashMap::new();
        for (address, removed_entries) in removed.iter_mut() {
            if let Some(added_entries) = added.get_mut(address) {
                let entries = take_common_added(added_entries, removed_entries);
                if !entries.is_empty() {
                    common_added.insert(address.clone(), entries);
                }
            }
        }

        // Clean up empty entries
        removed.retain(|_, entries| !entries.is_empty());
        added.retain(|_, entries| !entries.is_empty());

        // Process remaining removed entries
        for (address, entries) in removed.into_iter() {
            if let Some(utxo_context) = self.address_to_utxo_context(&address) {
                updated_contexts.insert(utxo_context.clone());
                let entries = entries.iter().map(|entry| entry.into()).collect::<Vec<_>>();
                if entries.is_not_empty() {
                    utxo_context.handle_utxo_removed(entries, current_daa_score).await?;
                }
            } else {
                log_error!("receiving UTXO Changed 'removed' notification for an unknown address: {}", address);
            }
        }

        // Process remaining added entries
        for (address, entries) in added.into_iter() {
            if let Some(utxo_context) = self.address_to_utxo_context(&address) {
                updated_contexts.insert(utxo_context.clone());
                let entries = entries.iter().map(|entry| entry.into()).collect::<Vec<_>>();
                if entries.is_not_empty() {
                    utxo_context.handle_utxo_added(entries, current_daa_score).await?;
                }
            } else {
                log_error!("receiving UTXO Changed 'added' notification for an unknown address: {}", address);
            }
        }

        for (address, entries) in common_added.into_iter() {
            if let Some(utxo_context) = self.address_to_utxo_context(&address) {
                updated_contexts.insert(utxo_context.clone());

                utxo_context.update_utxos(entries, current_daa_score).await?;
            } else {
                log_error!("receiving UTXO Changed 'added' notification for an unknown address: {}", address);
            }
        }

        // Update balances for affected contexts
        for context in updated_contexts.iter() {
            context.update_balance().await?;
        }

        Ok(())
    }

    /// Handles StealthUtxosChanged notifications specifically for stealth UTXOs.
    /// This is called when we receive notifications filtered by script version.
    pub async fn handle_stealth_utxo_changed(&self, notification: StealthUtxosChangedNotification) -> Result<()> {
        let Some(current_daa_score) = self.current_daa_score() else {
            log_warn!("Ignoring StealthUtxosChanged notification while disconnected");
            return Ok(());
        };

        #[allow(clippy::mutable_key_type)]
        let mut updated_contexts: HashSet<UtxoContext> = HashSet::default();

        // Process added stealth UTXOs
        for entry in notification.added.iter() {
            let outpoint = TransactionOutpoint::new(entry.outpoint.transaction_id, entry.outpoint.index);

            // First try: lookup in outpoint index (O(1))
            if let Some(handler) = self.get_handler_for_outpoint(&outpoint) {
                let context = handler.utxo_context();
                updated_contexts.insert(context.clone());

                let utxo_ref: UtxoEntryReference = entry.into();
                context.handle_utxo_added(vec![utxo_ref], current_daa_score).await?;
                continue;
            }

            // Second try: iterate handlers and try to claim (first discovery)
            for handler in self.stealth_handlers() {
                if let Some(context) = handler.try_claim_utxo(entry).await {
                    updated_contexts.insert(context.clone());

                    // Register in outpoint index for future lookups
                    self.register_stealth_outpoint(outpoint, *handler.account_id());

                    let utxo_ref: UtxoEntryReference = entry.into();
                    context.handle_utxo_added(vec![utxo_ref], current_daa_score).await?;
                    break;
                }
            }
        }

        // Process removed stealth UTXOs
        for entry in notification.removed.iter() {
            let outpoint = TransactionOutpoint::new(entry.outpoint.transaction_id, entry.outpoint.index);

            if let Some(handler) = self.get_handler_for_outpoint(&outpoint) {
                let context = handler.utxo_context();
                updated_contexts.insert(context.clone());

                // Remove ephemeral key
                handler.handle_utxo_removed(&outpoint).await?;

                // Remove from outpoint index
                self.unregister_stealth_outpoint(&outpoint);

                // Remove from UTXO context
                let utxo_ref: UtxoEntryReference = entry.into();
                context.handle_utxo_removed(vec![utxo_ref], current_daa_score).await?;
            }
        }

        // Update balances for affected contexts
        for context in updated_contexts.iter() {
            context.update_balance().await?;
        }

        Ok(())
    }

    pub fn is_connected(&self) -> bool {
        self.inner.is_connected.load(Ordering::SeqCst)
    }

    pub fn is_synced(&self) -> bool {
        self.sync_proc().is_synced()
    }

    pub fn is_running(&self) -> bool {
        self.inner.task_is_running.load(Ordering::SeqCst)
    }

    pub async fn init_state_from_server(&self) -> Result<bool> {
        let GetServerInfoResponse {
            rpc_api_version,
            rpc_api_revision,
            server_version,
            network_id: server_network_id,
            has_utxo_index,
            is_synced,
            virtual_daa_score,
            has_stealth_support: _,
            ..
        } = self.rpc_api().get_server_info().await?;

        if rpc_api_version > RPC_API_VERSION {
            let current = format!("{RPC_API_VERSION}.{RPC_API_REVISION}");
            let connected = format!("{rpc_api_version}.{rpc_api_revision}");
            return Err(Error::RpcApiVersion(current, connected));
        }

        if !has_utxo_index {
            self.notify(Events::UtxoIndexNotEnabled { url: self.rpc_url() }).await?;
            return Err(Error::MissingUtxoIndex);
        }

        let network_id = self.network_id()?;
        if network_id != server_network_id {
            return Err(Error::InvalidNetworkType(network_id.to_string(), server_network_id.to_string()));
        }

        self.inner.current_daa_score.store(virtual_daa_score, Ordering::SeqCst);

        log_trace!("Connected to kaspad: '{server_version}' on '{server_network_id}';  SYNC: {is_synced}  DAA: {virtual_daa_score}");
        self.notify(Events::ServerStatus { server_version, is_synced, network_id, url: self.rpc_url() }).await?;

        Ok(is_synced)
    }

    pub async fn handle_connect_impl(&self) -> Result<()> {
        let is_synced = self.init_state_from_server().await?;
        self.inner.is_connected.store(true, Ordering::SeqCst);
        self.register_notification_listener().await?;
        self.notify(Events::UtxoProcStart).await?;
        self.sync_proc().track(is_synced).await?;

        let this = self.clone();
        self.inner.metrics.register_sink(Arc::new(Box::new(move |snapshot: MetricsSnapshot| {
            if let Err(err) = this.deliver_metrics_snapshot(Box::new(snapshot)) {
                println!("Error ingesting metrics snapshot: {}", err);
            }
            None
        })));

        Ok(())
    }

    /// Allows use to supply a channel Sender that will
    /// receive the result of the wRPC connection attempt.
    pub fn set_connection_signaler(&self, signal: Sender<std::result::Result<(), String>>) {
        *self.inner.connection_signaler.lock().unwrap() = Some(signal);
    }

    fn signal_connection(&self, result: std::result::Result<(), String>) -> bool {
        let signal = self.inner.connection_signaler.lock().unwrap().take();
        if let Some(signal) = signal.as_ref() {
            let _ = signal.try_send(result);
            true
        } else {
            false
        }
    }

    pub async fn handle_connect(&self) -> Result<()> {
        let _lock = self.address_registration_lock().await;

        match self.handle_connect_impl().await {
            Err(err) => {
                if !self.signal_connection(Err(err.to_string())) {
                    log_error!("UtxoProcessor: error while connecting to node: {err}");
                }
                self.notify(Events::UtxoProcError { message: err.to_string() }).await?;
                if let Some(client) = self.rpc_client() {
                    // try force disconnect the client if we have failed
                    // to negotiate the connection to the node.
                    client.disconnect().await?;
                }
                Err(err)
            }
            Ok(_) => {
                self.signal_connection(Ok(()));
                Ok(())
            }
        }
    }

    pub async fn handle_disconnect(&self) -> Result<()> {
        let _lock = self.address_registration_lock().await;

        self.inner.is_connected.store(false, Ordering::SeqCst);
        // self.stop_metrics();

        self.inner.metrics.unregister_sink();

        self.unregister_notification_listener().await?;
        self.notify(Events::UtxoProcStop).await?;
        self.cleanup_locked().await?;

        Ok(())
    }

    pub async fn cleanup(&self) -> Result<()> {
        let _lock = self.address_registration_lock().await;
        self.cleanup_locked().await
    }

    async fn cleanup_locked(&self) -> Result<()> {
        let addresses = self.inner.address_to_utxo_context_map.iter().map(|entry| entry.key().as_ref().clone()).collect();
        self.inner.pending.clear();
        self.inner.stasis.clear();
        self.inner.outgoing.clear();
        self.inner.address_to_utxo_context_map.clear();
        // Clear stealth structures
        self.inner.stealth_store.clear();
        // The local state is already released: a failed request must not keep the wallet from closing.
        if let Err(err) = self.unsubscribe_addresses(addresses).await {
            log_warn!("UtxoProcessor: unable to unsubscribe from address notifications: {err}");
        }
        Ok(())
    }

    async fn register_notification_listener(&self) -> Result<()> {
        let listener_id = self.rpc_api().register_new_listener(ChannelConnection::new(
            "utxo processor",
            self.inner.notification_channel.sender.clone(),
            ChannelType::Persistent,
        ));
        *self.inner.listener_id.lock().unwrap() = Some(listener_id);
        self.rpc_api().start_notify(listener_id, Scope::VirtualDaaScoreChanged(VirtualDaaScoreChangedScope {})).await?;
        Ok(())
    }

    async fn unregister_notification_listener(&self) -> Result<()> {
        let listener_id = self.inner.listener_id.lock().unwrap().take();
        if let Some(id) = listener_id {
            // we do not need this as we are unregister the entire listener here...
            self.rpc_api().unregister_listener(id).await?;
        }
        Ok(())
    }

    async fn handle_notification(&self, notification: Notification) -> Result<()> {
        let _lock = self.inner.notification_guard.write().await;

        match notification {
            Notification::VirtualDaaScoreChanged(virtual_daa_score_changed_notification) => {
                self.handle_daa_score_change(virtual_daa_score_changed_notification.virtual_daa_score).await?;
            }

            Notification::UtxosChanged(utxos_changed_notification) => {
                if !self.is_synced() {
                    self.sync_proc().track(true).await?;
                }

                self.handle_utxo_changed(utxos_changed_notification).await?;
            }

            Notification::StealthUtxosChanged(stealth_notification) => {
                if !self.is_synced() {
                    self.sync_proc().track(true).await?;
                }

                self.handle_stealth_utxo_changed(stealth_notification).await?;
            }

            _ => {
                log_warn!("unknown notification: {:?}", notification);
            }
        }

        Ok(())
    }

    fn deliver_metrics_snapshot(&self, snapshot: Box<MetricsSnapshot>) -> Result<()> {
        let metrics_kinds = self.inner.metrics_kinds.lock().unwrap().clone();
        for kind in metrics_kinds.into_iter() {
            match kind {
                MetricsUpdateKind::WalletMetrics => {
                    let mempool_size = snapshot.get(&Metric::NetworkMempoolSize) as u64;
                    let metrics = MetricsUpdate::WalletMetrics { mempool_size };
                    self.try_notify(Events::Metrics { network_id: self.network_id()?, metrics })?;
                }
                MetricsUpdateKind::MasterMetrics => {
                    let master = MasterMetrics::global().snapshot();
                    let metrics = MetricsUpdate::MasterMetrics { metrics: master };
                    self.try_notify(Events::Metrics { network_id: self.network_id()?, metrics })?;
                }
            }
        }

        Ok(())
    }

    pub async fn start_metrics(&self) -> Result<()> {
        self.inner.metrics.start_task().await?;
        self.inner.metrics.bind_rpc(self.try_rpc_api());

        Ok(())
    }

    pub async fn stop_metrics(&self) -> Result<()> {
        self.inner.metrics.stop_task().await?;
        self.inner.metrics.bind_rpc(None);

        Ok(())
    }

    pub async fn start(&self) -> Result<()> {
        let this = self.clone();
        if this.inner.task_is_running.load(Ordering::SeqCst) {
            return Err(Error::custom("UtxoProcessor::start() called while task is already running"));
        }
        let Some(rpc_ctl) = this.try_rpc_ctl() else {
            return Err(Error::custom("UtxoProcessor RPC not initialized"));
        };
        this.inner.task_is_running.store(true, Ordering::SeqCst);
        let rpc_ctl_channel = rpc_ctl.multiplexer().channel();
        let task_ctl_receiver = self.inner.task_ctl.request.receiver.clone();
        let task_ctl_sender = self.inner.task_ctl.response.sender.clone();
        let notification_receiver = self.inner.notification_channel.receiver.clone();

        // handle power up on an already connected rpc channel
        // clients relying on UtxoProcessor state should monitor
        // for and handle `UtxoProcStart` and `UtxoProcStop` events.
        if rpc_ctl.is_connected() {
            this.handle_connect().await.unwrap_or_else(|err| log_error!("{err}"));
        }

        spawn(async move {
            loop {
                select_biased! {
                    msg = rpc_ctl_channel.receiver.recv().fuse() => {
                        match msg {
                            Ok(msg) => {

                                // handle RPC channel connection and disconnection events
                                match msg {
                                    RpcState::Connected => {
                                        if !this.is_connected() && this.handle_connect().await.is_ok() {
                                            if let Ok(network_id) = this.network_id() {
                                                this.inner
                                                    .multiplexer
                                                    .try_broadcast(Box::new(Events::Connect { network_id, url: this.rpc_url() }))
                                                    .unwrap_or_else(|err| log_error!("{err}"));
                                            } else {
                                                log_warn!("UtxoProcessor missing network id during connection; Connect event skipped");
                                            }
                                        }
                                    },
                                    RpcState::Disconnected => {
                                        if this.is_connected() {
                                            if let Ok(network_id) = this.network_id() {
                                                this.inner
                                                    .multiplexer
                                                    .try_broadcast(Box::new(Events::Disconnect { network_id, url: this.rpc_url() }))
                                                    .unwrap_or_else(|err| log_error!("{err}"));
                                            } else {
                                                log_warn!("UtxoProcessor missing network id during disconnect; Disconnect event skipped");
                                            }
                                            this.handle_disconnect().await.unwrap_or_else(|err| log_error!("{err}"));
                                        }
                                    }
                                }
                            }
                            Err(err) => {
                                log_error!("UtxoProcessor: error while receiving rpc_ctl_channel message: {err}");
                                log_error!("Suspending UTXO processor...");
                                break;
                            }
                        }
                    }
                    notification = notification_receiver.recv().fuse() => {
                        match notification {
                            Ok(notification) => {
                                if let Err(err) = this.handle_notification(notification).await {
                                    this.notify(Events::UtxoProcError { message: err.to_string() }).await.ok();
                                    log_error!("error while handling notification: {err}");
                                }
                            }
                            Err(err) => {
                                log_error!("RPC notification channel error: {err}");
                                log_error!("Suspending UTXO processor...");
                                break;
                            }
                        }
                    },

                    // we use select_biased to drain rpc_ctl
                    // and notifications before shutting down
                    // as such task_ctl is last in the poll order
                    _ = task_ctl_receiver.recv().fuse() => {
                        break;
                    },

                }
            }

            // handle power down on rpc channel that remains connected
            if this.is_connected() {
                this.handle_disconnect().await.unwrap_or_else(|err| log_error!("{err}"));
            }

            this.inner.task_is_running.store(false, Ordering::SeqCst);
            task_ctl_sender.send(()).await.ok();
        });
        Ok(())
    }

    pub async fn stop(&self) -> Result<()> {
        if self.inner.task_is_running.load(Ordering::SeqCst) {
            self.inner.sync_proc.stop().await?;
            if let Err(err) = self.inner.task_ctl.signal(()).await {
                log_warn!("UtxoProcessor::stop_task() `signal` error: {err}");
            }
        }
        Ok(())
    }

    pub fn enable_metrics_kinds(&self, metrics_kinds: &[MetricsUpdateKind]) {
        *self.inner.metrics_kinds.lock().unwrap() = metrics_kinds.to_vec();
    }

    pub fn add_metrics_kinds(&self, metrics_kinds: &[MetricsUpdateKind]) {
        let mut guard = self.inner.metrics_kinds.lock().unwrap();
        for kind in metrics_kinds {
            if !guard.contains(kind) {
                guard.push(kind.clone());
            }
        }
    }

    pub async fn start_fee_rate_poller(&self, poller_interval: Duration) -> Result<()> {
        self.stop_fee_rate_poller().await.ok();

        let this = self.clone();
        this.inner.fee_rate_task_is_running.store(true, Ordering::SeqCst);
        let fee_rate_task_ctl_receiver = self.inner.fee_rate_task_ctl.request.receiver.clone();
        let fee_rate_task_ctl_sender = self.inner.fee_rate_task_ctl.response.sender.clone();

        let mut interval = workflow_core::task::interval(poller_interval);

        spawn(async move {
            loop {
                select_biased! {
                    _ = interval.next().fuse() => {
                        let Some(rpc_api) = this.try_rpc_api() else {
                            log_warn!("Fee rate poller tick while RPC is not initialized");
                            continue;
                        };
                        if let Ok(fee_rate) = rpc_api.get_fee_estimate().await {
                            let RpcFeeEstimate { priority_bucket, normal_buckets, low_buckets } = fee_rate;
                            let Some(normal_bucket) = normal_buckets.first().copied() else {
                                log_warn!("Fee rate poller received empty normal_buckets");
                                continue;
                            };
                            let Some(low_bucket) = low_buckets.first().copied() else {
                                log_warn!("Fee rate poller received empty low_buckets");
                                continue;
                            };
                            this.notify(Events::FeeRate {
                                priority : priority_bucket.into(),
                                normal : normal_bucket.into(),
                                low : low_bucket.into()
                            }).await.ok();
                        }
                    },
                    _ = fee_rate_task_ctl_receiver.recv().fuse() => {
                        break;
                    },
                }
            }

            this.inner.fee_rate_task_is_running.store(false, Ordering::SeqCst);
            fee_rate_task_ctl_sender.send(()).await.ok();
        });

        Ok(())
    }

    pub async fn stop_fee_rate_poller(&self) -> Result<()> {
        if self.inner.fee_rate_task_is_running.load(Ordering::SeqCst)
            && let Err(err) = self.inner.fee_rate_task_ctl.signal(()).await
        {
            log_warn!("UtxoProcessor::stop_fee_rate_poller() `signal` error: {err}");
        }
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod mock {
    use super::*;

    impl UtxoProcessor {
        pub fn mock_set_connected(&self, connected: bool) {
            self.inner.is_connected.store(connected, Ordering::SeqCst);
        }

        // pub fn mock_set_daa_score(&self, connected : bool) {
        //     self.inner.is_connected.store(connected, Ordering::SeqCst);
        // }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::RpcCoreMock;
    use crate::utxo::UtxoContextBinding;
    use kaspa_addresses::Version;
    use kaspa_notify::notifier::Notify;
    use kaspa_rpc_core::{RpcTransactionOutpoint, RpcUtxoEntry, RpcUtxosByAddressesEntry};

    #[tokio::test]
    async fn address_registration_routes_notification_before_subscription_returns() -> Result<()> {
        let rpc = Arc::new(RpcCoreMock::new());
        rpc.start();
        let network = NetworkId::new(NetworkType::Devnet);
        let processor = UtxoProcessor::new(Some(rpc.clone().into()), Some(network), None, None);
        processor.register_notification_listener().await?;
        processor.mock_set_connected(true);
        let owner = UtxoContext::new(&processor, UtxoContextBinding::default());
        let address = Address::new(Prefix::Devnet, Version::PubKey, &[7; 32]);
        let entry = RpcUtxosByAddressesEntry {
            address: Some(address.clone()),
            outpoint: RpcTransactionOutpoint { transaction_id: TransactionId::from_bytes([8; 32]), index: 0 },
            utxo_entry: RpcUtxoEntry::new(100, kaspa_txscript::pay_to_address_script(&address).unwrap(), 0, false),
        };
        let outpoint = TransactionOutpoint::new(entry.outpoint.transaction_id, entry.outpoint.index);
        rpc.mock_set_start_notify_hook({
            let processor = processor.clone();
            move || {
                let processor = processor.clone();
                let entry = entry.clone();
                async move {
                    processor
                        .handle_utxo_changed(UtxosChangedNotification { added: Arc::new(vec![entry]), removed: Arc::default() })
                        .await
                        .map_err(|error| kaspa_rpc_core::RpcError::General(error.to_string()))
                }
            }
        });
        let registered = owner.register_addresses(std::slice::from_ref(&address)).await;
        rpc.mock_clear_start_notify_hook();
        registered?;
        assert!(owner.contains_outpoint(&outpoint), "the first notification must reach its owner before subscribe returns");
        owner.clear().await?;
        processor.unregister_notification_listener().await?;
        rpc.join().await;
        Ok(())
    }

    #[tokio::test]
    async fn address_registration_rolls_back_only_new_ownership_on_subscribe_failure() -> Result<()> {
        let rpc = Arc::new(RpcCoreMock::new());
        rpc.start();
        let processor = UtxoProcessor::new(Some(rpc.clone().into()), None, None, None);
        processor.register_notification_listener().await?;
        processor.mock_set_connected(true);
        let owner = UtxoContext::new(&processor, UtxoContextBinding::default());
        let other = UtxoContext::new(&processor, UtxoContextBinding::default());
        let existing = Address::new(Prefix::Testnet, Version::PubKey, &[9; 32]);
        let fresh = Address::new(Prefix::Testnet, Version::PubKey, &[10; 32]);
        owner.register_addresses(std::slice::from_ref(&existing)).await?;
        rpc.mock_set_start_notify_hook(|| async { Err(kaspa_rpc_core::RpcError::General("subscription rejected".into())) });
        let registered = owner.register_addresses(&[existing.clone(), fresh.clone()]).await;
        rpc.mock_clear_start_notify_hook();
        assert!(registered.is_err());
        assert!(processor.address_to_utxo_context(&existing).unwrap().same_instance(&owner));
        assert!(processor.address_to_utxo_context(&fresh).is_none());
        assert_eq!(owner.addresses().len(), 1);
        assert!(owner.addresses().contains(&existing));
        other.register_addresses(std::slice::from_ref(&fresh)).await?;
        assert!(processor.address_to_utxo_context(&fresh).unwrap().same_instance(&other));
        owner.clear().await?;
        other.clear().await?;
        processor.unregister_notification_listener().await?;
        rpc.join().await;
        Ok(())
    }

    #[tokio::test]
    async fn address_registration_preserves_the_owner_and_its_subscription() -> Result<()> {
        let rpc = Arc::new(RpcCoreMock::new());
        rpc.start();
        let processor = UtxoProcessor::new(Some(rpc.clone().into()), None, None, None);
        processor.register_notification_listener().await?;
        processor.mock_set_connected(true);

        let owner = UtxoContext::new(&processor, UtxoContextBinding::default());
        let other = UtxoContext::new(&processor, UtxoContextBinding::default());
        let address = Address::new(Prefix::Testnet, Version::PubKey, &[1; 32]);
        let fresh = Address::new(Prefix::Testnet, Version::PubKey, &[2; 32]);
        owner.register_addresses(std::slice::from_ref(&address)).await?;
        owner.clone().register_addresses(std::slice::from_ref(&address)).await?;

        assert!(other.register_addresses(&[fresh.clone(), address.clone()]).await.is_err());
        assert!(other.addresses().is_empty());
        assert!(processor.address_to_utxo_context(&fresh).is_none());

        other.unregister_addresses(vec![address.clone()]).await?;
        other.clear().await?;
        assert!(processor.address_to_utxo_context(&address).unwrap().same_instance(&owner));

        let entry = RpcUtxosByAddressesEntry {
            address: Some(address.clone()),
            outpoint: RpcTransactionOutpoint { transaction_id: TransactionId::from_bytes([3; 32]), index: 0 },
            utxo_entry: RpcUtxoEntry::new(100, kaspa_txscript::pay_to_address_script(&address).unwrap(), 1, false),
        };
        rpc.core_notifier()
            .notify(Notification::UtxosChanged(UtxosChangedNotification { added: Arc::new(vec![entry]), removed: Arc::default() }))
            .unwrap();
        let delivered = tokio::time::timeout(std::time::Duration::from_secs(2), processor.inner.notification_channel.receiver.recv())
            .await
            .expect("owner's subscription must stay active")
            .unwrap();
        assert!(matches!(delivered, Notification::UtxosChanged(_)));

        owner.clear().await?;
        assert!(processor.address_to_utxo_context(&address).is_none());

        // Processor cleanup can leave stale local membership in the old context.
        owner.register_addresses(std::slice::from_ref(&address)).await?;
        processor.cleanup().await?;
        other.register_addresses(std::slice::from_ref(&address)).await?;
        owner.clear().await?;
        assert!(processor.address_to_utxo_context(&address).unwrap().same_instance(&other));
        other.clear().await?;
        processor.unregister_notification_listener().await?;
        rpc.join().await;
        Ok(())
    }

    #[tokio::test]
    async fn failed_unsubscribe_releases_ownership_and_does_not_block_cleanup() -> Result<()> {
        let processor = UtxoProcessor::new(Some(Arc::new(RpcCoreMock::new()).into()), None, None, None);
        let owner = UtxoContext::new(&processor, UtxoContextBinding::default());
        let other = UtxoContext::new(&processor, UtxoContextBinding::default());
        let address = Address::new(Prefix::Testnet, Version::PubKey, &[11; 32]);

        // Connected without a listener: every unsubscribe request fails.
        owner.register_addresses(std::slice::from_ref(&address)).await?;
        processor.mock_set_connected(true);
        assert!(owner.clear().await.is_err());
        assert!(processor.address_to_utxo_context(&address).is_none(), "a failed request must not leave a stale owner");

        processor.mock_set_connected(false);
        other.register_addresses(std::slice::from_ref(&address)).await?;
        processor.mock_set_connected(true);
        processor.cleanup().await?;
        assert!(processor.address_to_utxo_context(&address).is_none());
        Ok(())
    }

    #[tokio::test]
    async fn address_registration_waits_until_the_connection_is_ready() -> Result<()> {
        use std::sync::atomic::AtomicUsize;

        let rpc = Arc::new(RpcCoreMock::new());
        rpc.start();
        let network = NetworkId::with_suffix(NetworkType::Testnet, 17);
        let processor = UtxoProcessor::new(Some(rpc.clone().into()), Some(network), None, None);
        let checks = Arc::new(AtomicUsize::new(0));
        rpc.mock_set_start_notify_hook({
            let (processor, checks) = (processor.clone(), checks.clone());
            move || {
                checks.fetch_add(1, Ordering::SeqCst);
                let locked = processor.inner.connect_disconnect_guard.try_lock().is_none();
                async move { locked.then_some(()).ok_or(kaspa_rpc_core::RpcError::General("the lock is not held".into())) }
            }
        });
        let connected = processor.handle_connect().await;
        rpc.mock_clear_start_notify_hook();
        connected?;
        assert_eq!(checks.load(Ordering::SeqCst), 1);
        processor.handle_disconnect().await?;
        rpc.join().await;
        Ok(())
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn account_with_already_tracked_addresses_does_not_block_other_accounts() -> Result<()> {
        use crate::encryption::EncryptionKind;
        use crate::storage::PrvKeyData;
        use crate::wallet::{Wallet, args::WalletCreateArgs};

        let rpc = Arc::new(RpcCoreMock::new());
        rpc.start();
        let network = NetworkId::with_suffix(NetworkType::Testnet, 17);
        let wallet = Arc::new(Wallet::try_with_rpc(Some(rpc.clone().into()), Wallet::resident_store()?, Some(network))?);
        let secret = Secret::from("same-address accounts");
        let args = WalletCreateArgs::new(Some("same-address".into()), None, EncryptionKind::XChaCha20Poly1305, None, true);
        crate::api::traits::WalletApi::wallet_create(wallet.clone(), secret.clone(), args).await?;

        // A keypair account ignores the ECDSA flag when it builds its address, so the first two accounts share one.
        let mut ids = Vec::new();
        for (byte, ecdsa) in [(1u8, false), (1, true), (2, false)] {
            let key = secp256k1::SecretKey::from_slice(&[byte; 32])?;
            let key_data = PrvKeyData::try_new_from_secret_key(key, None, EncryptionKind::XChaCha20Poly1305)?;
            let key_id = key_data.id;
            wallet.store().as_prv_key_data_store()?.store(&secret, key_data).await?;
            ids.push(*wallet.create_account_keypair(&secret, None, key_id, None, ecdsa).await?.id());
        }

        let processor = wallet.utxo_processor();
        processor.register_notification_listener().await?;
        processor.mock_set_connected(true);
        let guard = wallet.guard();
        let guard = guard.lock().await;
        wallet.activate_accounts(Some(&ids), &guard).await?;
        let active = ids.iter().map(|id| wallet.active_accounts().get(id).is_some()).collect::<Vec<_>>();
        assert_eq!(active, [true, false, true]);

        processor.unregister_notification_listener().await?;
        rpc.join().await;
        Ok(())
    }

    #[test]
    fn overlapping_outpoints_keep_first_added_entry_and_removal_order() {
        let entry = |tx, index, daa_score| RpcUtxosByAddressesEntry {
            address: Some(Address::new(Prefix::Testnet, kaspa_addresses::Version::PubKey, &[1; 32])),
            outpoint: RpcTransactionOutpoint { transaction_id: TransactionId::from_bytes([tx; 32]), index },
            utxo_entry: RpcUtxoEntry::new(100, ScriptPublicKey::from_vec(0, vec![]), daa_score, false),
        };

        let mut added = vec![entry(1, 0, 10), entry(2, 0, 20), entry(1, 1, 30), entry(1, 0, 40), entry(3, 0, 50)];
        let mut removed = vec![entry(2, 0, 1), entry(4, 0, 2), entry(1, 0, 3), entry(2, 0, 4), entry(2, 1, 5)];

        let common = take_common_added(&mut added, &mut removed);
        let scores = |entries: Vec<RpcUtxosByAddressesEntry>| {
            entries.into_iter().map(|entry| entry.utxo_entry.block_daa_score).collect::<Vec<_>>()
        };
        assert_eq!(common.iter().map(UtxoEntryReference::block_daa_score).collect::<Vec<_>>(), [20, 10, 20]);
        assert_eq!(scores(added), [30, 50]);
        assert_eq!(scores(removed), [2, 5]);
    }
}
