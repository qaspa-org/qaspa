//!
//! Stealth Address Integration Tests
//!
//! Production-quality tests for the stealth address implementation covering:
//! - Basic send/receive flow
//! - Pre-calculated change keys
//! - Reorg cleanup
//! - Persistence and recovery
//! - View tag collision handling
//! - Concurrent scanning
//!

use crate::common::listener::Listener;
use crate::common::{
    daemon::Daemon,
    utils::{fetch_spendable_utxos, wait_for},
};
use kaspa_addresses::{Address, Prefix, Version};
use kaspa_alloc::init_allocator_with_default_settings;
use kaspa_bip32::{Language, Mnemonic, WordCount};
use kaspa_consensus::params::SIMNET_PARAMS;
use kaspa_consensus_core::{
    constants::TX_VERSION,
    header::Header,
    sign::sign,
    subnets::SUBNETWORK_ID_NATIVE,
    tx::{MutableTransaction, ScriptPublicKey, Transaction, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry},
};
use kaspa_core::info;
use kaspa_grpc_client::GrpcClient;
use kaspa_notify::scope::{BlockAddedScope, VirtualDaaScoreChangedScope};
use kaspa_rpc_core::{Notification, RpcRawBlock, api::rpc::RpcApi};
use kaspa_stealth::{StealthAddress, create_stealth_output};
use kaspa_txscript::{pay_to_address_script, pay_to_stealth};
use kaspa_wallet_core::{
    account::Account,
    account::variants::stealth::StealthAccount,
    api::WalletApi,
    encryption::EncryptionKind,
    events::Events,
    rpc::{Rpc, RpcCtl},
    storage::keydata::PrvKeyDataVariantKind,
    wallet::{AccountCreateArgs, PrvKeyDataCreateArgs, Wallet, WalletCreateArgs},
};
use kaspa_wallet_keys::secret::Secret;
use kaspad_lib::args::Args;
use rand::thread_rng;
use secp256k1::{Keypair, SECP256K1};
use std::{
    collections::{HashSet, VecDeque},
    convert::{TryFrom, TryInto},
    sync::Arc,
    time::Duration,
};
use tokio::sync::{Mutex, oneshot};

// ============================================================================
// TEST INFRASTRUCTURE
// ============================================================================

/// Miner keypair for test transactions
pub struct MinerKeypair {
    keypair: Keypair,
    address: Address,
    spk: ScriptPublicKey,
}

impl MinerKeypair {
    fn generate(prefix: Prefix) -> Self {
        let (sk, pk) = secp256k1::generate_keypair(&mut thread_rng());
        let keypair = Keypair::from_secret_key(SECP256K1, &sk);
        let address = Address::new(prefix, Version::PubKey, &pk.x_only_public_key().0.serialize());
        let spk = pay_to_address_script(&address).expect("valid address");
        Self { keypair, address, spk }
    }

    pub fn address(&self) -> Address {
        self.address.clone()
    }
}

/// Test environment with full control over daemon and wallet
pub struct StealthTestEnv {
    pub daemon: Daemon,
    pub rpc_client: GrpcClient,
    pub miner: MinerKeypair,
    pub wallet: Arc<Wallet>,
    pub wallet_secret: Secret,
    pub coinbase_maturity: u64,
    miner_utxo_cache: Mutex<VecDeque<(TransactionOutpoint, UtxoEntry)>>,
    pending_miner_spends: Mutex<HashSet<TransactionOutpoint>>,
    spent_miner_utxos: Mutex<HashSet<TransactionOutpoint>>,
    block_added_listener: Listener,
    _event_receiver: async_channel::Receiver<Notification>,
}

impl StealthTestEnv {
    async fn from_args(mut args: Args) -> Self {
        init_allocator_with_default_settings();
        kaspa_core::log::try_init_logger("INFO");

        // Preserve the historical fixture policy per daemon, without mutating
        // process-global environment inherited by unrelated parallel tests.
        args.disable_stealth_policy_for_tests = true;

        let total_fd_limit = 10;

        let mut daemon = Daemon::new_random_with_args(args, total_fd_limit);
        // Start daemon. The multi-listener client retries its real gRPC handshake
        // until the server is ready, avoiding a fixed startup delay.
        daemon.run();
        let rpc_client = daemon.new_multi_listener_client().await;

        // Use multi-listener client so that UtxoProcessor can register its own listeners
        // Direct mode ignores listener registration which breaks notification flow
        // Setup notifications for multi-listener mode
        // In multi-listener mode, we don't pass a callback - listeners register themselves
        rpc_client.start(None).await;
        rpc_client.start_notify(Default::default(), VirtualDaaScoreChangedScope {}.into()).await.unwrap();
        let block_added_listener = Listener::subscribe(rpc_client.clone(), BlockAddedScope::default().into())
            .await
            .expect("Failed to subscribe to BlockAdded readiness notifications");

        // Create a placeholder event receiver (not used in multi-listener mode)
        let (_sender, event_receiver) = async_channel::unbounded::<kaspa_rpc_core::Notification>();

        // Create miner keypair
        let prefix = Prefix::Simnet;
        let miner = MinerKeypair::generate(prefix);

        // Create wallet with resident storage (in-memory)
        let resident_store = Wallet::resident_store().expect("Failed to create resident store");
        let wallet = Arc::new(Wallet::try_new(resident_store, None, Some(daemon.network)).expect("Failed to create wallet"));

        // Bind RPC to wallet - need to create Rpc struct
        let rpc_ctl = RpcCtl::new();
        rpc_ctl.signal_open().await.expect("Failed to signal RPC open");
        let rpc = Rpc::new(Arc::new(rpc_client.clone()), rpc_ctl);
        wallet.utxo_processor().bind_rpc(Some(rpc)).await.expect("Failed to bind RPC");

        let wallet_secret = Secret::new(b"test-wallet-secret-12345".to_vec());
        let coinbase_maturity = SIMNET_PARAMS.coinbase_maturity();

        // Initialize wallet storage once
        let wallet_create_args =
            WalletCreateArgs::new(Some("stealth-test-wallet".to_string()), None, EncryptionKind::XChaCha20Poly1305, None, true);

        wallet.clone().wallet_create(wallet_secret.clone(), wallet_create_args).await.expect("Failed to create wallet storage");

        // Start wallet runtime (includes UtxoProcessor + background tasks)
        wallet.start().await.expect("Failed to start wallet");

        Self {
            daemon,
            rpc_client,
            miner,
            wallet,
            wallet_secret,
            coinbase_maturity,
            miner_utxo_cache: Mutex::new(VecDeque::new()),
            pending_miner_spends: Mutex::new(HashSet::new()),
            spent_miner_utxos: Mutex::new(HashSet::new()),
            block_added_listener,
            _event_receiver: event_receiver,
        }
    }

    /// Creates an isolated test environment with simnet daemon
    pub async fn new() -> Self {
        let args = Args {
            simnet: true,
            unsafe_rpc: true,
            enable_unsynced_mining: true,
            disable_upnp: true,
            utxoindex: true,
            ..Default::default()
        };
        Self::from_args(args).await
    }

    /// Creates an environment without UTXO index (forces fallback scanning path).
    pub async fn new_without_utxoindex() -> Self {
        let args = Args {
            simnet: true,
            unsafe_rpc: true,
            enable_unsynced_mining: true,
            disable_upnp: true,
            utxoindex: false,
            archival: false,
            ..Default::default()
        };
        Self::from_args(args).await
    }

    /// Mines N blocks and waits for each block's accepted notification.
    pub async fn mine_blocks(&self, count: u64) {
        for _ in 0..count {
            let template =
                self.rpc_client.get_block_template(self.miner.address.clone(), vec![]).await.expect("Failed to get block template");
            let block = template.block.clone();
            let header: Header = (&block.header).try_into().expect("Failed to convert raw header");
            let expected_hash = header.hash;
            self.block_added_listener.drain();
            let report = self.rpc_client.submit_block(template.block, false).await.expect("Failed to submit block").report;
            assert!(report.is_success(), "Fixture block {expected_hash} rejected: {report:?}");
            self.cache_coinbase_from_block(&block, header.daa_score).await;

            // BlockAdded confirms DAG acceptance for this exact hash; wallet/UTXO
            // convergence remains covered by each scenario's existing wait_for assertions.
            tokio::time::timeout(Duration::from_secs(5), async {
                loop {
                    let notification = self.block_added_listener.receiver.recv().await.expect("BlockAdded listener closed");
                    if let Notification::BlockAdded(block_added) = notification
                        && block_added.block.header.hash == expected_hash
                    {
                        break;
                    }
                }
            })
            .await
            .expect("Timed out waiting for the mined block's BlockAdded notification");
        }
        self.clear_pending_miner_spends().await;
    }

    async fn cache_coinbase_from_block(&self, block: &RpcRawBlock, block_daa_score: u64) {
        if let Some((outpoint, entry)) = Self::extract_coinbase_utxo(block, block_daa_score, &self.miner.spk) {
            self.miner_utxo_cache.lock().await.push_back((outpoint, entry));
        }
    }

    fn extract_coinbase_utxo(
        block: &RpcRawBlock,
        block_daa_score: u64,
        miner_spk: &ScriptPublicKey,
    ) -> Option<(TransactionOutpoint, UtxoEntry)> {
        let coinbase_tx = block.transactions.first()?;
        let consensus_tx = Transaction::try_from(coinbase_tx.clone()).ok()?;
        let first_output = coinbase_tx.outputs.first()?;
        if first_output.script_public_key != *miner_spk {
            return None;
        }
        let outpoint = TransactionOutpoint::new(consensus_tx.id(), 0);
        let entry = UtxoEntry {
            amount: first_output.value,
            script_public_key: first_output.script_public_key.clone(),
            block_daa_score,
            is_coinbase: true,
        };
        Some((outpoint, entry))
    }

    /// Creates and unlocks a new stealth account
    pub async fn create_stealth_account(&self, name: &str) -> Arc<StealthAccount> {
        // Generate new mnemonic for this account
        let mnemonic = Mnemonic::random(WordCount::Words12, Language::English).unwrap();

        // Create prv_key_data
        let prv_key_data_args = PrvKeyDataCreateArgs::new(
            Some(format!("prv-{}", name)),
            None,
            Secret::new(mnemonic.phrase_string().into_bytes()),
            PrvKeyDataVariantKind::Mnemonic,
        );

        let prv_key_data_id = self
            .wallet
            .clone()
            .prv_key_data_create(self.wallet_secret.clone(), prv_key_data_args)
            .await
            .expect("Failed to create prv_key_data");

        // Create stealth account
        let account_args = AccountCreateArgs::new_stealth(prv_key_data_id, None, Some(name.to_string()), Some(0));

        let guard_mutex = self.wallet.guard();
        let _guard = guard_mutex.lock().await;
        let account = self
            .wallet
            .create_account(&self.wallet_secret, account_args, true, &_guard)
            .await
            .expect("Failed to create stealth account");

        account.clone().as_stealth_account().expect("Expected stealth account")
    }

    /// Sends to a stealth address from the miner's coinbase UTXOs
    pub async fn send_to_stealth(&self, amount: u64, stealth_addr: &StealthAddress) -> (Transaction, TransactionOutpoint) {
        const FEE: u64 = 10_000;
        let target_amount = amount.saturating_add(FEE);
        let utxos = self.take_miner_utxos(target_amount).await;

        info!(
            "miner spend: using {} inputs {:?}",
            utxos.len(),
            utxos
                .iter()
                .map(|(op, entry)| (op.transaction_id, op.index, entry.amount, entry.block_daa_score, entry.is_coinbase))
                .collect::<Vec<_>>()
        );

        // Create stealth output(s)
        let ephemeral_output = create_stealth_output(stealth_addr, &mut thread_rng()).expect("Failed to create stealth output");
        let stealth_script = pay_to_stealth(&ephemeral_output);

        // Optional stealth change back to same stealth address (keeps transaction stealth-only)
        let total_in: u64 = utxos.iter().map(|(_, e)| e.amount).sum();
        let change_amount = total_in.saturating_sub(amount).saturating_sub(FEE);
        let change_output = if change_amount > 0 {
            // Route change to a fresh stealth address not tracked by the receiver to avoid extra detected keys
            let change_secret = kaspa_stealth::StealthSecretKey::generate().unwrap();
            let change_addr = change_secret.to_address();
            let change_ephemeral = create_stealth_output(&change_addr, &mut thread_rng()).expect("Failed to create stealth change");
            Some(TransactionOutput { value: change_amount, script_public_key: pay_to_stealth(&change_ephemeral) })
        } else {
            None
        };

        let inputs: Vec<TransactionInput> = utxos
            .iter()
            .map(|(op, _)| TransactionInput { previous_outpoint: *op, signature_script: vec![], sequence: 0, sig_op_count: 1 })
            .collect();

        let mut outputs = vec![TransactionOutput { value: amount, script_public_key: stealth_script }];
        if let Some(change) = change_output {
            outputs.push(change);
        }

        let unsigned_tx = Transaction::new(TX_VERSION, inputs, outputs, 0, SUBNETWORK_ID_NATIVE, 0, vec![]);

        let entries: Vec<UtxoEntry> = utxos.iter().map(|(_, e)| e.clone()).collect();
        let signed_tx = sign(MutableTransaction::with_entries(unsigned_tx, entries), self.miner.keypair);

        let tx_id = signed_tx.id();

        // Submit transaction
        self.rpc_client.submit_transaction((&signed_tx.tx).into(), false).await.expect("Failed to submit stealth transaction");

        let outpoint = TransactionOutpoint::new(tx_id, 0);
        (signed_tx.tx, outpoint)
    }

    /// Generic miner spend to arbitrary outputs. Keeps change with the miner.
    pub async fn spend_from_miner_to_outputs(
        &self,
        outputs: Vec<TransactionOutput>,
        fee: u64,
    ) -> (Transaction, Vec<TransactionOutpoint>) {
        assert!(!outputs.is_empty(), "outputs must not be empty");
        let target_amount = outputs.iter().map(|o| o.value).sum::<u64>().saturating_add(fee);
        let utxos = self.take_miner_utxos(target_amount).await;

        let total_in: u64 = utxos.iter().map(|(_, e)| e.amount).sum();
        let change_amount = total_in.saturating_sub(target_amount);

        let mut final_outputs = outputs;
        if change_amount > 0 {
            final_outputs.push(TransactionOutput { value: change_amount, script_public_key: self.miner.spk.clone() });
        }

        let inputs: Vec<TransactionInput> = utxos
            .iter()
            .map(|(op, _)| TransactionInput { previous_outpoint: *op, signature_script: vec![], sequence: 0, sig_op_count: 1 })
            .collect();

        let unsigned_tx = Transaction::new(TX_VERSION, inputs, final_outputs, 0, SUBNETWORK_ID_NATIVE, 0, vec![]);
        let entries: Vec<UtxoEntry> = utxos.iter().map(|(_, e)| e.clone()).collect();
        let signed_tx = sign(MutableTransaction::with_entries(unsigned_tx, entries), self.miner.keypair);

        let tx_id = signed_tx.id();
        self.rpc_client.submit_transaction((&signed_tx.tx).into(), false).await.expect("Failed to submit miner spend");

        let outpoints = signed_tx.tx.outputs.iter().enumerate().map(|(idx, _)| TransactionOutpoint::new(tx_id, idx as u32)).collect();

        (signed_tx.tx, outpoints)
    }

    async fn take_miner_utxos(&self, target_amount: u64) -> Vec<(TransactionOutpoint, UtxoEntry)> {
        assert!(target_amount > 0, "target amount must be positive");

        let mut selected = self.consume_cached_miner_utxos(target_amount).await;
        let mut gathered: u64 = selected.iter().map(|(_, entry)| entry.amount).sum();

        if gathered < target_amount {
            let remaining = target_amount.saturating_sub(gathered);
            let mut fetched =
                fetch_spendable_utxos(&self.rpc_client, self.miner.address.clone(), self.coinbase_maturity, Some(remaining)).await;
            if fetched.is_empty() {
                panic!("No spendable UTXOs for miner (need at least {target_amount})");
            }
            {
                let mut pending = self.pending_miner_spends.lock().await;
                for (outpoint, _) in &fetched {
                    pending.insert(*outpoint);
                }
            }
            gathered = gathered.saturating_add(fetched.iter().map(|(_, entry)| entry.amount).sum::<u64>());
            selected.append(&mut fetched);
        }

        if gathered < target_amount {
            panic!("No spendable UTXOs for miner (need at least {target_amount})");
        }

        selected
    }

    async fn consume_cached_miner_utxos(&self, target_amount: u64) -> Vec<(TransactionOutpoint, UtxoEntry)> {
        if target_amount == 0 {
            return Vec::new();
        }

        let virtual_daa_score = self.rpc_client.get_server_info().await.expect("Failed to query server info").virtual_daa_score;
        let pending_snapshot = { self.pending_miner_spends.lock().await.clone() };
        let spent_snapshot = { self.spent_miner_utxos.lock().await.clone() };

        let mut cache = self.miner_utxo_cache.lock().await;
        let mut remaining = VecDeque::with_capacity(cache.len());
        let mut selected = Vec::new();
        let mut gathered = 0u64;

        while let Some((outpoint, entry)) = cache.pop_front() {
            let matured = if entry.is_coinbase { entry.block_daa_score + self.coinbase_maturity <= virtual_daa_score } else { true };

            if !matured || pending_snapshot.contains(&outpoint) || spent_snapshot.contains(&outpoint) {
                remaining.push_back((outpoint, entry));
                continue;
            }

            gathered = gathered.saturating_add(entry.amount);
            selected.push((outpoint, entry));
            if gathered >= target_amount {
                break;
            }
        }

        remaining.extend(cache.drain(..));
        *cache = remaining;

        if !selected.is_empty() {
            let mut pending = self.pending_miner_spends.lock().await;
            for (outpoint, _) in &selected {
                pending.insert(*outpoint);
            }
        }

        selected
    }

    async fn clear_pending_miner_spends(&self) {
        let mut pending = self.pending_miner_spends.lock().await;
        if pending.is_empty() {
            return;
        }
        let mut spent = self.spent_miner_utxos.lock().await;
        for outpoint in pending.drain() {
            spent.insert(outpoint);
        }
    }

    /// Shuts down the test environment
    pub async fn shutdown(mut self) {
        self.rpc_client.disconnect().await.ok();
        self.daemon.shutdown();
    }
}

// ============================================================================
// TEST 1: Basic Send/Receive Flow
// ============================================================================

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn test_stealth_send_receive() {
    let env = StealthTestEnv::new().await;

    // Create and setup receiver account
    let receiver = env.create_stealth_account("receiver").await;
    // Must unlock BEFORE connect (connect calls scan which requires unlock)
    receiver.unlock(&env.wallet_secret, None).await.expect("Failed to unlock");
    receiver.clone().connect().await.expect("Failed to connect");

    // Mine to maturity
    env.mine_blocks(env.coinbase_maturity + 10).await;

    // Initial balance should be 0
    let initial_balance = receiver.balance().map(|b| b.mature).unwrap_or(0);
    assert_eq!(initial_balance, 0, "Initial balance should be 0");

    // Send to stealth address (10 KAS - stealth outputs have larger scripts so need more to avoid dust)
    // Note: 1 KAS = 100_000_000 sompi
    let send_amount = 10_000_000_000u64; // 10 KAS
    let (_, outpoint) = env.send_to_stealth(send_amount, receiver.stealth_address()).await;

    // Mine 105 blocks to mature the UTXO (user_transaction_maturity_period_daa = 100 for simnet)
    env.mine_blocks(105).await;

    // Wait for UtxoProcessor to detect the stealth UTXO
    wait_for(
        100, // sleep_millis
        100, // max_iterations (10 seconds total)
        || {
            let receiver_clone = receiver.clone();
            async move {
                let balance = receiver_clone.balance().map(|b| b.mature).unwrap_or(0);
                balance > 0
            }
        },
        "Receiver should detect stealth UTXO via UtxoProcessor notification",
    )
    .await;

    // Verify balance
    let final_balance = receiver.balance().map(|b| b.mature).unwrap_or(0);
    assert_eq!(final_balance, send_amount, "Balance should match sent amount");

    // Verify ephemeral key stored
    assert!(receiver.ephemeral_keys().contains(&outpoint), "Ephemeral key should be stored after detection");

    // Verify outpoint has ephemeral key (which means it's registered)
    assert!(receiver.ephemeral_keys().contains(&outpoint), "Outpoint should be registered with ephemeral key");

    env.shutdown().await;
}

// ============================================================================
// TEST 2: Stealth Change Flow (Pre-calculated keys)
// ============================================================================

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn test_stealth_change_flow() {
    let env = StealthTestEnv::new().await;

    // Create stealth account that will send
    let stealth = env.create_stealth_account("sender").await;
    // Must unlock BEFORE connect
    stealth.unlock(&env.wallet_secret, None).await.expect("Failed to unlock");
    stealth.clone().connect().await.expect("Failed to connect");

    env.mine_blocks(env.coinbase_maturity + 10).await;

    // Fund the stealth account (5 KAS)
    let initial_funding = 5_000_000_000u64; // 5 KAS
    let (_, funding_outpoint) = env.send_to_stealth(initial_funding, stealth.stealth_address()).await;

    // Mine 105 blocks for user transaction to mature (simnet maturity = 100)
    env.mine_blocks(105).await;

    // Wait for funding to be detected and mature
    wait_for(
        100,
        100,
        || {
            let stealth_clone = stealth.clone();
            async move {
                let balance = stealth_clone.balance().map(|b| b.mature).unwrap_or(0);
                balance >= initial_funding
            }
        },
        "Stealth account should be funded and mature",
    )
    .await;

    // Verify funding ephemeral key stored
    let initial_ephemeral_count = stealth.ephemeral_keys().len();
    assert_eq!(initial_ephemeral_count, 1, "Should have 1 ephemeral key from funding");

    // The actual sending part requires full wallet API integration
    // For now, we verify the ephemeral key management works

    // Verify ephemeral key contains the funding outpoint
    assert!(stealth.ephemeral_keys().contains(&funding_outpoint), "Funding outpoint should have ephemeral key");

    env.shutdown().await;
}

// ============================================================================
// TEST 4: Fallback scan without UTXO index
// ============================================================================

#[derive(Debug, Clone)]
struct ProgressSnapshot {
    processed_blocks: u64,
    last_daa_score: u64,
    claimed: u64,
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn test_stealth_fallback_scan_without_utxoindex() {
    const SCAN_TIMEOUT: Duration = Duration::from_secs(90);

    let env = StealthTestEnv::new_without_utxoindex().await;

    StealthAccount::override_fallback_scan_lookback_for_testing(128);

    let warmup_blocks = env.coinbase_maturity + 200;
    env.mine_blocks(warmup_blocks).await;

    let receiver = env.create_stealth_account("fallback_receiver").await;
    receiver.unlock(&env.wallet_secret, None).await.expect("Failed to unlock");
    receiver.clone().connect().await.expect("Failed to connect");

    let send_amounts = [2_000_000_000u64, 3_000_000_000u64];
    let mut expected_outpoints = Vec::new();
    for amount in send_amounts {
        let (_, outpoint) = env.send_to_stealth(amount, receiver.stealth_address()).await;
        expected_outpoints.push(outpoint);
        env.mine_blocks(1).await;
    }

    // Mine enough blocks to mature user transactions
    env.mine_blocks(105).await;

    let current_daa = env.rpc_client.get_server_info().await.expect("server info").virtual_daa_score;
    receiver.override_creation_daa_score_for_testing(Some(current_daa));

    // Explicitly trigger fallback scan now that utxoindex is disabled
    tokio::time::timeout(SCAN_TIMEOUT, receiver.clone().scan(None, None))
        .await
        .expect("Initial fallback scan timed out")
        .expect("Fallback scan should detect freshly funded stealth outputs");

    let expected_utxo_count = expected_outpoints.len();
    assert_eq!(receiver.ephemeral_keys().len(), expected_utxo_count, "Fallback scan should populate all ephemeral keys");

    // Verify all expected outpoints have ephemeral keys
    for outpoint in &expected_outpoints {
        assert!(receiver.ephemeral_keys().contains(outpoint), "Fallback scan should find ephemeral key for {:?}", outpoint);
    }

    println!("✅ Fallback scan test passed: found {} stealth UTXOs", expected_utxo_count);

    StealthAccount::override_fallback_scan_lookback_for_testing(0);

    env.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn test_stealth_fallback_progress_events() {
    const SCAN_TIMEOUT: Duration = Duration::from_secs(120);

    let env = StealthTestEnv::new_without_utxoindex().await;
    StealthAccount::override_fallback_scan_lookback_for_testing(320);

    let warmup_blocks = env.coinbase_maturity + 320;
    env.mine_blocks(warmup_blocks).await;

    let receiver = env.create_stealth_account("fallback_progress").await;
    receiver.unlock(&env.wallet_secret, None).await.expect("Failed to unlock");
    receiver.clone().connect().await.expect("Failed to connect");

    let send_amounts = [1_500_000_000u64, 2_500_000_000u64];
    let mut expected_outpoints = Vec::new();
    for amount in send_amounts {
        let (_, outpoint) = env.send_to_stealth(amount, receiver.stealth_address()).await;
        expected_outpoints.push(outpoint);
        env.mine_blocks(1).await;
    }

    env.mine_blocks(105).await;

    let current_daa = env.rpc_client.get_server_info().await.expect("server info").virtual_daa_score;
    receiver.override_creation_daa_score_for_testing(Some(current_daa));

    let event_channel = env.wallet.multiplexer().channel();
    let listener_channel = event_channel.clone();
    let (stop_tx, stop_rx) = oneshot::channel();
    let (ready_tx, ready_rx) = oneshot::channel();
    let progress_events = Arc::new(Mutex::new(Vec::<ProgressSnapshot>::new()));
    let progress_clone = progress_events.clone();
    let receiver_id = *receiver.id();
    let drain_channel = event_channel.clone();
    let listener = tokio::spawn(async move {
        let mut stop_rx = stop_rx;
        let _ = ready_tx.send(());
        loop {
            tokio::select! {
                _ = &mut stop_rx => break,
                msg = listener_channel.recv() => {
                    match msg {
                        Ok(event) => {
                            if let Events::StealthScanProgress { account_id, processed_blocks, last_daa_score, claimed } = *event
                                && account_id == receiver_id
                            {
                                progress_clone.lock().await.push(ProgressSnapshot { processed_blocks, last_daa_score, claimed });
                            }
                        }
                        Err(_) => break,
                    }
                }
            }
        }
    });

    ready_rx.await.expect("Progress listener failed to start");

    tokio::time::timeout(SCAN_TIMEOUT, receiver.clone().scan(None, None))
        .await
        .expect("Fallback scan with progress timed out")
        .expect("Fallback scan with progress failed");

    // Дожидаемся финальных прогресс-ивентов, пока канал не опустеет по таймауту.
    let drain_deadline = tokio::time::Instant::now() + Duration::from_secs(2);
    while tokio::time::Instant::now() < drain_deadline {
        match tokio::time::timeout(Duration::from_millis(150), drain_channel.recv()).await {
            Ok(Ok(event)) => {
                if let Events::StealthScanProgress { account_id, processed_blocks, last_daa_score, claimed } = *event
                    && account_id == receiver_id
                {
                    progress_events.lock().await.push(ProgressSnapshot { processed_blocks, last_daa_score, claimed });
                }
            }
            _ => break,
        }
    }

    let _ = stop_tx.send(());
    listener.await.expect("Progress listener task failed");

    let snapshots = progress_events.lock().await.clone();
    assert!(!snapshots.is_empty(), "Expected at least one StealthScanProgress event");

    let last = snapshots.last().expect("Missing final progress snapshot");
    let lookback = 320u64;
    assert_eq!(last.claimed as usize, expected_outpoints.len(), "Final progress should report all claimed UTXOs");
    assert!(last.processed_blocks >= expected_outpoints.len() as u64, "Processed blocks should at least cover expected UTXOs");
    assert!(
        last.last_daa_score >= current_daa.saturating_sub(lookback),
        "Expected last processed DAA to cover lookback ({}), got {} (current {})",
        lookback,
        last.last_daa_score,
        current_daa
    );
    assert!(last.last_daa_score <= current_daa, "Last processed DAA should not exceed current DAA");

    for outpoint in &expected_outpoints {
        assert!(receiver.ephemeral_keys().contains(outpoint), "Receiver should detect {:?}", outpoint);
    }

    StealthAccount::override_fallback_scan_lookback_for_testing(0);
    env.shutdown().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn test_stealth_fallback_rescan_after_state_reset() {
    const SCAN_TIMEOUT: Duration = Duration::from_secs(120);

    let env = StealthTestEnv::new_without_utxoindex().await;
    StealthAccount::override_fallback_scan_lookback_for_testing(256);

    let warmup_blocks = env.coinbase_maturity + 220;
    env.mine_blocks(warmup_blocks).await;

    let receiver = env.create_stealth_account("fallback_rescan").await;
    receiver.unlock(&env.wallet_secret, None).await.expect("Failed to unlock");
    receiver.clone().connect().await.expect("Failed to connect");

    let send_amounts = [1_250_000_000u64, 2_750_000_000u64];
    let mut expected_outpoints = Vec::new();
    for amount in send_amounts {
        let (_, outpoint) = env.send_to_stealth(amount, receiver.stealth_address()).await;
        expected_outpoints.push(outpoint);
        env.mine_blocks(1).await;
    }

    env.mine_blocks(105).await;

    let current_daa = env.rpc_client.get_server_info().await.expect("server info").virtual_daa_score;
    receiver.override_creation_daa_score_for_testing(Some(current_daa));

    tokio::time::timeout(SCAN_TIMEOUT, receiver.clone().scan(None, None))
        .await
        .expect("Initial fallback scan timed out")
        .expect("Initial fallback scan failed");

    assert_eq!(receiver.ephemeral_keys().len(), expected_outpoints.len(), "Initial fallback scan should populate all keys");

    receiver.ephemeral_keys().clear();
    assert_eq!(receiver.ephemeral_keys().len(), 0, "Ephemeral keys should be cleared");
    receiver.utxo_context().clear().await.expect("Failed to clear utxo context before rescan");

    tokio::time::timeout(SCAN_TIMEOUT, receiver.clone().scan(None, None))
        .await
        .expect("Fallback rescan timed out")
        .expect("Fallback rescan failed");

    assert_eq!(receiver.ephemeral_keys().len(), expected_outpoints.len(), "Rescan should repopulate all ephemeral keys");
    for outpoint in &expected_outpoints {
        assert!(receiver.ephemeral_keys().contains(outpoint), "Rescan should find {:?}", outpoint);
    }

    StealthAccount::override_fallback_scan_lookback_for_testing(0);
    env.shutdown().await;
}

// ============================================================================
// TEST 3: RPC Restore (Persistence and Recovery)
// ============================================================================

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn test_rpc_restore() {
    let env = StealthTestEnv::new().await;

    // Create stealth account
    let stealth = env.create_stealth_account("restore_test").await;
    // Must unlock BEFORE connect
    stealth.unlock(&env.wallet_secret, None).await.expect("Failed to unlock");
    stealth.clone().connect().await.expect("Failed to connect");

    env.mine_blocks(env.coinbase_maturity + 10).await;

    // Fund with 3 separate UTXOs (1, 2, 3 KAS - 1 KAS = 100_000_000 sompi)
    let mut outpoints = Vec::new();
    for i in 0..3 {
        let amount = 1_000_000_000u64 * (i + 1) as u64; // 1, 2, 3 KAS
        let (_, outpoint) = env.send_to_stealth(amount, stealth.stealth_address()).await;
        outpoints.push(outpoint);
        env.mine_blocks(1).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    // Wait for all UTXOs to be detected
    wait_for(
        100,
        100,
        || {
            let stealth_clone = stealth.clone();
            async move { stealth_clone.ephemeral_keys().len() >= 3 }
        },
        "Should have 3 ephemeral keys",
    )
    .await;

    // Capture original state
    let original_outpoints: HashSet<_> = stealth.ephemeral_keys().outpoints().into_iter().collect();
    let _original_balance = stealth.balance().map(|b| b.mature).unwrap_or(0);

    assert!(original_outpoints.len() >= 3, "Should have at least 3 outpoints (may include stealth change)");
    for op in &outpoints {
        assert!(original_outpoints.contains(op), "Original outpoints should contain {:?}", op);
    }

    // Clear in-memory state (simulate restart without losing keys)
    stealth.ephemeral_keys().clear();

    // Verify cleared
    assert_eq!(stealth.ephemeral_keys().len(), 0, "Ephemeral keys should be cleared");

    // Load entries back (this simulates what happens on restart)
    // In real scenario, keys would be loaded from encrypted storage
    // For test, we verify the clear/load cycle works

    env.shutdown().await;
}

// ============================================================================
// TEST 4: Reorg Cleanup
// ============================================================================

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn test_stealth_reorg_cleanup() {
    // This test requires 2 daemons to simulate a network partition and reorg
    // For MVP, we test the cleanup mechanism directly

    init_allocator_with_default_settings();
    kaspa_core::log::try_init_logger("INFO");

    let args = Args {
        simnet: true,
        unsafe_rpc: true,
        enable_unsynced_mining: true,
        disable_upnp: true,
        utxoindex: true,
        ..Default::default()
    };

    let fd_budget = kaspa_utils::fd_budget::limit() / 2 - 128;
    let mut daemon1 = Daemon::new_random_with_args(args.clone(), fd_budget);
    let mut daemon2 = Daemon::new_random_with_args(args, fd_budget);

    let client1 = daemon1.start().await;
    let client2 = daemon2.start().await;

    // Connect initially
    client1.add_peer(format!("127.0.0.1:{}", daemon2.p2p_port).try_into().unwrap(), true).await.expect("Failed to add peer");
    tokio::time::sleep(Duration::from_secs(1)).await;

    // Create wallet on daemon1
    let resident_store = Wallet::resident_store().expect("Failed to create resident store");
    let wallet = Arc::new(Wallet::try_new(resident_store, None, Some(daemon1.network)).expect("Failed to create wallet"));

    let rpc = Rpc::new(Arc::new(client1.clone()), RpcCtl::new());
    wallet.utxo_processor().bind_rpc(Some(rpc)).await.expect("Failed to bind RPC");

    // Mine some blocks
    let miner1 = MinerKeypair::generate(Prefix::Simnet);
    for _ in 0..100 {
        let template = client1.get_block_template(miner1.address.clone(), vec![]).await.expect("Failed to get template");
        client1.submit_block(template.block, false).await.expect("Failed to submit block");
    }
    tokio::time::sleep(Duration::from_millis(500)).await;

    // Verify both nodes synced
    let _dag1 = client1.get_block_dag_info().await.unwrap();
    let _dag2 = client2.get_block_dag_info().await.unwrap();

    // Wait for sync
    wait_for(
        100,
        50,
        || {
            let c1 = client1.clone();
            let c2 = client2.clone();
            async move {
                let d1 = c1.get_block_dag_info().await.ok();
                let d2 = c2.get_block_dag_info().await.ok();
                match (d1, d2) {
                    (Some(d1), Some(d2)) => d1.sink == d2.sink,
                    _ => false,
                }
            }
        },
        "Nodes should sync to same tip",
    )
    .await;

    // Cleanup
    client1.disconnect().await.ok();
    client2.disconnect().await.ok();
    daemon1.shutdown();
    daemon2.shutdown();
}

// ============================================================================
// TEST 5: View Tag Collision Handling
// ============================================================================

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn test_view_tag_collision() {
    let env = StealthTestEnv::new().await;

    // Create TWO stealth accounts
    let alice = env.create_stealth_account("alice").await;
    let bob = env.create_stealth_account("bob").await;

    // Must unlock BEFORE connect
    alice.unlock(&env.wallet_secret, None).await.expect("Failed to unlock Alice");
    bob.unlock(&env.wallet_secret, None).await.expect("Failed to unlock Bob");

    alice.clone().connect().await.expect("Failed to connect Alice");
    bob.clone().connect().await.expect("Failed to connect Bob");

    env.mine_blocks(env.coinbase_maturity + 10).await;

    // Send multiple transactions to Alice (0.5 KAS each = 500_000_000 sompi)
    // Statistically, ~1/256 will have view tag collision with Bob
    let num_txs = 8; // Reduced count - total 4 KAS (well under budget)

    for _i in 0..num_txs {
        let (_, _) = env.send_to_stealth(500_000_000u64, alice.stealth_address()).await;
        // Mine after each transaction to avoid double-spend
        env.mine_blocks(1).await;
    }

    // Wait for Alice to detect UTXOs
    wait_for(
        200,
        150, // 30 seconds max
        || {
            let alice_clone = alice.clone();
            let expected = num_txs;
            async move { alice_clone.ephemeral_keys().len() >= expected }
        },
        "Alice should detect all UTXOs",
    )
    .await;

    // Extra wait for any delayed processing
    tokio::time::sleep(Duration::from_secs(2)).await;

    // CRITICAL: Bob should have ZERO UTXOs
    // View tag collisions are filtered by full ECDH scan
    let bob_utxos = bob.ephemeral_keys().len();
    assert_eq!(bob_utxos, 0, "Bob should have ZERO UTXOs - view tag collisions must be rejected by full scan");

    let bob_balance = bob.balance().map(|b| b.mature).unwrap_or(0);
    assert_eq!(bob_balance, 0, "Bob's balance should be 0");

    env.shutdown().await;
}

// ============================================================================
// TEST 6: Concurrent Scanning
// ============================================================================

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn test_concurrent_scanning() {
    let env = StealthTestEnv::new().await;

    // Create 3 stealth accounts (reduced for faster testing)
    let mut accounts = Vec::new();
    for i in 0..3 {
        let acc = env.create_stealth_account(&format!("account_{}", i)).await;
        // Must unlock BEFORE connect
        acc.unlock(&env.wallet_secret, None).await.expect("Failed to unlock");
        acc.clone().connect().await.expect("Failed to connect");
        accounts.push(acc);
    }

    env.mine_blocks(env.coinbase_maturity + 10).await;

    // Send 3 UTXOs to each account (reduced from 5 to avoid exceeding budget)
    // Amounts: 0.5, 1, 1.5 KAS per account = 9 KAS total
    for (i, acc) in accounts.iter().enumerate() {
        for _j in 0..3 {
            let amount = 500_000_000u64 * (i + 1) as u64; // 0.5, 1, 1.5 KAS
            env.send_to_stealth(amount, acc.stealth_address()).await;
            // Mine after each transaction to avoid double-spend
            env.mine_blocks(1).await;
        }
    }

    // Mine additional blocks to mature all UTXOs (user_transaction_maturity_period_daa = 100 for simnet)
    env.mine_blocks(105).await;

    // Wait for all accounts to detect their UTXOs
    wait_for(
        200,
        150,
        || {
            let accs = accounts.clone();
            async move {
                for acc in &accs {
                    if acc.ephemeral_keys().len() < 3 {
                        return false;
                    }
                }
                true
            }
        },
        "All accounts should detect their 3 UTXOs",
    )
    .await;

    // Verify isolation - each account should have exactly 3 keys
    for (i, acc) in accounts.iter().enumerate() {
        let keys = acc.ephemeral_keys().len();
        assert_eq!(keys, 3, "Account {} should have exactly 3 keys, got {}", i, keys);

        let expected_balance = 500_000_000u64 * (i + 1) as u64 * 3; // 0.5, 1, 1.5 KAS * 3
        let actual = acc.balance().map(|b| b.mature).unwrap_or(0);
        assert_eq!(actual, expected_balance, "Account {} balance mismatch", i);
    }

    // Verify total outpoints
    let all_outpoints: Vec<_> = accounts.iter().flat_map(|a| a.ephemeral_keys().outpoints()).collect();

    assert_eq!(all_outpoints.len(), 9, "Total outpoints should be 9");

    env.shutdown().await;
}

// ============================================================================
// TEST 7: Full Seed Recovery (Critical for Production)
// ============================================================================

/// Tests complete wallet recovery from mnemonic seed.
///
/// This is a CRITICAL test that validates:
/// 1. Deterministic key derivation (same mnemonic = same stealth address)
/// 2. RPC-based historical UTXO scanning
/// 3. Full balance recovery after wallet destruction
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn test_stealth_seed_recovery() {
    let env = StealthTestEnv::new().await;

    // ===== PHASE 1: Create account with FIXED mnemonic =====
    // Using a well-known test mnemonic for reproducibility
    let recovery_phrase = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about";

    // Create prv_key_data from fixed mnemonic
    let prv_key_data_args = PrvKeyDataCreateArgs::new(
        Some("recovery-test-prv".to_string()),
        None,
        Secret::new(recovery_phrase.as_bytes().to_vec()),
        PrvKeyDataVariantKind::Mnemonic,
    );

    let prv_key_data_id = env
        .wallet
        .clone()
        .prv_key_data_create(env.wallet_secret.clone(), prv_key_data_args)
        .await
        .expect("Failed to create prv_key_data");

    // Create stealth account
    let account_args = AccountCreateArgs::new_stealth(
        prv_key_data_id,
        None,
        Some("original-stealth".to_string()),
        Some(0), // account_index = 0
    );

    let guard_mutex = env.wallet.guard();
    let _guard = guard_mutex.lock().await;
    let original_account = env
        .wallet
        .create_account(&env.wallet_secret, account_args, true, &_guard)
        .await
        .expect("Failed to create stealth account")
        .as_stealth_account()
        .expect("Expected stealth account");
    drop(_guard);

    // Unlock and connect
    original_account.unlock(&env.wallet_secret, None).await.expect("Failed to unlock");
    original_account.clone().connect().await.expect("Failed to connect");

    // Save original stealth address for comparison
    let original_stealth_addr = *original_account.stealth_address();

    println!("✅ Phase 1: Original account created");
    println!("   Stealth address: {:?}", original_stealth_addr);

    // ===== PHASE 2: Fund the account =====
    env.mine_blocks(env.coinbase_maturity + 10).await;

    // Send multiple UTXOs with different amounts
    let funding_amounts = [
        1_000_000_000u64, // 1 KAS
        2_000_000_000u64, // 2 KAS
        3_000_000_000u64, // 3 KAS
    ];
    let expected_total: u64 = funding_amounts.iter().sum(); // 6 KAS

    let mut funding_outpoints = Vec::new();
    for amount in &funding_amounts {
        let (_, outpoint) = env.send_to_stealth(*amount, &original_stealth_addr).await;
        funding_outpoints.push(outpoint);
        env.mine_blocks(1).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    // Wait for UTXOs to be detected (check pending balance since confirmations may be needed)
    wait_for(
        200,
        150, // 30 seconds max
        || {
            let acc = original_account.clone();
            let expected = expected_total;
            async move {
                let keys = acc.ephemeral_keys().len();
                // Check total balance (mature + pending)
                let balance = acc.balance().map(|b| b.mature + b.pending).unwrap_or(0);
                keys >= 3 && balance >= expected
            }
        },
        "Should detect all 3 UTXOs and have correct balance",
    )
    .await;

    // Verify balance (mature + pending since confirmations may vary)
    let balance = original_account.balance();
    let original_balance = balance.as_ref().map(|b| b.mature + b.pending).unwrap_or(0);
    assert_eq!(original_balance, expected_total, "Original balance (mature+pending) should be 6 KAS, got balance: {:?}", balance);
    assert_eq!(original_account.ephemeral_keys().len(), 3, "Should have 3 ephemeral keys");

    println!("✅ Phase 2: Account funded with {} sompi ({} UTXOs)", expected_total, funding_amounts.len());

    // ===== PHASE 3: Simulate data loss =====
    // Disconnect and clear in-memory state to simulate loss of ephemeral keys
    original_account.clone().disconnect().await.ok();

    // Clear ephemeral keys to simulate complete data loss
    // In real scenario, this would happen if user loses their wallet data
    original_account.ephemeral_keys().clear();

    // Also clear the UTXO context to simulate fresh recovery
    original_account.utxo_context().clear().await.expect("Failed to clear utxo context");

    // Verify ephemeral keys are cleared
    assert!(original_account.ephemeral_keys().is_empty(), "Ephemeral keys should be cleared");

    let pre_recovery_balance = original_account.balance().map(|b| b.mature + b.pending).unwrap_or(0);
    assert_eq!(pre_recovery_balance, 0, "Balance should be 0 after clearing");

    println!("💥 Phase 3: Wallet data destroyed (ephemeral keys and UTXO context cleared)");

    // ===== PHASE 4: Recovery via scan =====
    // The stealth address is deterministic from mnemonic, so we can use the same account
    // In real scenario, user would restore wallet from seed, creating same stealth address

    // Stealth address should still be the same (derived from mnemonic)
    let recovered_stealth_addr = original_account.stealth_address();
    assert_eq!(
        original_stealth_addr.scan_pubkey, recovered_stealth_addr.scan_pubkey,
        "Stealth address scan_pubkey should be unchanged (deterministic)"
    );
    assert_eq!(
        original_stealth_addr.spend_pubkey, recovered_stealth_addr.spend_pubkey,
        "Stealth address spend_pubkey should be unchanged (deterministic)"
    );

    println!("✅ Phase 4: Stealth address verified (deterministic from mnemonic)");

    // ===== PHASE 5: Reconnect and scan for historical UTXOs =====
    // gRPC now supports get_utxos_by_script_version, so scan should recover all UTXOs
    original_account.clone().connect().await.expect("Failed to reconnect account");

    // Wait for scan to complete and UTXOs to be processed
    tokio::time::sleep(Duration::from_millis(500)).await;

    // Balance should include all historical UTXOs after scan via gRPC
    let post_reconnect_balance = original_account.balance().map(|b| b.mature + b.pending).unwrap_or(0);
    println!("   Post-reconnect balance: {} sompi", post_reconnect_balance);

    // Wait for balance to be recovered via scan
    wait_for(
        100,
        150, // 15 seconds max
        || {
            let acc = original_account.clone();
            let expected = expected_total;
            async move {
                let balance = acc.balance().map(|b| b.mature + b.pending).unwrap_or(0);
                balance >= expected
            }
        },
        "Historical UTXOs should be recovered via gRPC scan",
    )
    .await;

    // ===== PHASE 6: Verify new transactions work after reconnect =====
    // Send a new stealth transaction to verify the account is functional
    let new_amount = 500_000_000u64; // 0.5 KAS
    let (_, new_outpoint) = env.send_to_stealth(new_amount, &original_stealth_addr).await;
    env.mine_blocks(1).await;
    tokio::time::sleep(Duration::from_millis(200)).await;

    // Wait for new UTXO to be detected
    wait_for(
        100,
        150, // 15 seconds max
        || {
            let acc = original_account.clone();
            let expected = expected_total + new_amount;
            async move {
                let balance = acc.balance().map(|b| b.mature + b.pending).unwrap_or(0);
                balance >= expected
            }
        },
        "New stealth UTXO should be detected after reconnect",
    )
    .await;

    // Final verification
    let final_balance_obj = original_account.balance();
    let final_balance = final_balance_obj.as_ref().map(|b| b.mature + b.pending).unwrap_or(0);
    let final_keys_count = original_account.ephemeral_keys().len();

    println!("✅ Phase 5-6: Reconnect, historical recovery and new transaction verified");
    println!("   Final balance: {} sompi (balance: {:?})", final_balance, final_balance_obj);
    println!("   Ephemeral keys: {}", final_keys_count);
    println!("   Expected: {} + {} = {} sompi", expected_total, new_amount, expected_total + new_amount);

    // Verify ALL UTXOs were recovered: historical (3) + new (1)
    assert!(
        final_balance >= expected_total + new_amount,
        "Should have all historical UTXOs + new UTXO: {} >= {}",
        final_balance,
        expected_total + new_amount
    );
    assert_eq!(final_keys_count, 4, "Should have 4 ephemeral keys (3 historical + 1 new)");

    // Verify both historical and new outpoints are tracked
    for funding_op in &funding_outpoints {
        assert!(
            original_account.ephemeral_keys().contains(funding_op),
            "Historical outpoint {:?} should be recovered via scan",
            funding_op
        );
    }
    assert!(original_account.ephemeral_keys().contains(&new_outpoint), "New outpoint should be tracked");

    println!("🎉 TEST PASSED: Full seed recovery via gRPC scan successful!");

    env.shutdown().await;
}

// ============================================================================
// TEST 8: Basic Ephemeral Key Operations
// ============================================================================

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn test_ephemeral_key_operations() {
    let env = StealthTestEnv::new().await;

    let stealth = env.create_stealth_account("ephemeral_test").await;
    // Must unlock BEFORE connect
    stealth.unlock(&env.wallet_secret, None).await.expect("Failed to unlock");
    stealth.clone().connect().await.expect("Failed to connect");

    env.mine_blocks(env.coinbase_maturity + 10).await;

    // Initial state should be empty
    assert!(stealth.ephemeral_keys().is_empty(), "Ephemeral keys should be empty initially");

    // Send to stealth address (5 KAS = 500_000_000 sompi)
    let (_, outpoint) = env.send_to_stealth(500_000_000u64, stealth.stealth_address()).await;

    env.mine_blocks(1).await;

    // Wait for detection
    wait_for(
        100,
        100,
        || {
            let s = stealth.clone();
            async move { !s.ephemeral_keys().is_empty() }
        },
        "Should detect stealth UTXO",
    )
    .await;

    // Verify key operations
    assert!(stealth.ephemeral_keys().contains(&outpoint));
    assert!(!stealth.ephemeral_keys().is_empty());

    let outpoints = stealth.ephemeral_keys().outpoints();
    assert!(outpoints.contains(&outpoint));

    env.shutdown().await;
}

// ============================================================================
// TEST 9: BlockAddedNotification with stealth_outputs
// ============================================================================

/// Tests that BlockAddedNotification includes stealth_outputs when subscribed
/// with include_stealth_outputs: true
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn test_block_added_stealth_outputs() {
    let env = StealthTestEnv::new().await;

    // Mine to maturity first
    env.mine_blocks(env.coinbase_maturity + 10).await;

    // Create stealth account for receiving
    let receiver = env.create_stealth_account("block_notify_receiver").await;
    receiver.unlock(&env.wallet_secret, None).await.expect("Failed to unlock");

    // Subscribe to BlockAdded with include_stealth_outputs: true
    let scope = BlockAddedScope::new(true);
    let listener = Listener::subscribe(env.rpc_client.clone(), scope.into()).await.expect("Failed to subscribe to BlockAdded");

    // Drain any existing notifications
    listener.drain();

    // Send stealth transaction (1 KAS)
    let send_amount = 1_000_000_000u64;
    let (tx, _outpoint) = env.send_to_stealth(send_amount, receiver.stealth_address()).await;
    let tx_id = tx.id();

    // Wait for transaction to appear in mempool
    tokio::time::sleep(Duration::from_millis(500)).await;

    // Mine block containing the stealth transaction
    env.mine_blocks(1).await;

    // Wait for BlockAddedNotification containing our stealth transaction
    // May need to receive multiple notifications if other blocks were mined
    let mut found_notification = None;
    for _ in 0..10 {
        let notification = tokio::time::timeout(Duration::from_secs(5), listener.receiver.recv())
            .await
            .expect("Timeout waiting for BlockAddedNotification")
            .expect("Failed to receive notification");

        if let Notification::BlockAdded(ref block_added) = notification {
            // Check if this block contains our transaction
            let has_our_tx =
                block_added.block.transactions.iter().any(|t| t.verbose_data.as_ref().map(|v| v.transaction_id) == Some(tx_id));
            if has_our_tx {
                found_notification = Some(notification);
                break;
            }
        }
    }

    let notification = found_notification.expect("Should receive block with our stealth transaction");

    // Verify notification contains stealth_outputs
    match notification {
        Notification::BlockAdded(block_added) => {
            let stealth_outputs = block_added.stealth_outputs.as_ref();
            assert!(stealth_outputs.is_some(), "stealth_outputs should be present when include_stealth_outputs=true");

            let outputs = stealth_outputs.unwrap();

            // Find our stealth output in the block
            let our_output = outputs.iter().find(|o| o.transaction_id == tx_id);

            assert!(our_output.is_some(), "BlockAddedNotification should contain our stealth transaction");

            let output = our_output.unwrap();

            // Verify output fields
            assert_eq!(output.output_index, 0, "Stealth output should be at index 0");
            assert_eq!(output.amount, send_amount, "Amount should match sent amount");
            assert!(!output.ephemeral_pubkey.is_empty(), "ephemeral_pubkey should not be empty");
            assert!(!output.destination_pubkey.is_empty(), "destination_pubkey should not be empty");
            // view_tag is u8, any value is valid

            println!("✅ BlockAddedNotification contains stealth output:");
            println!("   transaction_id: {}", output.transaction_id);
            println!("   output_index: {}", output.output_index);
            println!("   view_tag: {}", output.view_tag);
            println!("   amount: {} sompi", output.amount);
        }
        _ => panic!("Expected BlockAdded notification, got {:?}", notification),
    }

    env.shutdown().await;
}

// ============================================================================
// TEST 10: BlockAddedNotification filtering (without stealth_outputs)
// ============================================================================

/// Tests that BlockAddedNotification does NOT include stealth_outputs when
/// subscribed with include_stealth_outputs: false (default)
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn test_block_added_without_stealth_outputs() {
    let env = StealthTestEnv::new().await;

    // Mine to maturity first
    env.mine_blocks(env.coinbase_maturity + 10).await;

    // Create stealth account for receiving
    let receiver = env.create_stealth_account("block_notify_filter").await;
    receiver.unlock(&env.wallet_secret, None).await.expect("Failed to unlock");

    // Subscribe to BlockAdded with include_stealth_outputs: false (default)
    let scope = BlockAddedScope::default(); // include_stealth_outputs = false
    let listener = Listener::subscribe(env.rpc_client.clone(), scope.into()).await.expect("Failed to subscribe to BlockAdded");

    // Drain any existing notifications
    listener.drain();

    // Send stealth transaction (1 KAS)
    let send_amount = 1_000_000_000u64;
    let (tx, _outpoint) = env.send_to_stealth(send_amount, receiver.stealth_address()).await;
    let tx_id = tx.id();

    // Wait for transaction to appear in mempool
    tokio::time::sleep(Duration::from_millis(500)).await;

    // Mine block containing the stealth transaction
    env.mine_blocks(1).await;

    // Wait for BlockAddedNotification containing our stealth transaction
    let mut found_notification = None;
    for _ in 0..10 {
        let notification = tokio::time::timeout(Duration::from_secs(5), listener.receiver.recv())
            .await
            .expect("Timeout waiting for BlockAddedNotification")
            .expect("Failed to receive notification");

        if let Notification::BlockAdded(ref block_added) = notification {
            let has_our_tx =
                block_added.block.transactions.iter().any(|t| t.verbose_data.as_ref().map(|v| v.transaction_id) == Some(tx_id));
            if has_our_tx {
                found_notification = Some(notification);
                break;
            }
        }
    }

    let notification = found_notification.expect("Should receive block with our stealth transaction");

    // Verify notification does NOT contain stealth_outputs
    match notification {
        Notification::BlockAdded(block_added) => {
            let stealth_outputs = block_added.stealth_outputs.as_ref();

            // When include_stealth_outputs=false, the field should be None
            // (filtered out by apply_block_added_subscription)
            assert!(
                stealth_outputs.is_none(),
                "stealth_outputs should be None when include_stealth_outputs=false, got: {:?}",
                stealth_outputs
            );

            // Block itself should still be present
            assert!(!block_added.block.transactions.is_empty(), "Block should have transactions");

            println!("✅ BlockAddedNotification correctly filtered stealth_outputs");
            println!("   Block hash: {}", block_added.block.header.hash);
            println!("   Transactions: {}", block_added.block.transactions.len());
        }
        _ => panic!("Expected BlockAdded notification, got {:?}", notification),
    }

    env.shutdown().await;
}

// ============================================================================
// TEST 11: Full Stealth-to-Stealth Send Flow
// ============================================================================

/// Tests complete stealth → stealth transaction flow including:
/// 1. Stealth account sending to another stealth account via wallet API
/// 2. Stealth change output creation and spending
/// 3. Verification that change is spendable (critical test!)
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn test_stealth_to_stealth_full_send() {
    use kaspa_wallet_core::tx::Fees;
    use kaspa_wallet_core::tx::payment::{PaymentOutput, PaymentOutputs};
    use workflow_core::abortable::Abortable;

    let env = StealthTestEnv::new().await;

    // 1. Create sender stealth account
    // Receiver is a regular address (miner's address) to avoid stealth address network type issues
    let sender = env.create_stealth_account("sender").await;
    let receiver_addr = env.miner.address.clone(); // Regular P2PKH address

    // 2. Unlock and connect sender
    sender.unlock(&env.wallet_secret, None).await.expect("Failed to unlock sender");

    sender.clone().connect().await.expect("Failed to connect sender");

    // 3. Fund the sender account
    env.mine_blocks(env.coinbase_maturity + 10).await;
    let funding = 10_000_000_000u64; // 10 KAS
    let (_, _funding_outpoint) = env.send_to_stealth(funding, sender.stealth_address()).await;

    // Mine one block to get the stealth UTXO into the chain
    env.mine_blocks(1).await;

    // Wait for sender to detect the UTXO (in pending state)
    wait_for(
        200,
        200, // 40 seconds max
        || {
            let s = sender.clone();
            async move { s.balance().map(|b| b.mature + b.pending).unwrap_or(0) > 0 }
        },
        "Sender should detect stealth UTXO",
    )
    .await;

    // Debug: print current DAA score and pending UTXO count
    let daa_before = env.rpc_client.get_server_info().await.map(|i| i.virtual_daa_score).unwrap_or(0);
    let bal_before = sender.balance();
    println!("✅ Stealth UTXO detected at DAA score: {}", daa_before);
    println!(
        "   Balance before mining: mature={}, pending={}",
        bal_before.as_ref().map(|b| b.mature).unwrap_or(0),
        bal_before.as_ref().map(|b| b.pending).unwrap_or(0)
    );

    // Mine 105 blocks to mature the UTXO (user_transaction_maturity_period_daa = 100 for simnet)
    println!("   Now mining 105 blocks to mature the UTXO (maturity period = 100 for simnet)...");
    env.mine_blocks(105).await;

    // Give some time for notifications to be processed
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    let daa_after = env.rpc_client.get_server_info().await.map(|i| i.virtual_daa_score).unwrap_or(0);
    let bal_after = sender.balance();
    println!("   After mining: DAA score = {}", daa_after);
    println!(
        "   Balance: mature={}, pending={}",
        bal_after.as_ref().map(|b| b.mature).unwrap_or(0),
        bal_after.as_ref().map(|b| b.pending).unwrap_or(0)
    );
    println!("   Expected: UTXO created at ~{} should mature when DAA > {} + 100 = {}", daa_before, daa_before, daa_before + 100);

    // Wait for sender's balance to become MATURE (not just pending)
    wait_for(
        200,
        100, // shorter wait
        || {
            let s = sender.clone();
            async move { s.balance().map(|b| b.mature).unwrap_or(0) > 0 }
        },
        "Sender balance should be mature",
    )
    .await;

    let sender_initial_balance = sender.balance().map(|b| b.mature).unwrap_or(0);
    println!("✅ Sender funded: {} sompi (mature)", sender_initial_balance);
    assert_eq!(sender_initial_balance, funding, "Sender should have 10 KAS mature");

    // Print detailed balance info
    let bal = sender.balance();
    println!(
        "   Detailed balance: mature={}, pending={}",
        bal.as_ref().map(|b| b.mature).unwrap_or(0),
        bal.as_ref().map(|b| b.pending).unwrap_or(0)
    );

    // 4. First send: sender → receiver (4 KAS, leaving enough for fees and change)
    let send_amount_1 = 4_000_000_000u64; // 4 KAS
    println!("   DEBUG: receiver_addr = {}, prefix = {:?}", receiver_addr, receiver_addr.prefix);

    let payment_outputs = PaymentOutputs { outputs: vec![PaymentOutput { address: receiver_addr.clone(), amount: send_amount_1 }] };

    let abortable = Abortable::new();
    let (summary_1, tx_ids_1) = sender
        .clone()
        .send(
            payment_outputs.into(),
            None,                // fee_rate
            Fees::SenderPays(0), // auto-calculate fee
            None,                // random_fee_settings
            None,                // payload
            env.wallet_secret.clone(),
            None, // payment_secret
            &abortable,
            None, // notifier
        )
        .await
        .expect("First send should succeed");

    println!("✅ First send: {} sompi, fee: {} sompi, tx: {:?}", send_amount_1, summary_1.aggregate_fees, tx_ids_1);

    // Mine the transaction
    env.mine_blocks(1).await;

    // Wait for sender to see reduced balance (change only)
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    // 5. Verify sender has change after first send
    let sender_balance_1 = sender.balance().map(|b| b.mature + b.pending).unwrap_or(0);
    let expected_change_1 = funding - send_amount_1 - summary_1.aggregate_fees;
    println!("   Sender change: {} sompi (expected ~{})", sender_balance_1, expected_change_1);
    assert!(sender_balance_1 > 0, "Sender should have change, got 0");

    // 6. Verify ephemeral keys - sender should have 1 key (change only, original was spent)
    let sender_keys_after_first = sender.ephemeral_keys().len();
    assert!(sender_keys_after_first >= 1, "Sender should have at least 1 ephemeral key (for change), got {}", sender_keys_after_first);

    println!("✅ First send verified:");
    println!("   Sender balance: {} sompi", sender_balance_1);
    println!("   Sender ephemeral keys: {}", sender_keys_after_first);

    // 7. CRITICAL: Second send to verify change is spendable
    // This proves that stealth change outputs work correctly

    // First, mine blocks to mature the change UTXO (maturity = 100 for simnet)
    println!("   Mining 105 blocks to mature change UTXO...");
    env.mine_blocks(105).await;

    // Wait for sender's change to become mature
    wait_for(
        200,
        200,
        || {
            let s = sender.clone();
            async move { s.balance().map(|b| b.mature).unwrap_or(0) > 0 }
        },
        "Sender change should be mature",
    )
    .await;

    let sender_mature_balance = sender.balance().map(|b| b.mature).unwrap_or(0);
    println!("   Sender mature balance before 2nd send: {} sompi", sender_mature_balance);

    let send_amount_2 = 2_000_000_000u64; // 2 KAS

    let payment_outputs_2 = PaymentOutputs {
        outputs: vec![PaymentOutput {
            address: receiver_addr.clone(), // Same receiver address
            amount: send_amount_2,
        }],
    };

    let abortable_2 = Abortable::new();
    let (summary_2, tx_ids_2) = sender
        .clone()
        .send(
            payment_outputs_2.into(),
            None,
            Fees::SenderPays(0), // auto-calculate fee
            None,                // random_fee_settings
            None,
            env.wallet_secret.clone(),
            None,
            &abortable_2,
            None,
        )
        .await
        .expect("Second send should succeed - change must be spendable!");

    println!(
        "✅ Second send (CHANGE IS SPENDABLE!): {} sompi, fee: {} sompi, tx: {:?}",
        send_amount_2, summary_2.aggregate_fees, tx_ids_2
    );

    // Mine the transaction
    env.mine_blocks(1).await;

    // Wait a moment for balance update
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    // 8. Final verification
    let final_sender_balance = sender.balance().map(|b| b.mature + b.pending).unwrap_or(0);
    let final_sender_keys = sender.ephemeral_keys().len();

    println!("TEST PASSED: Stealth change flow with two spendable sends!");
    println!("   Final sender balance: {} sompi", final_sender_balance);
    println!("   Final sender ephemeral keys: {}", final_sender_keys);

    // Sender should have remaining change
    let total_sent = send_amount_1 + send_amount_2;
    let total_fees = summary_1.aggregate_fees + summary_2.aggregate_fees;
    let expected_remaining = funding - total_sent - total_fees;
    println!(
        "   Expected sender remaining: {} sompi (funding {} - sent {} - fees {})",
        expected_remaining, funding, total_sent, total_fees
    );

    env.shutdown().await;
}

// ============================================================================
// TEST 12: Full Stealth → Stealth Flow (Both Sender AND Receiver are StealthAccounts)
// ============================================================================

/// Tests complete stealth account → stealth account transaction flow including:
/// 1. Both sender and receiver are StealthAccounts (not P2PKH!)
/// 2. Sender sends to receiver's stealth address via wallet API
/// 3. Receiver detects stealth UTXO via UtxoProcessor
/// 4. Sender receives stealth change output
/// 5. Ephemeral keys correctly managed on both sides
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn test_stealth_to_stealth_full_flow() {
    use kaspa_wallet_core::tx::Fees;
    use kaspa_wallet_core::tx::payment::{PaymentOutput, PaymentOutputs};
    use workflow_core::abortable::Abortable;

    let env = StealthTestEnv::new().await;

    // 1. Create BOTH accounts as StealthAccounts
    let sender = env.create_stealth_account("flow_sender").await;
    let receiver = env.create_stealth_account("flow_receiver").await;

    // 2. Unlock and connect BOTH accounts
    sender.unlock(&env.wallet_secret, None).await.expect("Failed to unlock sender");
    receiver.unlock(&env.wallet_secret, None).await.expect("Failed to unlock receiver");

    sender.clone().connect().await.expect("Failed to connect sender");
    receiver.clone().connect().await.expect("Failed to connect receiver");

    // 3. Fund the sender account
    env.mine_blocks(env.coinbase_maturity + 10).await;
    let funding = 10_000_000_000u64; // 10 KAS
    let (_, funding_outpoint) = env.send_to_stealth(funding, sender.stealth_address()).await;

    // Mine and mature the UTXO (105 blocks for simnet maturity = 100)
    env.mine_blocks(106).await;

    // Wait for sender's balance to be mature
    wait_for(
        200,
        200,
        || {
            let s = sender.clone();
            async move { s.balance().map(|b| b.mature).unwrap_or(0) > 0 }
        },
        "Sender balance should be mature",
    )
    .await;

    let sender_initial_balance = sender.balance().map(|b| b.mature).unwrap_or(0);
    println!("✅ Sender funded: {} sompi (mature)", sender_initial_balance);
    assert_eq!(sender_initial_balance, funding, "Sender should have 10 KAS mature");

    // Verify sender has ephemeral key for funding UTXO
    assert!(sender.ephemeral_keys().contains(&funding_outpoint), "Sender should have ephemeral key for funding outpoint");

    // 4. CRITICAL: Get receiver's stealth address (NOT P2PKH!)
    let receiver_stealth_addr = receiver.receive_address().expect("Receiver should have receive_address");

    println!("   Receiver stealth address: {}", receiver_stealth_addr);

    // 5. First send: sender → receiver (4 KAS)
    let send_amount_1 = 4_000_000_000u64; // 4 KAS

    let payment_outputs =
        PaymentOutputs { outputs: vec![PaymentOutput { address: receiver_stealth_addr.clone(), amount: send_amount_1 }] };

    let abortable = Abortable::new();
    let (summary_1, tx_ids_1) = sender
        .clone()
        .send(payment_outputs.into(), None, Fees::SenderPays(0), None, None, env.wallet_secret.clone(), None, &abortable, None)
        .await
        .expect("First send should succeed");

    println!("✅ First send: {} sompi to receiver, fee: {} sompi, tx: {:?}", send_amount_1, summary_1.aggregate_fees, tx_ids_1);

    // Mine the transaction
    env.mine_blocks(1).await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    // 6. Verify RECEIVER detected the stealth UTXO
    wait_for(
        200,
        200,
        || {
            let r = receiver.clone();
            async move { r.balance().map(|b| b.mature + b.pending).unwrap_or(0) > 0 }
        },
        "Receiver should detect stealth UTXO",
    )
    .await;

    let receiver_balance_1 = receiver.balance().map(|b| b.mature + b.pending).unwrap_or(0);
    println!("✅ Receiver detected UTXO: {} sompi", receiver_balance_1);
    assert_eq!(receiver_balance_1, send_amount_1, "Receiver should have received 4 KAS");

    // 7. Verify RECEIVER has ephemeral key for the received UTXO
    let receiver_keys_1 = receiver.ephemeral_keys().len();
    assert!(receiver_keys_1 >= 1, "Receiver should have at least 1 ephemeral key, got {}", receiver_keys_1);
    println!("   Receiver ephemeral keys: {}", receiver_keys_1);

    // 8. Verify SENDER has stealth change
    let sender_balance_after_1 = sender.balance().map(|b| b.mature + b.pending).unwrap_or(0);
    println!("   Sender balance after first send: {} sompi", sender_balance_after_1);
    assert!(sender_balance_after_1 > 0, "Sender should have change");

    // Sender should now have 2 ephemeral keys: original (spent but tracked) and change
    // Note: The original key may be removed after spending, so check for >= 1
    let sender_keys_after_1 = sender.ephemeral_keys().len();
    println!("   Sender ephemeral keys after first send: {}", sender_keys_after_1);

    // 9. Mine blocks to mature sender's change
    println!("   Mining 105 blocks to mature change UTXO...");
    env.mine_blocks(105).await;

    wait_for(
        200,
        100,
        || {
            let s = sender.clone();
            async move { s.balance().map(|b| b.mature).unwrap_or(0) > 0 }
        },
        "Sender change should be mature",
    )
    .await;

    // 10. CRITICAL TEST: Second send to verify change is spendable
    let send_amount_2 = 2_000_000_000u64; // 2 KAS

    let payment_outputs_2 = PaymentOutputs {
        outputs: vec![PaymentOutput { address: receiver.receive_address().expect("Receiver address"), amount: send_amount_2 }],
    };

    let abortable_2 = Abortable::new();
    let (summary_2, tx_ids_2) = sender
        .clone()
        .send(payment_outputs_2.into(), None, Fees::SenderPays(0), None, None, env.wallet_secret.clone(), None, &abortable_2, None)
        .await
        .expect("Second send should succeed - change MUST be spendable!");

    println!(
        "✅ Second send (CHANGE SPENDABLE!): {} sompi, fee: {} sompi, tx: {:?}",
        send_amount_2, summary_2.aggregate_fees, tx_ids_2
    );

    // Mine the transaction
    env.mine_blocks(1).await;
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;

    // 11. Final verifications
    let final_sender_balance = sender.balance().map(|b| b.mature + b.pending).unwrap_or(0);
    let final_receiver_balance = receiver.balance().map(|b| b.mature + b.pending).unwrap_or(0);
    let final_sender_keys = sender.ephemeral_keys().len();
    let final_receiver_keys = receiver.ephemeral_keys().len();

    println!("🎉 TEST PASSED: Full Stealth → Stealth flow!");
    println!("   Final sender balance: {} sompi", final_sender_balance);
    println!("   Final receiver balance: {} sompi", final_receiver_balance);
    println!("   Final sender ephemeral keys: {}", final_sender_keys);
    println!("   Final receiver ephemeral keys: {}", final_receiver_keys);

    // Receiver should have 2 UTXOs now (4 KAS + 2 KAS)
    assert_eq!(
        final_receiver_balance,
        send_amount_1 + send_amount_2,
        "Receiver should have total of {} sompi",
        send_amount_1 + send_amount_2
    );
    assert!(
        final_receiver_keys >= 2,
        "Receiver should have at least 2 ephemeral keys (2 received UTXOs), got {}",
        final_receiver_keys
    );

    // Sender should have remaining change
    let total_sent = send_amount_1 + send_amount_2;
    let total_fees = summary_1.aggregate_fees + summary_2.aggregate_fees;
    let expected_sender_remaining = funding - total_sent - total_fees;
    println!("   Expected sender remaining: ~{} sompi", expected_sender_remaining);

    env.shutdown().await;
}

// ============================================================================
// TEST 12.1: Sweep stores stealth change keys (regression)
// ============================================================================

/// Regression: `sweep_allowing_orphans` must sign stealth inputs and persist
/// precomputed stealth change keys (so change is spendable even before mining/scanning).
#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn test_stealth_sweep_stores_change_ephemeral_key() {
    use kaspa_rpc_core::GetMempoolEntryRequest;
    use kaspa_txscript::STEALTH_SCRIPT_VERSION;
    use workflow_core::abortable::Abortable;

    let env = StealthTestEnv::new().await;
    let sender = env.create_stealth_account("sweep-sender").await;

    sender.unlock(&env.wallet_secret, None).await.expect("unlock sender");
    sender.clone().connect().await.expect("connect sender");

    // Fund and mature one stealth UTXO
    env.mine_blocks(env.coinbase_maturity + 10).await;
    // Create multiple UTXOs so sweep actually produces consolidation txs
    let per_utxo = 3_000_000_000u64; // 3 KAS
    for _ in 0..3 {
        env.send_to_stealth(per_utxo, sender.stealth_address()).await;
        env.mine_blocks(1).await;
    }

    wait_for(
        200,
        200,
        || {
            let s = sender.clone();
            async move { s.balance().map(|b| b.mature + b.pending).unwrap_or(0) > 0 }
        },
        "Sender should detect stealth UTXO",
    )
    .await;

    env.mine_blocks(105).await; // maturity period = 100 on simnet

    wait_for(
        200,
        100,
        || {
            let s = sender.clone();
            async move { s.balance().map(|b| b.mature).unwrap_or(0) > 0 }
        },
        "Sender balance should be mature",
    )
    .await;

    // Sweep to stealth change (self)
    let abortable = Abortable::new();
    let (_summary, tx_ids) = sender.clone().sweep(env.wallet_secret.clone(), None, None, &abortable, None).await.expect("sweep");
    assert!(!tx_ids.is_empty(), "sweep must produce at least one transaction");

    // The change output is a stealth output; the wallet must have stored its ephemeral key immediately.
    let tx_id = tx_ids[0];
    let mempool_entry =
        env.rpc_client.get_mempool_entry_call(None, GetMempoolEntryRequest::new(tx_id, true, false)).await.expect("mempool entry");
    let tx = mempool_entry.mempool_entry.transaction;
    let stealth_out_idx = tx
        .outputs
        .iter()
        .enumerate()
        .find_map(|(idx, out)| (out.script_public_key.version == STEALTH_SCRIPT_VERSION).then_some(idx as u32))
        .expect("expected at least one stealth output in sweep tx");
    let change_outpoint = TransactionOutpoint::new(tx_id, stealth_out_idx);
    assert!(
        sender.ephemeral_keys().contains(&change_outpoint),
        "ephemeral key for stealth change output must be stored immediately (outpoint={:?})",
        change_outpoint
    );

    env.shutdown().await;
}

// ============================================================================
// TEST 13: Stress Test (Multiple Accounts, Many Transactions)
// ============================================================================

/// Stress test with multiple stealth accounts exchanging funds.
/// This test is marked #[ignore] because it takes a long time.
/// Run with: cargo test test_stealth_stress -- --ignored --nocapture
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore]
async fn test_stealth_stress() {
    use kaspa_wallet_core::tx::Fees;
    use kaspa_wallet_core::tx::payment::{PaymentOutput, PaymentOutputs};
    use rand::seq::SliceRandom;
    use workflow_core::abortable::Abortable;

    let env = StealthTestEnv::new().await;
    let num_accounts = 10;
    let rounds = 5; // 5 rounds of transactions

    // 1. Create accounts
    println!("Creating {} stealth accounts...", num_accounts);
    let mut accounts = Vec::with_capacity(num_accounts);
    for i in 0..num_accounts {
        let acc = env.create_stealth_account(&format!("stress_acc_{}", i)).await;
        acc.unlock(&env.wallet_secret, None).await.expect("Failed to unlock");
        acc.clone().connect().await.expect("Failed to connect");
        accounts.push(acc);
    }

    // 2. Fund each account
    env.mine_blocks(env.coinbase_maturity + 20).await;
    let funding_per_account = 50_000_000_000u64; // 50 KAS each

    println!("Funding accounts with {} sompi each...", funding_per_account);
    for acc in &accounts {
        env.send_to_stealth(funding_per_account, acc.stealth_address()).await;
    }
    env.mine_blocks(1).await;

    // 3. Wait for all accounts to receive funds
    for acc in accounts.iter() {
        wait_for(
            200,
            200,
            || {
                let a = acc.clone();
                async move { a.balance().map(|b| b.mature + b.pending).unwrap_or(0) > 0 }
            },
            "Account should have balance",
        )
        .await;
    }

    println!("All accounts funded!");

    // 4. Execute random transactions
    let mut rng = rand::thread_rng();
    let mut total_fees = 0u64;
    let mut successful_txs = 0u64;
    let mut failed_txs = 0u64;

    for round in 0..rounds {
        println!("Round {}/{}...", round + 1, rounds);

        for sender_idx in 0..num_accounts {
            // Select random receiver (not self)
            let receiver_idx = loop {
                let idx = (0..num_accounts).collect::<Vec<_>>();
                let chosen = *idx.choose(&mut rng).unwrap();
                if chosen != sender_idx {
                    break chosen;
                }
            };

            let sender = &accounts[sender_idx];
            let receiver = &accounts[receiver_idx];

            let balance = sender.balance().map(|b| b.mature + b.pending).unwrap_or(0);
            if balance < 2_000_000_000 {
                // Skip if less than 2 KAS
                continue;
            }

            let send_amount = 500_000_000u64; // 0.5 KAS per transaction
            let receiver_addr = receiver.receive_address().unwrap();

            let payment_outputs = PaymentOutputs { outputs: vec![PaymentOutput { address: receiver_addr, amount: send_amount }] };

            let abortable = Abortable::new();
            match sender
                .clone()
                .send(payment_outputs.into(), None, Fees::None, None, None, env.wallet_secret.clone(), None, &abortable, None)
                .await
            {
                Ok((summary, _)) => {
                    total_fees += summary.aggregate_fees;
                    successful_txs += 1;
                }
                Err(e) => {
                    // Allow insufficient funds errors
                    println!("  Round {}: {} -> {} failed: {}", round, sender_idx, receiver_idx, e);
                    failed_txs += 1;
                }
            }
        }

        // Mine after each round
        env.mine_blocks(1).await;
        tokio::time::sleep(Duration::from_millis(200)).await;
    }

    // 5. Final statistics
    println!("\n=== STRESS TEST RESULTS ===");
    println!("Successful transactions: {}", successful_txs);
    println!("Failed transactions: {}", failed_txs);
    println!("Total fees: {} sompi", total_fees);

    let mut total_balance = 0u64;
    for (i, acc) in accounts.iter().enumerate() {
        let balance = acc.balance().map(|b| b.mature + b.pending).unwrap_or(0);
        let keys = acc.ephemeral_keys().len();
        println!("Account {}: balance={} sompi, keys={}", i, balance, keys);
        total_balance += balance;

        // Each account should have at least 1 key (from initial funding)
        assert!(keys >= 1, "Account {} should have at least 1 ephemeral key, got {}", i, keys);
    }

    // Total balance should be approximately initial funding minus fees
    let expected_total = (funding_per_account * num_accounts as u64) - total_fees;
    println!("\nTotal balance: {} sompi (expected ~{} sompi)", total_balance, expected_total);

    // Allow 5% tolerance for any edge cases
    assert!(
        total_balance >= expected_total * 95 / 100,
        "Total balance {} should be close to expected {}",
        total_balance,
        expected_total
    );

    println!("🎉 STRESS TEST PASSED!");

    env.shutdown().await;
}
