//! Core server implementation for ClientAPI

use super::collector::{MasterAwareConsensusCollector, StealthAwareIndexCollector};
use crate::converter::feerate_estimate::{FeeEstimateConverter, FeeEstimateVerboseConverter};
use crate::converter::{consensus::ConsensusConverter, index::IndexConverter, protocol::ProtocolConverter};
use async_trait::async_trait;
use kaspa_consensus_core::api::counters::ProcessingCounters;
use kaspa_consensus_core::config::params::Params;
use kaspa_consensus_core::daa_score_timestamp::DaaScoreTimestamp;
use kaspa_consensus_core::errors::block::RuleError;
use kaspa_consensus_core::tx::{TransactionQueryResult, TransactionType};
use kaspa_consensus_core::utxo::utxo_inquirer::UtxoInquirerError;
use kaspa_consensus_core::{
    block::Block,
    coinbase::{MinerData, coinbase_payload_len},
    config::{Config, params::ForkActivation},
    network::NetworkType,
    tx::{COINBASE_TRANSACTION_INDEX, Transaction},
};
use kaspa_consensus_notify::{
    notifier::ConsensusNotifier,
    {connection::ConsensusChannelConnection, notification::Notification as ConsensusNotification},
};
use kaspa_consensusmanager::ConsensusManager;
use kaspa_core::time::unix_now;
use kaspa_core::{
    core::Core,
    debug,
    kaspad_env::version,
    signals::Shutdown,
    task::service::{AsyncService, AsyncServiceError, AsyncServiceFuture},
    task::tick::TickService,
    trace, warn,
};
use kaspa_index_core::indexed_utxos::BalanceByScriptPublicKey;
use kaspa_index_core::{
    connection::IndexChannelConnection, indexed_utxos::UtxoSetByScriptPublicKey, notification::Notification as IndexNotification,
    notifier::IndexNotifier,
};
use kaspa_index_processor::processor::StealthAnchorHintCache;
use kaspa_mining::feerate::FeeEstimateVerbose;
use kaspa_mining::model::tx_query::TransactionQuery;
use kaspa_mining::{manager::MiningManagerProxy, mempool::tx::Orphan};
use kaspa_notify::listener::ListenerLifespan;
use kaspa_notify::subscription::context::SubscriptionContext;
use kaspa_notify::subscription::{MutationPolicies, UtxosChangedMutationPolicy};
use kaspa_notify::{
    collector::DynCollector,
    connection::ChannelType,
    events::{EVENT_TYPE_ARRAY, EventSwitches, EventType},
    listener::ListenerId,
    notifier::Notifier,
    scope::Scope,
    subscriber::{Subscriber, SubscriptionManager},
};
use kaspa_p2p_flows::flow_context::FlowContext;
use kaspa_p2p_lib::common::ProtocolError;
use kaspa_p2p_mining::rule_engine::MiningRuleEngine;
use kaspa_perf_monitor::{Monitor as PerfMonitor, counters::CountersSnapshot};
use kaspa_rpc_core::RpcTransactionId;
use kaspa_rpc_core::{
    Notification, RpcError, RpcResult,
    api::{
        connection::DynRpcConnection,
        ops::{RPC_API_REVISION, RPC_API_VERSION},
        rpc::{MAX_SAFE_WINDOW_SIZE, RpcApi},
    },
    model::*,
    notify::connection::ChannelConnection,
};
use kaspa_stealth::{StealthAddress, try_create_stealth_output};
use kaspa_system_info::SystemInfo;
use kaspa_txscript::{
    STEALTH_SCRIPT_VERSION, extract_script_pub_key_address, extract_stealth_output, pay_to_address_script, pay_to_stealth,
};
use kaspa_utils::{channel::Channel, triggers::SingleTrigger};
use kaspa_utils::{expiring_cache::ExpiringCache, hex::ToHex};
use kaspa_utils_tower::counters::TowerConnectionCounters;
use kaspa_utxoindex::api::UtxoIndexProxy;
use log::{error, info};
use once_cell::sync::OnceCell;
use std::time::Duration;
use std::{
    collections::{HashMap, HashSet, hash_map::Entry},
    iter::once,
    sync::{Arc, Mutex, atomic::Ordering},
    vec,
};
use tokio::join;
use workflow_rpc::server::WebSocketCounters as WrpcServerCounters;

/// Preserve index failures: an unavailable authoritative view is not an empty balance.
fn index_query_result<T, E: std::fmt::Display>(result: Result<T, E>) -> RpcResult<T> {
    result.map_err(|error| RpcError::General(format!("Database error: {error}")))
}

fn ensure_v2_acceptance_data_available(transitional_ibd: bool) -> RpcResult<()> {
    if transitional_ibd { Err(RpcError::ConsensusInTransitionalIbdState) } else { Ok(()) }
}

fn compute_mldsa_master_status(params: &Params, virtual_daa_score: u64) -> (bool, Option<u64>, bool) {
    match params.mldsa_master_activation {
        activation if activation == ForkActivation::always() => return (true, Some(0), false),
        activation if activation == ForkActivation::never() => return (false, None, false),
        _ => {}
    }

    let activation_daa = Some(params.mldsa_master_activation.daa_score());

    let mut enabled = params.mldsa_master_enabled(virtual_daa_score);
    let mut invalid_activation = false;

    if let Some(activation_daa) = activation_daa {
        let merge_depth = params.merge_depth();
        let bps = params.bps_history().get(virtual_daa_score); // blocks per second
        let daa_per_day = bps.saturating_mul(86_400);
        let buffer = std::cmp::max(merge_depth.saturating_mul(3), daa_per_day);
        let min_allowed_activation = virtual_daa_score.saturating_add(buffer);

        if activation_daa < min_allowed_activation {
            invalid_activation = true;
            enabled = false;
        }
    }

    (enabled, activation_daa, invalid_activation)
}

/// A service implementing the Rpc API at kaspa_rpc_core level.
///
/// Collects notifications from the consensus and forwards them to
/// actual protocol-featured services. Thanks to the subscription pattern,
/// notifications are sent to the registered services only if the actually
/// need them.
///
/// ### Implementation notes
///
/// This was designed to have a unique instance in the whole application,
/// though multiple instances could coexist safely.
///
/// Any lower-level service providing an actual protocol, like gPRC should
/// register into this instance in order to get notifications. The data flow
/// from this instance to registered services and backwards should occur
/// by adding respectively to the registered service a Collector and a
/// Subscriber.
struct AnchorInfo {
    metadata: Option<String>,
    _registered_at: u64,
}

#[async_trait]
pub trait DelegationProvider: Send + Sync {
    async fn list_by_anchor(&self, anchor: [u8; 32]) -> RpcResult<Vec<RpcDelegationRecord>>;
    async fn has_masters(&self) -> RpcResult<bool>;
}

pub struct RpcCoreService {
    consensus_manager: Arc<ConsensusManager>,
    notifier: Arc<Notifier<Notification, ChannelConnection>>,
    mining_manager: MiningManagerProxy,
    flow_context: Arc<FlowContext>,
    utxoindex: Option<UtxoIndexProxy>,
    config: Arc<Config>,
    consensus_converter: Arc<ConsensusConverter>,
    index_converter: Arc<IndexConverter>,
    protocol_converter: Arc<ProtocolConverter>,
    core: Arc<Core>,
    processing_counters: Arc<ProcessingCounters>,
    wrpc_borsh_counters: Arc<WrpcServerCounters>,
    wrpc_json_counters: Arc<WrpcServerCounters>,
    shutdown: SingleTrigger,
    core_shutdown_request: SingleTrigger,
    perf_monitor: Arc<PerfMonitor<Arc<TickService>>>,
    p2p_tower_counters: Arc<TowerConnectionCounters>,
    grpc_tower_counters: Arc<TowerConnectionCounters>,
    system_info: SystemInfo,
    fee_estimate_cache: ExpiringCache<RpcFeeEstimate>,
    fee_estimate_verbose_cache: ExpiringCache<kaspa_mining::errors::MiningManagerResult<GetFeeEstimateExperimentalResponse>>,
    mining_rule_engine: Arc<MiningRuleEngine>,
    mldsa_anchors: Mutex<HashMap<[u8; 32], AnchorInfo>>,
    mldsa_anchor_keys: Arc<Mutex<HashSet<[u8; 32]>>>,
    delegation_provider: Arc<Mutex<Option<Arc<dyn DelegationProvider>>>>,
    anchor_hint_cache: Arc<StealthAnchorHintCache>,
}

const RPC_CORE: &str = "rpc-core";
const MAX_MLDSA_ANCHORS: usize = 10_000;
const MAX_MLDSA_METADATA_LEN: usize = 512;

impl RpcCoreService {
    pub const IDENT: &'static str = "rpc-core-service";

    #[allow(clippy::too_many_arguments)]
    pub fn new(
        consensus_manager: Arc<ConsensusManager>,
        consensus_notifier: Arc<ConsensusNotifier>,
        index_notifier: Option<Arc<IndexNotifier>>,
        mining_manager: MiningManagerProxy,
        flow_context: Arc<FlowContext>,
        subscription_context: SubscriptionContext,
        utxoindex: Option<UtxoIndexProxy>,
        config: Arc<Config>,
        core: Arc<Core>,
        processing_counters: Arc<ProcessingCounters>,
        wrpc_borsh_counters: Arc<WrpcServerCounters>,
        wrpc_json_counters: Arc<WrpcServerCounters>,
        perf_monitor: Arc<PerfMonitor<Arc<TickService>>>,
        p2p_tower_counters: Arc<TowerConnectionCounters>,
        grpc_tower_counters: Arc<TowerConnectionCounters>,
        system_info: SystemInfo,
        mining_rule_engine: Arc<MiningRuleEngine>,
        anchor_hint_cache: Option<Arc<StealthAnchorHintCache>>,
    ) -> Self {
        // This notifier UTXOs subscription granularity to index-processor or consensus notifier
        let policies = match index_notifier {
            Some(_) => MutationPolicies::new(UtxosChangedMutationPolicy::AddressSet),
            None => MutationPolicies::new(UtxosChangedMutationPolicy::Wildcard),
        };

        // Wallet-provided hooks (optional)
        let mldsa_anchor_keys: Arc<Mutex<HashSet<[u8; 32]>>> = Arc::new(Mutex::new(HashSet::new()));
        let delegation_provider: Arc<Mutex<Option<Arc<dyn DelegationProvider>>>> = Arc::new(Mutex::new(None));

        // Prepare consensus-notify objects
        let consensus_notify_channel = Channel::<ConsensusNotification>::default();
        let consensus_notify_listener_id = consensus_notifier.register_new_listener(
            ConsensusChannelConnection::new(RPC_CORE, consensus_notify_channel.sender(), ChannelType::Closable),
            ListenerLifespan::Static(Default::default()),
        );

        // Prepare the rpc-core notifier objects
        let mut consensus_events: EventSwitches = EVENT_TYPE_ARRAY[..].into();
        consensus_events[EventType::UtxosChanged] = false;
        consensus_events[EventType::PruningPointUtxoSetOverride] = index_notifier.is_none();
        let consensus_converter = Arc::new(ConsensusConverter::new(consensus_manager.clone(), config.clone()));
        let consensus_collector = Arc::new(MasterAwareConsensusCollector::new(
            "rpc-core <= consensus",
            consensus_notify_channel.receiver(),
            consensus_converter.clone(),
            mldsa_anchor_keys.clone(),
            delegation_provider.clone(),
            1_000,
        ));
        let consensus_subscriber = Arc::new(Subscriber::new(
            "rpc-core => consensus",
            consensus_events,
            consensus_notifier.clone(),
            consensus_notify_listener_id,
        ));
        let mut collectors: Vec<DynCollector<Notification>> = vec![consensus_collector];
        let mut subscribers = vec![consensus_subscriber];

        // Prepare index-processor objects if an IndexService is provided
        let index_converter = Arc::new(IndexConverter::new(config.clone()));
        if let Some(ref index_notifier) = index_notifier {
            let index_notify_channel = Channel::<IndexNotification>::default();
            let index_notify_listener_id = index_notifier.clone().register_new_listener(
                IndexChannelConnection::new(RPC_CORE, index_notify_channel.sender(), ChannelType::Closable),
                ListenerLifespan::Static(policies),
            );

            let index_events: EventSwitches = [EventType::UtxosChanged, EventType::PruningPointUtxoSetOverride].as_ref().into();
            let index_collector = Arc::new(StealthAwareIndexCollector::new(
                "rpc-core <= index",
                index_notify_channel.receiver(),
                index_converter.clone(),
            ));
            let index_subscriber = Arc::new(Subscriber::new_with_local_utxos(
                "rpc-core => index",
                index_events,
                index_notifier.clone(),
                index_notify_listener_id,
            ));

            collectors.push(index_collector);
            subscribers.push(index_subscriber);
        }

        // Protocol converter
        let protocol_converter = Arc::new(ProtocolConverter::new(flow_context.clone()));

        // Create the rcp-core notifier
        let notifier =
            Arc::new(Notifier::new(RPC_CORE, EVENT_TYPE_ARRAY[..].into(), collectors, subscribers, subscription_context, 1, policies));

        Self {
            consensus_manager,
            notifier,
            mining_manager,
            flow_context,
            utxoindex,
            config,
            consensus_converter,
            index_converter,
            protocol_converter,
            core,
            processing_counters,
            wrpc_borsh_counters,
            wrpc_json_counters,
            shutdown: SingleTrigger::default(),
            core_shutdown_request: SingleTrigger::default(),
            perf_monitor,
            p2p_tower_counters,
            grpc_tower_counters,
            system_info,
            fee_estimate_cache: ExpiringCache::new(Duration::from_millis(500), Duration::from_millis(1000)),
            fee_estimate_verbose_cache: ExpiringCache::new(Duration::from_millis(500), Duration::from_millis(1000)),
            mining_rule_engine,
            mldsa_anchors: Mutex::new(HashMap::new()),
            mldsa_anchor_keys,
            delegation_provider,
            anchor_hint_cache: anchor_hint_cache.unwrap_or_else(|| Arc::new(StealthAnchorHintCache::new())),
        }
    }

    pub fn set_delegation_provider(&self, provider: Arc<dyn DelegationProvider>) {
        let mut guard = self.delegation_provider.lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(provider);
    }

    /// External hook (e.g. the indexer) to register an anchor_hint by outpoint.
    pub fn register_anchor_hint(&self, txid: RpcTransactionId, index: u32, anchor_hint: [u8; 4]) {
        self.anchor_hint_cache.insert(txid, index, anchor_hint);
    }

    pub fn start_impl(&self) {
        self.notifier().start();
    }

    pub async fn join(&self) -> RpcResult<()> {
        trace!("{} joining notifier", Self::IDENT);
        self.notifier().join().await?;
        Ok(())
    }

    #[inline(always)]
    pub fn notifier(&self) -> Arc<Notifier<Notification, ChannelConnection>> {
        self.notifier.clone()
    }

    #[inline(always)]
    pub fn subscription_context(&self) -> SubscriptionContext {
        self.notifier.subscription_context().clone()
    }

    pub fn validate_subscription_start(&self, scope: &Scope) -> RpcResult<()> {
        validate_subscription_start(scope, self.config.unsafe_rpc)
    }

    pub fn core_shutdown_request_listener(&self) -> triggered::Listener {
        self.core_shutdown_request.listener.clone()
    }

    fn pay_to_address_script_checked(&self, address: &RpcAddress) -> RpcResult<kaspa_consensus_core::tx::ScriptPublicKey> {
        if address.version == kaspa_addresses::Version::Stealth {
            return Err(RpcError::General(
                "Stealth addresses require ephemeral output data and cannot be used with this operation".to_string(),
            ));
        }
        pay_to_address_script(address).map_err(|err| RpcError::General(err.to_string()))
    }

    async fn get_utxo_set_by_script_public_key<'a>(
        &self,
        addresses: impl Iterator<Item = &'a RpcAddress>,
    ) -> RpcResult<UtxoSetByScriptPublicKey> {
        let script_public_keys =
            addresses.map(|address| self.pay_to_address_script_checked(address)).collect::<RpcResult<HashSet<_>>>()?;

        let Some(utxoindex) = self.utxoindex.clone() else {
            return Err(RpcError::NoUtxoIndex);
        };
        index_query_result(utxoindex.get_utxos_by_script_public_keys(script_public_keys).await)
    }

    async fn get_balance_by_script_public_key<'a>(
        &self,
        addresses: impl Iterator<Item = &'a RpcAddress>,
    ) -> RpcResult<BalanceByScriptPublicKey> {
        let script_public_keys =
            addresses.map(|address| self.pay_to_address_script_checked(address)).collect::<RpcResult<HashSet<_>>>()?;

        let Some(utxoindex) = self.utxoindex.clone() else {
            return Err(RpcError::NoUtxoIndex);
        };
        index_query_result(utxoindex.get_balance_by_script_public_keys(script_public_keys).await)
    }

    fn extract_tx_query(&self, filter_transaction_pool: bool, include_orphan_pool: bool) -> RpcResult<TransactionQuery> {
        match (filter_transaction_pool, include_orphan_pool) {
            (true, true) => Ok(TransactionQuery::OrphansOnly),
            // Note that the first `true` indicates *filtering* transactions and the second `false` indicates not including
            // orphan txs -- hence the query would be empty by definition and is thus useless
            (true, false) => Err(RpcError::InconsistentMempoolTxQuery),
            (false, true) => Ok(TransactionQuery::All),
            (false, false) => Ok(TransactionQuery::TransactionsOnly),
        }
    }

    /// Extracts stealth outputs from a block for view tag scanning
    fn extract_stealth_outputs_from_block(&self, block: &Block) -> Vec<RpcStealthOutputInfo> {
        block
            .transactions
            .iter()
            .flat_map(|tx| {
                let tx_id = tx.id();
                let rpc_tx_id: RpcTransactionId = tx_id;
                let is_coinbase = tx.is_coinbase();
                tx.outputs.iter().enumerate().filter_map(move |(idx, out)| {
                    if out.script_public_key.version() != STEALTH_SCRIPT_VERSION {
                        return None;
                    }
                    let eph = extract_stealth_output(&out.script_public_key).ok()?;
                    let hint = self.anchor_hint_cache.get(&rpc_tx_id, idx as u32);
                    Some(RpcStealthOutputInfo::new(
                        rpc_tx_id,
                        idx as u32,
                        eph.view_tag,
                        faster_hex::hex_string(&eph.ephemeral_pubkey.serialize()),
                        faster_hex::hex_string(&eph.destination_pubkey.serialize()),
                        out.value,
                        is_coinbase,
                        hint,
                    ))
                })
            })
            .collect()
    }
}

#[async_trait]
impl RpcApi for RpcCoreService {
    async fn submit_block_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: SubmitBlockRequest,
    ) -> RpcResult<SubmitBlockResponse> {
        let session = self.consensus_manager.consensus().unguarded_session();
        let sink_daa_score_timestamp = session.async_get_sink_daa_score_timestamp().await;

        // do not attempt to submit blocks while in unstable ibd state.
        if session.async_is_consensus_in_transitional_ibd_state().await {
            return Err(RpcError::ConsensusInTransitionalIbdState);
        }

        // TODO: consider adding an error field to SubmitBlockReport to document both the report and error fields
        let is_synced = self.mining_rule_engine.should_mine(sink_daa_score_timestamp);

        if !self.config.enable_unsynced_mining && !is_synced {
            // error = "Block not submitted - node is not synced"
            return Ok(SubmitBlockResponse { report: SubmitBlockReport::Reject(SubmitBlockRejectReason::IsInIBD) });
        }

        let try_block: RpcResult<Block> = request.block.try_into();
        if let Err(err) = &try_block {
            trace!("incoming SubmitBlockRequest with block conversion error: {}", err);
            // error = format!("Could not parse block: {0}", err)
            return Ok(SubmitBlockResponse { report: SubmitBlockReport::Reject(SubmitBlockRejectReason::BlockInvalid) });
        }
        let block = try_block?;
        let hash = block.hash();

        if !request.allow_non_daa_blocks {
            let virtual_daa_score = session.get_virtual_daa_score();

            // A simple heuristic check which signals that the mined block is out of date
            // and should not be accepted unless user explicitly requests.
            let difficulty_window_duration = self.config.difficulty_window_duration_in_block_units();
            if virtual_daa_score > difficulty_window_duration
                && block.header.daa_score < virtual_daa_score - difficulty_window_duration
            {
                // error = format!("Block rejected. Reason: block DAA score {0} is too far behind virtual's DAA score {1}", block.header.daa_score, virtual_daa_score)
                return Ok(SubmitBlockResponse { report: SubmitBlockReport::Reject(SubmitBlockRejectReason::BlockInvalid) });
            }
        }

        trace!("incoming SubmitBlockRequest for block {}", hash);
        match self.flow_context.submit_rpc_block(&session, block.clone()).await {
            Ok(_) => Ok(SubmitBlockResponse { report: SubmitBlockReport::Success }),
            Err(ProtocolError::RuleError(RuleError::BadMerkleRoot(h1, h2))) => {
                warn!(
                    "The RPC submitted block {} triggered a {} error: {}.
NOTE: This error usually indicates an RPC conversion error between the node and the miner. This is likely to reflect using a NON-SUPPORTED miner.",
                    hash,
                    stringify!(RuleError::BadMerkleRoot),
                    RuleError::BadMerkleRoot(h1, h2)
                );
                if self.config.net.is_mainnet() {
                    warn!("Printing the full block for debug purposes:\n{:?}", block);
                }
                Ok(SubmitBlockResponse { report: SubmitBlockReport::Reject(SubmitBlockRejectReason::BlockInvalid) })
            }
            Err(err) => {
                warn!("The RPC submitted block triggered an error: {}\nPrinting the full block for debug purposes:\n{:?}", err, block);
                Ok(SubmitBlockResponse { report: SubmitBlockReport::Reject(SubmitBlockRejectReason::BlockInvalid) })
            }
        }
    }

    async fn get_block_template_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetBlockTemplateRequest,
    ) -> RpcResult<GetBlockTemplateResponse> {
        trace!("incoming GetBlockTemplate request");

        if *self.config.net == NetworkType::Mainnet && !self.config.enable_mainnet_mining {
            return Err(RpcError::General("Mining on mainnet is not supported for initial Rust versions".to_owned()));
        }

        // Make sure the pay address prefix matches the config network type
        // Support both regular and stealth prefixes
        let is_stealth = request.pay_address.prefix.is_stealth();
        let expected_prefix = if is_stealth { self.config.prefix().to_stealth() } else { Some(self.config.prefix()) };
        if expected_prefix != Some(request.pay_address.prefix) {
            return Err(kaspa_addresses::AddressError::InvalidPrefix(request.pay_address.prefix.to_string()))?;
        }

        // Build block template
        let session = self.consensus_manager.consensus().unguarded_session();

        // do not attempt to mine blocks while in unstable ibd state.
        if session.async_is_consensus_in_transitional_ibd_state().await {
            return Err(RpcError::ConsensusInTransitionalIbdState);
        }

        // Generate script_public_key based on address type
        let script_public_key = if is_stealth {
            // Parse StealthAddress from payload (64 bytes: 32B scan + 32B spend)
            let payload = &request.pay_address.payload;
            if payload.len() != 64 {
                return Err(RpcError::General(format!(
                    "Invalid stealth address payload length: expected 64 bytes, got {}",
                    payload.len()
                )));
            }
            let mut scan = [0u8; 32];
            let mut spend = [0u8; 32];
            scan.copy_from_slice(&payload[0..32]);
            spend.copy_from_slice(&payload[32..64]);
            let stealth_addr =
                StealthAddress::from_bytes(scan, spend).map_err(|e| RpcError::General(format!("Invalid stealth address: {}", e)))?;

            // Generate ephemeral output and create stealth ScriptPublicKey
            let ephemeral = try_create_stealth_output(&stealth_addr)
                .map_err(|e| RpcError::General(format!("Failed to create stealth output: {}", e)))?;
            pay_to_stealth(&ephemeral)
        } else {
            self.pay_to_address_script_checked(&request.pay_address)?
        };
        let version_bytes = version().as_bytes();
        let extra_data_len = request.extra_data.len().saturating_add(version_bytes.len()).saturating_add(1);
        if coinbase_payload_len(script_public_key.script().len(), extra_data_len) > self.config.max_coinbase_payload_len {
            return Err(RpcError::CoinbasePayloadLengthAboveMax(self.config.max_coinbase_payload_len));
        }
        let extra_data = version_bytes.iter().chain(once(&b'/')).chain(&request.extra_data).copied().collect::<Vec<_>>();
        let miner_data: MinerData = MinerData::new(script_public_key, extra_data);
        let block_template = self.mining_manager.clone().get_block_template(&session, miner_data).await?;

        // Check coinbase tx payload length
        if block_template.block.transactions[COINBASE_TRANSACTION_INDEX].payload.len() > self.config.max_coinbase_payload_len {
            return Err(RpcError::CoinbasePayloadLengthAboveMax(self.config.max_coinbase_payload_len));
        }

        Ok(GetBlockTemplateResponse {
            block: block_template.block.into(),
            is_synced: self.mining_rule_engine.should_mine(DaaScoreTimestamp {
                timestamp: block_template.selected_parent_timestamp,
                daa_score: block_template.selected_parent_daa_score,
            }),
        })
    }

    async fn get_current_block_color_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetCurrentBlockColorRequest,
    ) -> RpcResult<GetCurrentBlockColorResponse> {
        // unguarded is safe because there's only one consensus call
        let session = self.consensus_manager.consensus().unguarded_session();

        match session.async_get_merged_block_context(request.hash).await {
            Ok(Some(info)) => Ok(GetCurrentBlockColorResponse { blue: info.is_blue }),
            Ok(None) | Err(_) => Err(RpcError::MergerNotFound(request.hash)),
        }
    }

    async fn get_block_reward_info_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetBlockRewardInfoRequest,
    ) -> RpcResult<GetBlockRewardInfoResponse> {
        let session = self.consensus_manager.consensus().session().await;
        let header: RpcHeader = session.async_get_header(request.hash).await?.as_ref().into();

        let Some(merging_chain_block_info) = session.async_get_merged_block_context(request.hash).await? else {
            return Ok(GetBlockRewardInfoResponse::new(header, RpcBlockColor::Unknown, None, None, None));
        };

        let merging_chain_block_hash = merging_chain_block_info.merging_chain_block_hash;
        let confirmation_count = merging_chain_block_info.confirmation_count;
        if !merging_chain_block_info.is_blue {
            return Ok(GetBlockRewardInfoResponse::new(
                header,
                RpcBlockColor::Red,
                Some(confirmation_count),
                Some(merging_chain_block_hash),
                None,
            ));
        }

        let reward_amount = session.async_get_merged_blue_reward(request.hash, merging_chain_block_hash).await?;

        Ok(GetBlockRewardInfoResponse::new(
            header,
            RpcBlockColor::Blue,
            Some(confirmation_count),
            Some(merging_chain_block_hash),
            Some(reward_amount),
        ))
    }

    async fn get_block_call(&self, _connection: Option<&DynRpcConnection>, request: GetBlockRequest) -> RpcResult<GetBlockResponse> {
        // TODO: test
        let session = self.consensus_manager.consensus().session().await;
        let block = session.async_get_block_even_if_header_only(request.hash).await?;
        Ok(GetBlockResponse {
            block: self
                .consensus_converter
                .get_block(&session, &block, request.include_transactions, request.include_transactions)
                .await?,
        })
    }

    async fn get_blocks_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetBlocksRequest,
    ) -> RpcResult<GetBlocksResponse> {
        // Validate that user didn't set include_transactions without setting include_blocks
        if !request.include_blocks && request.include_transactions {
            return Err(RpcError::InvalidGetBlocksRequest);
        }

        let session = self.consensus_manager.consensus().session().await;

        // If low_hash is empty - use genesis instead.
        let low_hash = match request.low_hash {
            Some(low_hash) => {
                // Make sure low_hash points to an existing and valid block
                session.async_get_ghostdag_data(low_hash).await?;
                low_hash
            }
            None => self.config.genesis.hash,
        };

        // Get hashes between low_hash and sink
        let sink_hash = session.async_get_sink().await;

        // We use +1 because low_hash is also returned
        // max_blocks MUST be >= mergeset_size_limit + 1
        let max_blocks = self.config.mergeset_size_limit() as usize + 1;
        let (block_hashes, high_hash) = session.async_get_hashes_between(low_hash, sink_hash, max_blocks).await?;

        // If the high hash is equal to sink it means get_hashes_between didn't skip any hashes, and
        // there's space to add the sink anticone, otherwise we cannot add the anticone because
        // there's no guarantee that all of the anticone root ancestors will be present.
        let filtered_sink_anticone = if high_hash == sink_hash {
            // Get the sink anticone and filter out duplicates: remove low_hash and any blocks already in block_hashes
            // This prevents the bug where low_hash appears twice (once at the start and once in sink_anticone)
            let sink_anticone = session.async_get_anticone(sink_hash).await?;
            let mut seen_hashes: std::collections::HashSet<_> = once(low_hash).chain(block_hashes.iter().copied()).collect();
            sink_anticone.into_iter().filter(|hash| seen_hashes.insert(*hash)).collect()
        } else {
            vec![]
        };

        // Prepend low hash to make it inclusive and append the filtered sink anticone
        let block_hashes = once(low_hash).chain(block_hashes).chain(filtered_sink_anticone).collect::<Vec<_>>();
        let blocks = if request.include_blocks {
            let mut blocks = Vec::with_capacity(block_hashes.len());
            for hash in block_hashes.iter().copied() {
                let block = session.async_get_block_even_if_header_only(hash).await?;
                let rpc_block = self
                    .consensus_converter
                    .get_block(&session, &block, request.include_transactions, request.include_transactions)
                    .await?;
                blocks.push(rpc_block)
            }
            blocks
        } else {
            Vec::new()
        };
        Ok(GetBlocksResponse { block_hashes, blocks })
    }

    async fn get_info_call(&self, _connection: Option<&DynRpcConnection>, _request: GetInfoRequest) -> RpcResult<GetInfoResponse> {
        let session = self.consensus_manager.consensus().unguarded_session();
        let sink_daa_score_timestamp = session.async_get_sink_daa_score_timestamp().await;
        let is_synced = self.mining_rule_engine.is_sink_recent_and_connected(sink_daa_score_timestamp)
            && !session.async_is_consensus_in_transitional_ibd_state().await;
        Ok(GetInfoResponse {
            p2p_id: self.flow_context.node_id.to_string(),
            mempool_size: self.mining_manager.transaction_count_sample(TransactionQuery::TransactionsOnly),
            server_version: version().to_string(),
            is_utxo_indexed: self.config.utxoindex,
            is_synced,
            has_notify_command: true,
            has_message_id: true,
        })
    }

    async fn get_mempool_entry_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetMempoolEntryRequest,
    ) -> RpcResult<GetMempoolEntryResponse> {
        let query = self.extract_tx_query(request.filter_transaction_pool, request.include_orphan_pool)?;
        let Some(transaction) = self.mining_manager.clone().get_transaction(request.transaction_id, query).await else {
            return Err(RpcError::TransactionNotFound(request.transaction_id));
        };
        let session = self.consensus_manager.consensus().unguarded_session();
        Ok(GetMempoolEntryResponse::new(self.consensus_converter.get_mempool_entry(&session, &transaction)))
    }

    async fn get_mempool_entries_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetMempoolEntriesRequest,
    ) -> RpcResult<GetMempoolEntriesResponse> {
        let query = self.extract_tx_query(request.filter_transaction_pool, request.include_orphan_pool)?;
        let session = self.consensus_manager.consensus().unguarded_session();
        let (transactions, orphans) = self.mining_manager.clone().get_all_transactions(query).await;
        let mempool_entries = transactions
            .iter()
            .chain(orphans.iter())
            .map(|transaction| self.consensus_converter.get_mempool_entry(&session, transaction))
            .collect();
        Ok(GetMempoolEntriesResponse::new(mempool_entries))
    }

    async fn get_mempool_entries_by_addresses_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetMempoolEntriesByAddressesRequest,
    ) -> RpcResult<GetMempoolEntriesByAddressesResponse> {
        let query = self.extract_tx_query(request.filter_transaction_pool, request.include_orphan_pool)?;
        let session = self.consensus_manager.consensus().unguarded_session();
        let script_public_keys =
            request.addresses.iter().map(|address| self.pay_to_address_script_checked(address)).collect::<RpcResult<HashSet<_>>>()?;
        let grouped_txs = self.mining_manager.clone().get_transactions_by_addresses(script_public_keys, query).await;
        let mempool_entries = grouped_txs
            .owners
            .iter()
            .map(|(script_public_key, owner_transactions)| -> RpcResult<_> {
                let address = extract_script_pub_key_address(script_public_key, self.config.prefix())
                    .map_err(|e| RpcError::General(format!("Failed to convert script public key into an address: {e}")))?;
                Ok(self.consensus_converter.get_mempool_entries_by_address(
                    &session,
                    address,
                    owner_transactions,
                    &grouped_txs.transactions,
                ))
            })
            .collect::<RpcResult<Vec<_>>>()?;
        Ok(GetMempoolEntriesByAddressesResponse::new(mempool_entries))
    }

    async fn submit_transaction_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: SubmitTransactionRequest,
    ) -> RpcResult<SubmitTransactionResponse> {
        let allow_orphan = self.config.unsafe_rpc && request.allow_orphan;
        if !self.config.unsafe_rpc && request.allow_orphan {
            debug!(
                "SubmitTransaction RPC command called with AllowOrphan enabled while node in safe RPC mode -- switching to ForbidOrphan."
            );
        }

        let transaction: Transaction = request.transaction.try_into()?;
        let transaction_id = transaction.id();
        let session = self.consensus_manager.consensus().unguarded_session();
        let orphan = match allow_orphan {
            true => Orphan::Allowed,
            false => Orphan::Forbidden,
        };
        self.flow_context.submit_rpc_transaction(&session, transaction, orphan).await.map_err(|err| {
            let err = RpcError::RejectedTransaction(transaction_id, err.to_string());
            debug!("{err}");
            err
        })?;
        Ok(SubmitTransactionResponse::new(transaction_id))
    }

    async fn submit_transaction_replacement_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: SubmitTransactionReplacementRequest,
    ) -> RpcResult<SubmitTransactionReplacementResponse> {
        let transaction: Transaction = request.transaction.try_into()?;
        let transaction_id = transaction.id();
        let session = self.consensus_manager.consensus().unguarded_session();
        let replaced_transaction =
            self.flow_context.submit_rpc_transaction_replacement(&session, transaction).await.map_err(|err| {
                let err = RpcError::RejectedTransaction(transaction_id, err.to_string());
                debug!("{err}");
                err
            })?;
        Ok(SubmitTransactionReplacementResponse::new(transaction_id, (&*replaced_transaction).into()))
    }

    async fn get_current_network_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        _: GetCurrentNetworkRequest,
    ) -> RpcResult<GetCurrentNetworkResponse> {
        Ok(GetCurrentNetworkResponse::new(*self.config.net))
    }

    async fn get_subnetwork_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        _: GetSubnetworkRequest,
    ) -> RpcResult<GetSubnetworkResponse> {
        Err(RpcError::NotImplemented)
    }

    async fn get_sink_call(&self, _connection: Option<&DynRpcConnection>, _: GetSinkRequest) -> RpcResult<GetSinkResponse> {
        Ok(GetSinkResponse::new(self.consensus_manager.consensus().unguarded_session().async_get_sink().await))
    }

    async fn get_sink_blue_score_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        _: GetSinkBlueScoreRequest,
    ) -> RpcResult<GetSinkBlueScoreResponse> {
        let session = self.consensus_manager.consensus().unguarded_session();
        Ok(GetSinkBlueScoreResponse::new(session.async_get_ghostdag_data(session.async_get_sink().await).await?.blue_score))
    }

    async fn get_virtual_chain_from_block_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetVirtualChainFromBlockRequest,
    ) -> RpcResult<GetVirtualChainFromBlockResponse> {
        let session = self.consensus_manager.consensus().session().await;

        // This RPC call attempts to retrieve transactions on route from the block to the virtual
        // These transactions may not be present during a transitional state where the sink is missing a block body
        if session.async_is_consensus_in_transitional_ibd_state().await {
            return Err(RpcError::ConsensusInTransitionalIbdState);
        }
        // batch_size is set to 10 times the mergeset_size_limit.
        // this means batch_size is 2480 on 10 bps, and 1800 on mainnet.
        // this bounds by number of merged blocks, if include_accepted_transactions = true
        // else it returns the batch_size amount on pure chain blocks.
        // Note: batch_size does not bound removed chain blocks, only added chain blocks.
        let batch_size = (self.config.mergeset_size_limit() * 10) as usize;
        let mut virtual_chain_batch = session.async_get_virtual_chain_from_block(request.start_hash, Some(batch_size)).await?;

        if let Some(min_confirmation_count) = request.min_confirmation_count
            && min_confirmation_count > 0
        {
            let sink_blue_score = session.async_get_sink_blue_score().await;

            while !virtual_chain_batch.added.is_empty() {
                let vc_last_accepted_block_hash = virtual_chain_batch.added.last().unwrap();
                let vc_last_accepted_block = session.async_get_block(*vc_last_accepted_block_hash).await?;

                let distance = sink_blue_score.saturating_sub(vc_last_accepted_block.header.blue_score);

                if distance > min_confirmation_count {
                    break;
                }

                virtual_chain_batch.added.pop();
            }
        }

        let accepted_transaction_ids = if request.include_accepted_transaction_ids {
            let accepted_transaction_ids = self
                .consensus_converter
                .get_virtual_chain_accepted_transaction_ids(&session, &virtual_chain_batch, Some(batch_size))
                .await?;
            // bound added to the length of the accepted transaction ids, which is bounded by merged blocks
            virtual_chain_batch.added.truncate(accepted_transaction_ids.len());
            accepted_transaction_ids
        } else {
            vec![]
        };
        Ok(GetVirtualChainFromBlockResponse::new(virtual_chain_batch.removed, virtual_chain_batch.added, accepted_transaction_ids))
    }

    async fn get_block_count_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        _: GetBlockCountRequest,
    ) -> RpcResult<GetBlockCountResponse> {
        Ok(self.consensus_manager.consensus().unguarded_session().async_estimate_block_count().await)
    }

    async fn get_utxos_by_addresses_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetUtxosByAddressesRequest,
    ) -> RpcResult<GetUtxosByAddressesResponse> {
        if !self.config.utxoindex {
            return Err(RpcError::NoUtxoIndex);
        }
        let session = self.consensus_manager.consensus().unguarded_session();
        // do not retrieve utxos  while in unstable ibd state.
        if session.async_is_consensus_in_transitional_ibd_state().await {
            return Err(RpcError::ConsensusInTransitionalIbdState);
        }

        // TODO: discuss if the entry order is part of the method requirements
        //       (the current impl does not retain an entry order matching the request addresses order)
        let entry_map = self.get_utxo_set_by_script_public_key(request.addresses.iter()).await?;
        Ok(GetUtxosByAddressesResponse::new(self.index_converter.get_utxos_by_addresses_entries(&entry_map)))
    }

    async fn get_utxos_by_script_version_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetUtxosByScriptVersionRequest,
    ) -> RpcResult<GetUtxosByScriptVersionResponse> {
        if !self.config.unsafe_rpc && request.script_version == STEALTH_SCRIPT_VERSION {
            warn!("get_utxos_by_script_version(stealth) called while node in safe RPC mode -- ignoring.");
            return Err(RpcError::UnavailableInSafeMode);
        }
        if !self.config.utxoindex {
            return Err(RpcError::NoUtxoIndex);
        }
        let session = self.consensus_manager.consensus().unguarded_session();
        if session.async_is_consensus_in_transitional_ibd_state().await {
            return Err(RpcError::ConsensusInTransitionalIbdState);
        }

        // Reject zero explicitly: with the lookahead row removed it would otherwise return
        // an empty page and a cursor that cannot make progress.
        let limit = match request.limit {
            Some(0) => return Err(RpcError::General("limit must be greater than zero".to_string())),
            Some(limit) => limit.min(10000),
            None => 1000,
        } as usize;
        let fetch_limit = limit.saturating_add(1);
        let target_version = request.script_version;
        let cursor_key = match request.cursor {
            Some(cursor) if !cursor.cursor_key.is_empty() => {
                cursor.validate_key().map_err(|error| RpcError::General(error.to_string()))?;
                Some(cursor.cursor_key)
            }
            _ => None,
        };

        let utxoindex = self.utxoindex.clone().ok_or(RpcError::NoUtxoIndex)?;
        let mut raw_entries =
            index_query_result(utxoindex.get_utxos_by_script_version(target_version, cursor_key, fetch_limit).await)?;

        let mut next_cursor_raw: Option<(RpcTransactionOutpoint, Vec<u8>)> = None;
        if raw_entries.len() == fetch_limit
            && let Some((_, outpoint, _, raw_key)) = raw_entries.pop()
        {
            next_cursor_raw = Some((RpcTransactionOutpoint::from(outpoint), raw_key));
        }

        let mut entries = Vec::with_capacity(raw_entries.len());
        for (script_public_key, outpoint, compact_entry, _) in raw_entries.into_iter() {
            let rpc_entry =
                RpcUtxoEntry::new(compact_entry.amount, script_public_key, compact_entry.block_daa_score, compact_entry.is_coinbase);
            entries.push(RpcUtxosByScriptVersionEntry::new(outpoint.into(), rpc_entry));
        }

        let next_cursor =
            next_cursor_raw.map(|(outpoint, raw_key)| RpcScriptVersionCursor::new(outpoint.transaction_id, outpoint.index, raw_key));

        Ok(GetUtxosByScriptVersionResponse::new(entries, next_cursor))
    }

    async fn get_block_view_tags_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetBlockViewTagsRequest,
    ) -> RpcResult<GetBlockViewTagsResponse> {
        let session = self.consensus_manager.consensus().session().await;
        let block = session.async_get_block_even_if_header_only(request.hash).await?;

        let stealth_outputs = self.extract_stealth_outputs_from_block(&block);

        Ok(GetBlockViewTagsResponse::new(request.hash, block.header.daa_score, stealth_outputs))
    }

    async fn get_balance_by_address_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetBalanceByAddressRequest,
    ) -> RpcResult<GetBalanceByAddressResponse> {
        if !self.config.utxoindex {
            return Err(RpcError::NoUtxoIndex);
        }

        let session = self.consensus_manager.consensus().unguarded_session();

        // do not retrieve utxo balances while in unstable ibd state.
        if session.async_is_consensus_in_transitional_ibd_state().await {
            return Err(RpcError::ConsensusInTransitionalIbdState);
        }
        let entry_map = self.get_balance_by_script_public_key(once(&request.address)).await?;
        let balance = entry_map.values().sum();
        Ok(GetBalanceByAddressResponse::new(balance))
    }

    async fn get_balances_by_addresses_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetBalancesByAddressesRequest,
    ) -> RpcResult<GetBalancesByAddressesResponse> {
        if !self.config.utxoindex {
            return Err(RpcError::NoUtxoIndex);
        }
        let session = self.consensus_manager.consensus().unguarded_session();

        // do not retrieve utxo balances while in unstable ibd state.
        if session.async_is_consensus_in_transitional_ibd_state().await {
            return Err(RpcError::ConsensusInTransitionalIbdState);
        }
        let entry_map = self.get_balance_by_script_public_key(request.addresses.iter()).await?;
        let entries = request
            .addresses
            .iter()
            .map(|address| {
                let script_public_key = self.pay_to_address_script_checked(address)?;
                let balance = entry_map.get(&script_public_key).copied();
                Ok(RpcBalancesByAddressesEntry { address: address.to_owned(), balance })
            })
            .collect::<RpcResult<Vec<_>>>()?;
        Ok(GetBalancesByAddressesResponse::new(entries))
    }

    async fn get_coin_supply_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        _: GetCoinSupplyRequest,
    ) -> RpcResult<GetCoinSupplyResponse> {
        if !self.config.utxoindex {
            return Err(RpcError::NoUtxoIndex);
        }
        let session = self.consensus_manager.consensus().unguarded_session();

        // do not retrieve supply balances while in unstable ibd state.
        if session.async_is_consensus_in_transitional_ibd_state().await {
            return Err(RpcError::ConsensusInTransitionalIbdState);
        }
        let utxoindex = self.utxoindex.clone().ok_or(RpcError::NoUtxoIndex)?;
        let circulating_sompi = utxoindex.get_circulating_supply().await.map_err(|e| RpcError::General(e.to_string()))?;
        Ok(GetCoinSupplyResponse::new(self.config.subsidy_schedule.max_supply(), circulating_sompi))
    }

    async fn get_daa_score_timestamp_estimate_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetDaaScoreTimestampEstimateRequest,
    ) -> RpcResult<GetDaaScoreTimestampEstimateResponse> {
        let session = self.consensus_manager.consensus().session().await;
        // TODO: cache samples based on sufficient recency of the data and append sink data
        let mut headers = session.async_get_chain_block_samples().await;
        let mut requested_daa_scores = request.daa_scores.clone();
        let mut daa_score_timestamp_map = HashMap::<u64, u64>::new();

        headers.reverse();
        requested_daa_scores.sort_by(|a, b| b.cmp(a));

        let mut header_idx = 0;
        let mut req_idx = 0;

        // TODO (relaxed; post-HF): the below interpolation should remain valid also after the hardfork as long
        // as the two pruning points used are both either from before activation or after. The only exception are
        // the two pruning points before and after activation. However this inaccuracy can be considered negligible.
        // Alternatively, we can remedy this post the HF by manually adding a (DAA score, timestamp) point from the
        // moment of activation.

        // Loop runs at O(n + m) where n = # pp headers, m = # requested daa_scores
        // Loop will always end because in the worst case the last header with daa_score = 0 (the genesis)
        // will cause every remaining requested daa_score to be "found in range"
        //
        // TODO: optimize using binary search over the samples to obtain O(m log n) complexity (which is an improvement assuming m << n)
        while header_idx < headers.len() && req_idx < request.daa_scores.len() {
            let header = headers.get(header_idx).unwrap();
            let curr_daa_score = requested_daa_scores[req_idx];

            // Found daa_score in range
            if header.daa_score <= curr_daa_score {
                // For daa_score later than the last header, we estimate in milliseconds based on the difference
                let time_adjustment = if header_idx == 0 {
                    // estimate milliseconds = (daa_score * target_time_per_block)
                    (curr_daa_score - header.daa_score).saturating_mul(self.config.target_time_per_block())
                } else {
                    // "next" header is the one that we processed last iteration
                    let next_header = &headers[header_idx - 1];
                    // Unlike DAA scores which are monotonic (over the selected chain), timestamps are not strictly monotonic, so we avoid assuming so
                    let time_between_headers = next_header.timestamp.saturating_sub(header.timestamp);
                    let score_between_query_and_header = (curr_daa_score - header.daa_score) as f64;
                    let score_between_headers = (next_header.daa_score - header.daa_score) as f64;
                    // Interpolate the timestamp delta using the estimated fraction based on DAA scores
                    ((time_between_headers as f64) * (score_between_query_and_header / score_between_headers)) as u64
                };

                let daa_score_timestamp = header.timestamp.saturating_add(time_adjustment);
                daa_score_timestamp_map.insert(curr_daa_score, daa_score_timestamp);

                // Process the next daa score that's <= than current one (at earlier idx)
                req_idx += 1;
            } else {
                header_idx += 1;
            }
        }

        // Note: it is safe to assume all entries exist in the map since the first sampled header is expected to have daa_score=0
        let timestamps = request.daa_scores.iter().map(|curr_daa_score| daa_score_timestamp_map[curr_daa_score]).collect();

        Ok(GetDaaScoreTimestampEstimateResponse::new(timestamps))
    }

    async fn get_fee_estimate_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        _request: GetFeeEstimateRequest,
    ) -> RpcResult<GetFeeEstimateResponse> {
        let mining_manager = self.mining_manager.clone();
        let estimate =
            self.fee_estimate_cache.get(async move { mining_manager.get_realtime_feerate_estimations().await.into_rpc() }).await;
        Ok(GetFeeEstimateResponse { estimate })
    }

    async fn get_fee_estimate_experimental_call(
        &self,
        connection: Option<&DynRpcConnection>,
        request: GetFeeEstimateExperimentalRequest,
    ) -> RpcResult<GetFeeEstimateExperimentalResponse> {
        if request.verbose {
            let mining_manager = self.mining_manager.clone();
            let consensus_manager = self.consensus_manager.clone();
            let prefix = self.config.prefix();

            let response = self
                .fee_estimate_verbose_cache
                .get(async move {
                    let session = consensus_manager.consensus().unguarded_session();
                    mining_manager.get_realtime_feerate_estimations_verbose(&session, prefix).await.map(FeeEstimateVerbose::into_rpc)
                })
                .await?;
            Ok(response)
        } else {
            let estimate = self.get_fee_estimate_call(connection, GetFeeEstimateRequest {}).await?.estimate;
            Ok(GetFeeEstimateExperimentalResponse { estimate, verbose: None })
        }
    }

    async fn get_utxo_return_address_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetUtxoReturnAddressRequest,
    ) -> RpcResult<GetUtxoReturnAddressResponse> {
        let session = self.consensus_manager.consensus().session().await;

        // do not retrieve utxos while in unstable ibd state.
        if session.async_is_consensus_in_transitional_ibd_state().await {
            return Err(RpcError::ConsensusInTransitionalIbdState);
        }

        match session
            .async_get_transactions_by_accepting_daa_score(
                request.accepting_block_daa_score,
                Some(vec![request.txid]),
                TransactionType::SignableTransaction,
            )
            .await?
        {
            TransactionQueryResult::SignableTransaction(txs) => {
                if txs.is_empty() {
                    return Err(RpcError::ConsensusError(UtxoInquirerError::TransactionNotFound.into()));
                };

                if txs[0].tx.inputs.is_empty() || txs[0].entries.is_empty() {
                    return Err(RpcError::ConsensusError(UtxoInquirerError::TxFromCoinbase.into()));
                }

                if let Some(utxo_entry) = &txs[0].entries[0] {
                    if let Ok(address) = extract_script_pub_key_address(&utxo_entry.script_public_key, self.config.prefix()) {
                        Ok(GetUtxoReturnAddressResponse { return_address: address })
                    } else {
                        Err(RpcError::ConsensusError(UtxoInquirerError::NonStandard.into()))
                    }
                } else {
                    Err(RpcError::ConsensusError(UtxoInquirerError::UnfilledUtxoEntry.into()))
                }
            }
            TransactionQueryResult::Transaction(_) => Err(RpcError::ConsensusError(UtxoInquirerError::TransactionNotFound.into())),
        }
    }

    async fn ping_call(&self, _connection: Option<&DynRpcConnection>, _: PingRequest) -> RpcResult<PingResponse> {
        Ok(PingResponse {})
    }

    async fn get_headers_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        _request: GetHeadersRequest,
    ) -> RpcResult<GetHeadersResponse> {
        Err(RpcError::NotImplemented)
    }

    async fn get_block_dag_info_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        _: GetBlockDagInfoRequest,
    ) -> RpcResult<GetBlockDagInfoResponse> {
        let session = self.consensus_manager.consensus().unguarded_session();
        let (consensus_stats, tips, pruning_point, sink) =
            join!(session.async_get_stats(), session.async_get_tips(), session.async_pruning_point(), session.async_get_sink());
        Ok(GetBlockDagInfoResponse::new(
            self.config.net,
            consensus_stats.block_counts.block_count,
            consensus_stats.block_counts.header_count,
            tips,
            self.consensus_converter.get_difficulty_ratio(consensus_stats.virtual_stats.bits),
            consensus_stats.virtual_stats.past_median_time,
            session.get_virtual_parents().into_iter().collect::<Vec<_>>(),
            pruning_point,
            consensus_stats.virtual_stats.daa_score,
            sink,
        ))
    }

    async fn estimate_network_hashes_per_second_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: EstimateNetworkHashesPerSecondRequest,
    ) -> RpcResult<EstimateNetworkHashesPerSecondResponse> {
        if !self.config.unsafe_rpc && request.window_size > MAX_SAFE_WINDOW_SIZE {
            return Err(RpcError::WindowSizeExceedingMaximum(request.window_size, MAX_SAFE_WINDOW_SIZE));
        }
        if request.window_size as u64 > self.config.pruning_depth() {
            return Err(RpcError::WindowSizeExceedingPruningDepth(request.window_size, self.config.pruning_depth()));
        }

        // In the previous golang implementation the convention for virtual was the following const.
        // In the current implementation, consensus behaves the same when it gets a None instead.
        const LEGACY_VIRTUAL: kaspa_hashes::Hash = kaspa_hashes::Hash::from_bytes([0xff; kaspa_hashes::HASH_SIZE]);
        let mut start_hash = request.start_hash;
        if let Some(start) = start_hash
            && start == LEGACY_VIRTUAL
        {
            start_hash = None;
        }

        Ok(EstimateNetworkHashesPerSecondResponse::new(
            self.consensus_manager
                .consensus()
                .session()
                .await
                .async_estimate_network_hashes_per_second(start_hash, request.window_size as usize)
                .await?,
        ))
    }

    async fn add_peer_call(&self, _connection: Option<&DynRpcConnection>, request: AddPeerRequest) -> RpcResult<AddPeerResponse> {
        if !self.config.unsafe_rpc {
            warn!("AddPeer RPC command called while node in safe RPC mode -- ignoring.");
            return Err(RpcError::UnavailableInSafeMode);
        }
        let peer_address = request.peer_address.normalize(self.config.net.default_p2p_port());
        if self.config.pq_chain_id.is_some() && !peer_address.ip.is_loopback() {
            return Err(RpcError::General("PQ development profile only permits explicit loopback peers".into()));
        }
        if let Some(connection_manager) = self.flow_context.connection_manager() {
            connection_manager.add_connection_request(peer_address.into(), request.is_permanent).await;
        } else {
            return Err(RpcError::NoConnectionManager);
        }
        Ok(AddPeerResponse {})
    }

    async fn get_peer_addresses_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        _: GetPeerAddressesRequest,
    ) -> RpcResult<GetPeerAddressesResponse> {
        let address_manager = self.flow_context.address_manager.lock();
        Ok(GetPeerAddressesResponse::new(address_manager.get_all_addresses(), address_manager.get_all_banned_addresses()))
    }

    async fn ban_call(&self, _connection: Option<&DynRpcConnection>, request: BanRequest) -> RpcResult<BanResponse> {
        if !self.config.unsafe_rpc {
            warn!("Ban RPC command called while node in safe RPC mode -- ignoring.");
            return Err(RpcError::UnavailableInSafeMode);
        }
        if let Some(connection_manager) = self.flow_context.connection_manager() {
            let ip = request.ip.into();
            if connection_manager.ip_has_permanent_connection(ip).await {
                return Err(RpcError::IpHasPermanentConnection(request.ip));
            }
            connection_manager.ban(ip).await;
        } else {
            return Err(RpcError::NoConnectionManager);
        }
        Ok(BanResponse {})
    }

    async fn unban_call(&self, _connection: Option<&DynRpcConnection>, request: UnbanRequest) -> RpcResult<UnbanResponse> {
        if !self.config.unsafe_rpc {
            warn!("Unban RPC command called while node in safe RPC mode -- ignoring.");
            return Err(RpcError::UnavailableInSafeMode);
        }
        let mut address_manager = self.flow_context.address_manager.lock();
        if address_manager.is_banned(request.ip) {
            address_manager.unban(request.ip)
        } else {
            return Err(RpcError::IpIsNotBanned(request.ip));
        }
        Ok(UnbanResponse {})
    }

    async fn get_connected_peer_info_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        _: GetConnectedPeerInfoRequest,
    ) -> RpcResult<GetConnectedPeerInfoResponse> {
        let peers = self.flow_context.hub().active_peers();
        let peer_info = self.protocol_converter.get_peers_info(&peers);
        Ok(GetConnectedPeerInfoResponse::new(peer_info))
    }

    async fn shutdown_call(&self, _connection: Option<&DynRpcConnection>, _: ShutdownRequest) -> RpcResult<ShutdownResponse> {
        if !self.config.unsafe_rpc {
            warn!("Shutdown RPC command called while node in safe RPC mode -- ignoring.");
            return Err(RpcError::UnavailableInSafeMode);
        }
        warn!("Shutdown RPC command was called, shutting down in 1 second...");

        // Signal the shutdown request
        self.core_shutdown_request.trigger.trigger();

        // Wait for a second before shutting down,
        // giving time for the response to be sent to the caller.
        let core = self.core.clone();
        tokio::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_secs(1)).await;
            core.shutdown();
        });

        Ok(ShutdownResponse {})
    }

    async fn resolve_finality_conflict_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        _request: ResolveFinalityConflictRequest,
    ) -> RpcResult<ResolveFinalityConflictResponse> {
        // TODO(Relaxed): implement this functionality
        // When implementing, make sure to consider transitional IBD state
        if !self.config.unsafe_rpc {
            warn!("ResolveFinalityConflict RPC command called while node in safe RPC mode -- ignoring.");
            return Err(RpcError::UnavailableInSafeMode);
        }
        Err(RpcError::NotImplemented)
    }

    async fn get_connections_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        req: GetConnectionsRequest,
    ) -> RpcResult<GetConnectionsResponse> {
        let clients = (self.wrpc_borsh_counters.active_connections.load(Ordering::Relaxed)
            + self.wrpc_json_counters.active_connections.load(Ordering::Relaxed)) as u32;
        let peers = self.flow_context.hub().active_peers_len() as u16;

        let profile_data = req.include_profile_data.then(|| {
            let CountersSnapshot { resident_set_size: memory_usage, cpu_usage, .. } = self.perf_monitor.snapshot();

            ConnectionsProfileData { cpu_usage: cpu_usage as f32, memory_usage }
        });

        Ok(GetConnectionsResponse { clients, peers, profile_data })
    }

    async fn get_metrics_call(&self, _connection: Option<&DynRpcConnection>, req: GetMetricsRequest) -> RpcResult<GetMetricsResponse> {
        let CountersSnapshot {
            resident_set_size,
            virtual_memory_size,
            core_num,
            cpu_usage,
            fd_num,
            disk_io_read_bytes,
            disk_io_write_bytes,
            disk_io_read_per_sec,
            disk_io_write_per_sec,
        } = self.perf_monitor.snapshot();

        let process_metrics = req.process_metrics.then_some(ProcessMetrics {
            resident_set_size,
            virtual_memory_size,
            core_num: core_num as u32,
            cpu_usage: cpu_usage as f32,
            fd_num: fd_num as u32,
            disk_io_read_bytes,
            disk_io_write_bytes,
            disk_io_read_per_sec: disk_io_read_per_sec as f32,
            disk_io_write_per_sec: disk_io_write_per_sec as f32,
        });

        let connection_metrics = req.connection_metrics.then(|| ConnectionMetrics {
            borsh_live_connections: self.wrpc_borsh_counters.active_connections.load(Ordering::Relaxed) as u32,
            borsh_connection_attempts: self.wrpc_borsh_counters.total_connections.load(Ordering::Relaxed) as u64,
            borsh_handshake_failures: self.wrpc_borsh_counters.handshake_failures.load(Ordering::Relaxed) as u64,
            json_live_connections: self.wrpc_json_counters.active_connections.load(Ordering::Relaxed) as u32,
            json_connection_attempts: self.wrpc_json_counters.total_connections.load(Ordering::Relaxed) as u64,
            json_handshake_failures: self.wrpc_json_counters.handshake_failures.load(Ordering::Relaxed) as u64,

            active_peers: self.flow_context.hub().active_peers_len() as u32,
        });

        let bandwidth_metrics = req.bandwidth_metrics.then(|| BandwidthMetrics {
            borsh_bytes_tx: self.wrpc_borsh_counters.tx_bytes.load(Ordering::Relaxed) as u64,
            borsh_bytes_rx: self.wrpc_borsh_counters.rx_bytes.load(Ordering::Relaxed) as u64,
            json_bytes_tx: self.wrpc_json_counters.tx_bytes.load(Ordering::Relaxed) as u64,
            json_bytes_rx: self.wrpc_json_counters.rx_bytes.load(Ordering::Relaxed) as u64,
            p2p_bytes_tx: self.p2p_tower_counters.bytes_tx.load(Ordering::Relaxed) as u64,
            p2p_bytes_rx: self.p2p_tower_counters.bytes_rx.load(Ordering::Relaxed) as u64,
            grpc_bytes_tx: self.grpc_tower_counters.bytes_tx.load(Ordering::Relaxed) as u64,
            grpc_bytes_rx: self.grpc_tower_counters.bytes_rx.load(Ordering::Relaxed) as u64,
        });

        let consensus_metrics = if req.consensus_metrics {
            let consensus_stats = self.consensus_manager.consensus().unguarded_session().async_get_stats().await;
            let processing_counters = self.processing_counters.snapshot();

            Some(ConsensusMetrics {
                node_blocks_submitted_count: processing_counters.blocks_submitted,
                node_headers_processed_count: processing_counters.header_counts,
                node_dependencies_processed_count: processing_counters.dep_counts,
                node_bodies_processed_count: processing_counters.body_counts,
                node_transactions_processed_count: processing_counters.txs_counts,
                node_chain_blocks_processed_count: processing_counters.chain_block_counts,
                node_mass_processed_count: processing_counters.mass_counts,
                // ---
                node_database_blocks_count: consensus_stats.block_counts.block_count,
                node_database_headers_count: consensus_stats.block_counts.header_count,
                // ---
                network_mempool_size: self.mining_manager.transaction_count_sample(TransactionQuery::TransactionsOnly),
                network_tip_hashes_count: consensus_stats.num_tips.try_into().unwrap_or(u32::MAX),
                network_difficulty: self.consensus_converter.get_difficulty_ratio(consensus_stats.virtual_stats.bits),
                network_past_median_time: consensus_stats.virtual_stats.past_median_time,
                network_virtual_parent_hashes_count: consensus_stats.virtual_stats.num_parents,
                network_virtual_daa_score: consensus_stats.virtual_stats.daa_score,
            })
        } else {
            None
        };

        let storage_metrics = req.storage_metrics.then_some(StorageMetrics { storage_size_bytes: 0 });

        let custom_metrics: Option<HashMap<String, CustomMetricValue>> = None;

        let server_time = unix_now();

        let response = GetMetricsResponse {
            server_time,
            process_metrics,
            connection_metrics,
            bandwidth_metrics,
            consensus_metrics,
            storage_metrics,
            custom_metrics,
        };

        Ok(response)
    }

    async fn get_system_info_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        _request: GetSystemInfoRequest,
    ) -> RpcResult<GetSystemInfoResponse> {
        let response = GetSystemInfoResponse {
            version: self.system_info.version.clone(),
            system_id: self.system_info.system_id.clone(),
            git_hash: self.system_info.git_short_hash.clone(),
            cpu_physical_cores: self.system_info.cpu_physical_cores,
            total_memory: self.system_info.total_memory,
            fd_limit: self.system_info.fd_limit,
            proxy_socket_limit_per_cpu_core: self.system_info.proxy_socket_limit_per_cpu_core,
        };

        Ok(response)
    }

    async fn get_server_info_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        _request: GetServerInfoRequest,
    ) -> RpcResult<GetServerInfoResponse> {
        let session = self.consensus_manager.consensus().unguarded_session();
        let sink_daa_score_timestamp = session.async_get_sink_daa_score_timestamp().await;
        // A recent accepted header does not establish a materialized monetary state.
        // Match GetSyncStatus throughout proof application and interrupted UTXO import.
        let is_synced = self.mining_rule_engine.is_sink_recent_and_connected(sink_daa_score_timestamp)
            && !session.async_is_consensus_in_transitional_ibd_state().await;
        let virtual_daa_score = session.get_virtual_daa_score();
        let params = &self.config.params;
        let pq_payment_version =
            params.validate_pq_profile().map_err(|err| RpcError::General(err.into()))?.map(|p| p.admission_version());
        let pq_profile = pq_payment_version.is_some();
        let provider = { self.delegation_provider.lock().unwrap_or_else(|e| e.into_inner()).clone() };
        let has_mldsa_master = if pq_profile {
            false
        } else if let Some(provider) = provider {
            // If provider errors, fall back to anchor memory set
            provider.has_masters().await.unwrap_or_else(|_| !self.mldsa_anchors.lock().unwrap_or_else(|e| e.into_inner()).is_empty())
        } else {
            !self.mldsa_anchors.lock().unwrap_or_else(|e| e.into_inner()).is_empty()
        };
        let (mut mldsa_master_enabled, mldsa_master_activation_daa, invalid_activation) =
            if pq_profile { (false, None, false) } else { compute_mldsa_master_status(params, virtual_daa_score) };

        let has_stealth_support = !pq_profile;

        if invalid_activation {
            static MLDSA_ACTIVATION_GUARD: OnceCell<()> = OnceCell::new();
            if let Some(activation_daa) = mldsa_master_activation_daa {
                let merge_depth = params.merge_depth();
                let bps = params.bps_history().get(virtual_daa_score); // blocks per second
                let daa_per_day = bps.saturating_mul(86_400);
                let buffer = std::cmp::max(merge_depth.saturating_mul(3), daa_per_day);

                MLDSA_ACTIVATION_GUARD.get_or_init(|| {
                    error!(
                        "mldsa_master_activation={} is invalid for the current DAA {}: a future value with a buffer >= {} is required. The master network flag will be disabled.",
                        activation_daa, virtual_daa_score, buffer
                    );
                });
            }
        }

        if invalid_activation {
            mldsa_master_enabled = false;
        }

        if mldsa_master_enabled && !has_stealth_support {
            warn!("mldsa_master_enabled=true while stealth support is disabled; configuration is inconsistent");
        }

        Ok(GetServerInfoResponse {
            rpc_api_version: RPC_API_VERSION,
            rpc_api_revision: RPC_API_REVISION,
            server_version: version().to_string(),
            network_id: self.config.net,
            has_utxo_index: self.config.utxoindex,
            is_synced,
            virtual_daa_score,
            has_stealth_support,
            has_mldsa_master,
            mldsa_master_enabled,
            mldsa_master_activation_daa,
            pq_chain_id: params.pq_chain_id.map(RpcHash::from_bytes),
            genesis_hash: Some(params.genesis.hash),
            pq_payment_version,
        })
    }

    async fn register_mldsa_anchor_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: RegisterMldsaAnchorRequest,
    ) -> RpcResult<RegisterMldsaAnchorResponse> {
        if !self.config.unsafe_rpc {
            warn!("register_mldsa_anchor called while node in safe RPC mode -- ignoring.");
            return Err(RpcError::UnavailableInSafeMode);
        }

        // Basic input validation: anchor must be exactly 32 bytes (Guaranteed by type)
        // Idempotent insert into in-memory set.
        let RegisterMldsaAnchorRequest { anchor, metadata } = request;
        let anchor_key = anchor;
        if let Some(ref meta) = metadata
            && meta.len() > MAX_MLDSA_METADATA_LEN
        {
            return Err(RpcError::General(format!("metadata is too long (max {MAX_MLDSA_METADATA_LEN} bytes)")));
        }
        let anchor_hex = anchor.as_slice().to_hex();
        let mut anchors = self.mldsa_anchors.lock().unwrap_or_else(|e| e.into_inner());
        if anchors.len() >= MAX_MLDSA_ANCHORS && !anchors.contains_key(&anchor) {
            warn!("register_mldsa_anchor rejected: anchor store is full ({} entries)", MAX_MLDSA_ANCHORS);
            return Err(RpcError::General("anchor registry capacity exceeded".to_string()));
        }
        let accepted = match (anchors.entry(anchor), metadata) {
            (Entry::Vacant(entry), meta) => {
                entry.insert(AnchorInfo { metadata: meta, _registered_at: unix_now() });
                true
            }
            (Entry::Occupied(mut entry), meta) => {
                if entry.get().metadata.is_none() {
                    entry.get_mut().metadata = meta;
                }
                false
            }
        };
        if accepted {
            info!("mldsa_anchor registered: {}", anchor_hex);
        } else {
            info!("mldsa_anchor already registered: {}", anchor_hex);
        }
        let _ = self.mldsa_anchor_keys.lock().unwrap_or_else(|e| e.into_inner()).insert(anchor_key);
        Ok(RegisterMldsaAnchorResponse { accepted })
    }

    async fn list_mldsa_delegations_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: ListMldsaDelegationsRequest,
    ) -> RpcResult<ListMldsaDelegationsResponse> {
        if !self.config.unsafe_rpc {
            warn!("list_mldsa_delegations called while node in safe RPC mode -- ignoring.");
            return Err(RpcError::UnavailableInSafeMode);
        }
        let provider = { self.delegation_provider.lock().unwrap_or_else(|e| e.into_inner()).clone() };
        if let Some(provider) = provider {
            let delegations = provider.list_by_anchor(request.anchor).await?;
            return Ok(ListMldsaDelegationsResponse { delegations });
        }

        let anchors = self.mldsa_anchors.lock().unwrap_or_else(|e| e.into_inner());
        if !anchors.contains_key(&request.anchor) {
            return Ok(ListMldsaDelegationsResponse { delegations: vec![] });
        }
        // Iteration 4 scope: no delegation indexing in RPC, return empty list for known anchors.
        Ok(ListMldsaDelegationsResponse { delegations: vec![] })
    }

    async fn get_sync_status_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        _request: GetSyncStatusRequest,
    ) -> RpcResult<GetSyncStatusResponse> {
        let session = self.consensus_manager.consensus().unguarded_session();

        let sink_daa_score_timestamp = session.async_get_sink_daa_score_timestamp().await;
        let is_synced = self.mining_rule_engine.is_sink_recent_and_connected(sink_daa_score_timestamp)
            && !session.async_is_consensus_in_transitional_ibd_state().await;
        Ok(GetSyncStatusResponse { is_synced })
    }

    async fn get_virtual_chain_from_block_v2_call(
        &self,
        _connection: Option<&DynRpcConnection>,
        request: GetVirtualChainFromBlockV2Request,
    ) -> RpcResult<GetVirtualChainFromBlockV2Response> {
        let session = self.consensus_manager.consensus().session().await;
        // Accepted transaction bodies may be unavailable while IBD is transitional.
        ensure_v2_acceptance_data_available(session.async_is_consensus_in_transitional_ibd_state().await)?;
        // sets to full by default
        let data_verbosity_level = request.data_verbosity_level.or(Some(RpcDataVerbosityLevel::Full));
        let verbosity: RpcAcceptanceDataVerbosity = data_verbosity_level.map(RpcAcceptanceDataVerbosity::from).unwrap_or_default();
        let batch_size = (self.config.mergeset_size_limit() * 10) as usize;

        let mut chain_path = session.async_get_virtual_chain_from_block(request.start_hash, Some(batch_size)).await?;

        // if min confirmation count is present, strip chain head if needed
        // so the new head has at least min_confirmation_count confirmations
        if let Some(min_confirmation_count) = request.min_confirmation_count
            && min_confirmation_count > 0
        {
            let sink_blue_score = session.async_get_sink_blue_score().await;

            while !chain_path.added.is_empty() {
                let vc_last_accepted_block_hash = chain_path.added.last().unwrap();
                let vc_last_accepted_block = session.async_get_block(*vc_last_accepted_block_hash).await?;

                let distance = sink_blue_score.saturating_sub(vc_last_accepted_block.header.blue_score);

                if distance > min_confirmation_count {
                    break;
                }

                chain_path.added.pop();
            }
        }

        let chain_blocks_accepted_transactions = self
            .consensus_converter
            .get_chain_blocks_accepted_transactions(&session, &verbosity, &chain_path, Some(batch_size))
            .await?;

        chain_path.added.truncate(chain_blocks_accepted_transactions.len());

        Ok(GetVirtualChainFromBlockV2Response {
            removed_chain_block_hashes: chain_path.removed.into(),
            added_chain_block_hashes: chain_path.added.into(),
            chain_block_accepted_transactions: chain_blocks_accepted_transactions.into(),
        })
    }

    // ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
    // Notification API

    /// Register a new listener and returns an id identifying it.
    fn register_new_listener(&self, connection: ChannelConnection) -> ListenerId {
        self.notifier.register_new_listener(connection, ListenerLifespan::Dynamic)
    }

    /// Unregister an existing listener.
    ///
    /// Stop all notifications for this listener, unregister the id and its associated connection.
    async fn unregister_listener(&self, id: ListenerId) -> RpcResult<()> {
        self.notifier.unregister_listener(id)?;
        Ok(())
    }

    fn validate_subscription(&self, scope: &Scope) -> RpcResult<()> {
        validate_subscription_start(scope, self.config.unsafe_rpc)
    }

    /// Start sending notifications of some type to a listener.
    async fn start_notify(&self, id: ListenerId, scope: Scope) -> RpcResult<()> {
        self.validate_subscription_start(&scope)?;
        self.notifier.clone().start_notify(id, scope).await?;
        Ok(())
    }

    /// Stop sending notifications of some type to a listener.
    async fn stop_notify(&self, id: ListenerId, scope: Scope) -> RpcResult<()> {
        self.notifier.clone().stop_notify(id, scope).await?;
        Ok(())
    }
}

/// Apply the node policy to an original client scope, before notifier aggregation.
pub fn validate_subscription_start(scope: &Scope, unsafe_rpc: bool) -> RpcResult<()> {
    match scope {
        Scope::UtxosChanged(utxos_changed_scope)
            if utxos_changed_scope.addresses.iter().any(|a| a.version == kaspa_addresses::Version::Stealth) =>
        {
            Err(RpcError::General(
                "Stealth addresses are not supported in UtxosChanged subscriptions; use StealthUtxosChanged instead".to_string(),
            ))
        }
        Scope::UtxosChanged(utxos_changed_scope) if !unsafe_rpc && utxos_changed_scope.addresses.is_empty() => {
            // The subscription to blanket UtxosChanged notifications is restricted to unsafe mode only
            // since the notifications yielded are highly resource intensive.
            //
            // Please note that unsubscribing to blanket UtxosChanged is always allowed and cancels
            // the whole subscription no matter if blanket or targeting specified addresses.

            warn!("RPC subscription to blanket UtxosChanged called while node in safe RPC mode -- ignoring.");
            Err(RpcError::UnavailableInSafeMode)
        }
        Scope::StealthUtxosChanged(_) if !unsafe_rpc => {
            // Stealth subscriptions leak view tags/anchors for every stealth UTXO.
            warn!("RPC subscription to StealthUtxosChanged called while node in safe RPC mode -- ignoring.");
            Err(RpcError::UnavailableInSafeMode)
        }
        _ => Ok(()),
    }
}

#[cfg(test)]
mod subscription_policy_tests {
    use super::*;
    use kaspa_addresses::{Address, Prefix, Version};
    use kaspa_notify::scope::{StealthUtxosChangedScope, UtxosChangedScope};

    #[test]
    fn subscription_start_respects_rpc_mode() {
        let blanket = UtxosChangedScope::default().into();
        let dedicated_stealth = StealthUtxosChangedScope::new(vec![16]).into();
        let addressed = UtxosChangedScope::new(vec![Address::new(Prefix::Mainnet, Version::PubKey, &[0; 32])]).into();
        let stealth_address = UtxosChangedScope::new(vec![Address::new(Prefix::StealthMainnet, Version::Stealth, &[0; 64])]).into();

        for scope in [&blanket, &dedicated_stealth] {
            assert!(matches!(validate_subscription_start(scope, false), Err(RpcError::UnavailableInSafeMode)));
            assert!(validate_subscription_start(scope, true).is_ok());
        }

        for unsafe_rpc in [false, true] {
            assert!(validate_subscription_start(&addressed, unsafe_rpc).is_ok());
            assert!(matches!(validate_subscription_start(&stealth_address, unsafe_rpc), Err(RpcError::General(_))));
        }
    }
}

// It might be necessary to opt this out in the context of wasm32

impl AsyncService for RpcCoreService {
    fn ident(self: Arc<Self>) -> &'static str {
        Self::IDENT
    }

    fn start(self: Arc<Self>) -> AsyncServiceFuture {
        trace!("{} starting", Self::IDENT);
        let service = self.clone();

        // Prepare a shutdown signal receiver
        let shutdown_signal = self.shutdown.listener.clone();

        // Launch the service and wait for a shutdown signal
        Box::pin(async move {
            service.clone().start_impl();
            shutdown_signal.await;
            match service.join().await {
                Ok(_) => Ok(()),
                Err(err) => {
                    warn!("Error while stopping {}: {}", Self::IDENT, err);
                    Err(AsyncServiceError::Service(err.to_string()))
                }
            }
        })
    }

    fn signal_exit(self: Arc<Self>) {
        trace!("sending an exit signal to {}", Self::IDENT);
        self.shutdown.trigger.trigger();
    }

    fn stop(self: Arc<Self>) -> AsyncServiceFuture {
        Box::pin(async move {
            trace!("{} stopped", Self::IDENT);
            Ok(())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kaspa_consensus_core::config::params::{DEVNET_PARAMS, ForkActivation};

    #[test]
    fn subscription_policy_preserves_address_filters_and_safe_mode_restrictions() {
        use kaspa_addresses::{Address, Prefix, Version};
        use kaspa_notify::scope::{BlockAddedScope, StealthUtxosChangedScope, UtxosChangedScope};

        let selected = UtxosChangedScope::new(vec![Address::new(Prefix::Mainnet, Version::PubKey, &[0; 32])]).into();
        let blanket = UtxosChangedScope::default().into();
        let stealth = StealthUtxosChangedScope::default().into();
        let invalid = UtxosChangedScope::new(vec![Address::new(Prefix::StealthMainnet, Version::Stealth, &[0; 64])]).into();

        for unsafe_rpc in [false, true] {
            assert!(validate_subscription_start(&selected, unsafe_rpc).is_ok());
            assert!(validate_subscription_start(&BlockAddedScope::default().into(), unsafe_rpc).is_ok());
            assert!(matches!(validate_subscription_start(&invalid, unsafe_rpc), Err(RpcError::General(_))));
        }
        for scope in [blanket, stealth] {
            assert!(matches!(validate_subscription_start(&scope, false), Err(RpcError::UnavailableInSafeMode)));
            assert!(validate_subscription_start(&scope, true).is_ok());
        }
    }

    #[test]
    fn index_query_failure_is_not_a_successful_empty_view() {
        let utxos = index_query_result::<UtxoSetByScriptPublicKey, _>(Err("injected index read failure"));
        assert!(matches!(utxos, Err(RpcError::General(message)) if message.contains("injected index read failure")));
        let balances = index_query_result::<BalanceByScriptPublicKey, _>(Err("injected index read failure"));
        assert!(matches!(balances, Err(RpcError::General(message)) if message.contains("injected index read failure")));

        // An actual successful empty index result remains a legitimate empty view.
        let utxos = index_query_result(Ok::<_, &str>(UtxoSetByScriptPublicKey::new())).unwrap();
        let balances = index_query_result(Ok::<_, &str>(BalanceByScriptPublicKey::new())).unwrap();
        assert!(utxos.is_empty());
        assert!(balances.is_empty());
    }

    #[test]
    fn virtual_chain_v2_rejects_transitional_ibd_without_changing_synced_behavior() {
        assert!(ensure_v2_acceptance_data_available(false).is_ok());
        assert!(matches!(ensure_v2_acceptance_data_available(true), Err(RpcError::ConsensusInTransitionalIbdState)));
    }

    #[test]
    fn anchor_hint_cache_roundtrip() {
        let cache = StealthAnchorHintCache::new();
        let txid = RpcTransactionId::default();
        cache.insert(txid, 42, [0xde, 0xad, 0xbe, 0xef]);
        assert_eq!(cache.get(&RpcTransactionId::default(), 42), Some("efbeadde".to_string()));
        assert!(cache.get(&RpcTransactionId::default(), 0).is_none());
    }

    #[test]
    fn guardrail_disables_past_activation() {
        let mut params = DEVNET_PARAMS;
        params.mldsa_master_activation = ForkActivation::new(20);
        let (enabled, activation, invalid) = compute_mldsa_master_status(&params, 10);
        assert!(invalid);
        assert!(!enabled);
        assert_eq!(activation, Some(20));
    }

    #[test]
    fn guardrail_allows_buffered_future_activation() {
        let mut params = DEVNET_PARAMS;
        // Buffer = max(merge_depth * 3, daa_per_day) where daa_per_day = bps * 86_400
        // For devnet post-crescendo: bps = 10, so buffer ≈ 864_000
        // activation_daa must be > virtual_daa_score + buffer
        params.mldsa_master_activation = ForkActivation::new(1_000_000);
        let (enabled, activation, invalid) = compute_mldsa_master_status(&params, 10);
        assert!(!invalid);
        assert!(!enabled);
        assert_eq!(activation, Some(1_000_000));
    }

    #[test]
    fn guardrail_respects_always_and_never() {
        let mut params = DEVNET_PARAMS;
        params.mldsa_master_activation = ForkActivation::always();
        let (enabled, activation, invalid) = compute_mldsa_master_status(&params, 0);
        assert!(enabled);
        assert!(!invalid);
        assert_eq!(activation, Some(0));

        params.mldsa_master_activation = ForkActivation::never();
        let (enabled2, activation2, invalid2) = compute_mldsa_master_status(&params, 0);
        assert!(!enabled2);
        assert!(!invalid2);
        assert_eq!(activation2, None);
    }
}
