//! End-to-end ML-DSA and mixed Schnorr/ML-DSA transaction tests.
//!
//! These legacy-signature compatibility tests launch real daemon-core processes on
//! isolated simnet (its normal simulated PoW), using gRPC and exact block/UTXO
//! evidence. They do not qualify the strict compact PQ-only network or its PoW.
//! Build: cargo build --locked --release -p kaspa-testing-integration --example legacy_simnet_node
//! Run: cargo test --locked -p kaspa-testing-integration --release --lib mldsa_transactions_e2e -- --ignored --nocapture --test-threads=1

use kaspa_addresses::{Address, Prefix, Version};
use kaspa_consensus_core::{
    config::params::SIMNET_PARAMS,
    hashing::sighash::SigHashReusedValuesUnsync,
    hashing::sighash_type::SIG_HASH_ALL,
    header::Header,
    mass::MassCalculator,
    tx::{MutableTransaction, ScriptPublicKey, Transaction, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry},
};
use kaspa_grpc_client::GrpcClient;
use kaspa_hashes::Hash;
use kaspa_mldsa::{MlDsaKeypair, MlDsaLevel, generate_keypair, sign};
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_txscript::{pay_to_address_script, script_builder::ScriptBuilder};
use rand::thread_rng;
use secp256k1::{Keypair, Message, SECP256K1};
use std::{
    cmp::Reverse,
    error::Error,
    fs::{self, File},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};
use tempfile::TempDir;
use tokio::time::sleep;

// Raw ML-DSA payment and change outputs need enough value to satisfy the
// existing standard storage-mass policy without changing node limits.
const PAYMENT_AMOUNT: u64 = 10_000_000_000;
const FEE: u64 = 100_000;
const FUNDING_AMOUNT: u64 = 2 * PAYMENT_AMOUNT;
const RPC_START_TIMEOUT_ATTEMPTS: usize = 120;
const CONDITION_TIMEOUT_ATTEMPTS: usize = 120;
const POLL_INTERVAL: Duration = Duration::from_millis(250);

fn legacy_simnet_node_bin() -> PathBuf {
    std::env::current_exe()
        .expect("current test executable path")
        .parent()
        .and_then(Path::parent)
        .expect("integration test executable must be under target/<profile>/deps")
        .join("examples")
        .join(format!("legacy_simnet_node{}", std::env::consts::EXE_SUFFIX))
}

fn free_port() -> u16 {
    let listener = TcpListener::bind(("127.0.0.1", 0)).expect("allocate an ephemeral local port");
    listener.local_addr().expect("read ephemeral local port").port()
}

fn read_log(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| format!("unable to read node log {}: {error}", path.display()))
}

fn log_tail(path: &Path) -> String {
    let contents = read_log(path);
    let mut lines = contents.lines().rev().take(80).collect::<Vec<_>>();
    lines.reverse();
    lines.join("\n")
}

#[derive(Clone, Debug)]
struct UtxoInfo {
    transaction_id: Hash,
    index: u32,
    amount: u64,
    script_public_key: ScriptPublicKey,
    block_daa_score: u64,
    is_coinbase: bool,
}

struct TestNode {
    process: Child,
    client: GrpcClient,
    p2p_port: u16,
    id: usize,
    log_path: PathBuf,
}

impl TestNode {
    async fn spawn(id: usize, seed_port: Option<u16>, root: &Path) -> Result<Self, Box<dyn Error>> {
        let rpc_port = free_port();
        let mut p2p_port = free_port();
        while p2p_port == rpc_port {
            p2p_port = free_port();
        }

        let data_dir = root.join(format!("node-{id}"));
        fs::create_dir_all(&data_dir)?;
        let log_path = data_dir.join("kaspad.log");
        let log_file = File::create(&log_path)?;
        let stderr_file = log_file.try_clone()?;

        let mut command = Command::new(legacy_simnet_node_bin());
        command
            .arg("--simnet")
            .arg("--enable-unsynced-mining")
            .arg("--unsaferpc")
            .arg("--utxoindex")
            .arg("--disable-upnp")
            .arg("--nodnsseed")
            .arg("--loglevel=info")
            .arg(format!("--listen=127.0.0.1:{p2p_port}"))
            .arg(format!("--rpclisten=127.0.0.1:{rpc_port}"))
            .arg("--appdir")
            .arg(&data_dir)
            .stdout(Stdio::from(log_file))
            .stderr(Stdio::from(stderr_file));

        if let Some(seed) = seed_port {
            command.arg(format!("--connect=127.0.0.1:{seed}"));
        }

        let mut process = command.spawn()?;
        let socket = SocketAddr::from(([127, 0, 0, 1], rpc_port));
        let mut last_error = "gRPC listener did not open".to_string();

        for _ in 0..RPC_START_TIMEOUT_ATTEMPTS {
            if let Some(status) = process.try_wait()? {
                let log = read_log(&log_path);
                return Err(format!("kaspad node {id} exited during startup with {status}\n{log}").into());
            }

            if TcpStream::connect_timeout(&socket, Duration::from_millis(100)).is_ok() {
                match GrpcClient::connect(format!("grpc://127.0.0.1:{rpc_port}")).await {
                    Ok(client) => match client.get_server_info().await {
                        Ok(_) => {
                            return Ok(Self { process, client, p2p_port, id, log_path });
                        }
                        Err(error) => last_error = format!("gRPC server-info request failed: {error}"),
                    },
                    Err(error) => last_error = format!("gRPC connection failed: {error}"),
                }
            }

            sleep(POLL_INTERVAL).await;
        }

        let log = read_log(&log_path);
        let _ = process.kill();
        let _ = process.wait();
        Err(format!("kaspad node {id} did not become ready on gRPC port {rpc_port}; last error: {last_error}\n{log}").into())
    }

    async fn peer_count(&self) -> Result<usize, Box<dyn Error>> {
        Ok(self.client.get_connected_peer_info().await?.peer_info.len())
    }

    async fn wait_for_sink(&self, expected: Hash) -> Result<bool, Box<dyn Error>> {
        // The legacy simnet maturity window is 1,000 blocks. Keep the same
        // 30-second deadline, without imposing a 250 ms delay on every block.
        match tokio::time::timeout(Duration::from_secs(30), async {
            loop {
                if self.client.get_block_dag_info().await?.sink == expected {
                    return Ok::<_, Box<dyn Error>>(true);
                }
                sleep(Duration::from_millis(25)).await;
            }
        })
        .await
        {
            Ok(result) => result,
            Err(_) => Ok(false),
        }
    }

    async fn mine_blocks(&self, address: &Address, count: u64, expected_transactions: &[Hash]) -> Result<Vec<Hash>, Box<dyn Error>> {
        let mut mined = Vec::with_capacity(count as usize);

        for index in 0..count {
            let expected = if index + 1 == count { expected_transactions } else { &[] };
            let block = tokio::time::timeout(Duration::from_secs(30), async {
                loop {
                    let candidate = self.client.get_block_template(address.clone(), vec![]).await?.block;
                    if expected.is_empty() {
                        break Ok::<_, Box<dyn Error>>(candidate);
                    }
                    let ids = candidate
                        .transactions
                        .iter()
                        .map(|transaction| Transaction::try_from(transaction.clone()).map(|tx| tx.id()))
                        .collect::<Result<Vec<_>, _>>()?;
                    if expected.iter().all(|id| ids.contains(id)) {
                        break Ok::<_, Box<dyn Error>>(candidate);
                    }
                    sleep(POLL_INTERVAL).await;
                }
            })
            .await??;
            let header = Header::try_from(&block.header)?;
            let block_hash = header.hash;

            // Simnet's existing profile simulates PoW. Require ordinary RPC admission
            // and the exact submitted block as sink, not unrelated DAA progress.
            let report = self.client.submit_block(block, false).await?.report;
            assert!(report.is_success(), "node {} rejected block {block_hash}: {report:?}", self.id);
            if !self.wait_for_sink(block_hash).await? {
                return Err(format!("node {} did not select submitted block {block_hash}", self.id).into());
            }
            mined.push(block_hash);
        }

        Ok(mined)
    }

    async fn get_utxos_by_address(&self, address: &Address) -> Result<Vec<UtxoInfo>, Box<dyn Error>> {
        let entries = self.client.get_utxos_by_addresses(vec![address.clone()]).await?;
        Ok(entries
            .into_iter()
            .map(|entry| UtxoInfo {
                transaction_id: entry.outpoint.transaction_id,
                index: entry.outpoint.index,
                amount: entry.utxo_entry.amount,
                script_public_key: entry.utxo_entry.script_public_key,
                block_daa_score: entry.utxo_entry.block_daa_score,
                is_coinbase: entry.utxo_entry.is_coinbase,
            })
            .collect())
    }

    async fn get_spendable_utxos(&self, address: &Address) -> Result<Vec<UtxoInfo>, Box<dyn Error>> {
        let virtual_daa_score = self.client.get_block_dag_info().await?.virtual_daa_score;
        Ok(self
            .get_utxos_by_address(address)
            .await?
            .into_iter()
            .filter(|utxo| {
                !utxo.is_coinbase || utxo.block_daa_score.saturating_add(SIMNET_PARAMS.coinbase_maturity()) <= virtual_daa_score
            })
            .collect())
    }

    async fn submit_transaction(&self, transaction: &Transaction) -> Result<Hash, Box<dyn Error>> {
        // Native relay batches announcements for 500 ms after block/transaction
        // broadcasts and flushes them only on a subsequent event. This isolated
        // fixture stops mining while asserting peer mempool receipt, so respect
        // that cadence before submission, as the PQ payment scenarios do.
        sleep(Duration::from_millis(600)).await;
        Ok(self.client.submit_transaction(transaction.into(), false).await?)
    }

    async fn wait_for_mempool(&self, transaction_id: Hash) -> Result<bool, Box<dyn Error>> {
        for _ in 0..CONDITION_TIMEOUT_ATTEMPTS {
            if self.client.get_mempool_entry(transaction_id, false, false).await.is_ok() {
                return Ok(true);
            }
            sleep(POLL_INTERVAL).await;
        }
        Ok(false)
    }

    async fn wait_for_output(&self, address: &Address, transaction_id: Hash, amount: u64) -> Result<Option<UtxoInfo>, Box<dyn Error>> {
        let expected_script = pay_to_address_script(address)?;
        for _ in 0..CONDITION_TIMEOUT_ATTEMPTS {
            if let Some(output) = self.get_utxos_by_address(address).await?.into_iter().find(|utxo| {
                utxo.transaction_id == transaction_id
                    && utxo.index == 0
                    && !utxo.is_coinbase
                    && utxo.amount == amount
                    && utxo.script_public_key == expected_script
            }) {
                return Ok(Some(output));
            }
            sleep(POLL_INTERVAL).await;
        }
        Ok(None)
    }
}

impl Drop for TestNode {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

struct TestNetwork {
    nodes: Vec<TestNode>,
    _temp_dir: TempDir,
    completed: bool,
}

impl TestNetwork {
    fn new() -> Self {
        let binary = legacy_simnet_node_bin();
        assert!(binary.is_file(), "legacy simnet node binary is required for Docker E2E: {}", binary.display());
        Self { nodes: Vec::new(), _temp_dir: TempDir::new().expect("create isolated test network directory"), completed: false }
    }

    async fn add_node(&mut self, seed_port: Option<u16>) -> Result<(), Box<dyn Error>> {
        let id = self.nodes.len() + 1;
        let node = TestNode::spawn(id, seed_port, self._temp_dir.path()).await?;
        self.nodes.push(node);
        Ok(())
    }

    fn mark_completed(&mut self) {
        self.completed = true;
    }

    async fn wait_for_connectivity(&self) -> Result<bool, Box<dyn Error>> {
        for _ in 0..CONDITION_TIMEOUT_ATTEMPTS {
            let mut all_connected = true;
            for node in &self.nodes {
                if node.peer_count().await? == 0 {
                    all_connected = false;
                    break;
                }
            }
            if all_connected {
                return Ok(true);
            }
            sleep(POLL_INTERVAL).await;
        }
        Ok(false)
    }

    async fn wait_for_peers_at_sink(&self) -> Result<bool, Box<dyn Error>> {
        let expected = self.nodes[0].client.get_block_dag_info().await?.sink;
        for node in self.nodes.iter().skip(1) {
            if !node.wait_for_sink(expected).await? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

impl Drop for TestNetwork {
    fn drop(&mut self) {
        if !self.completed {
            for node in &self.nodes {
                eprintln!("kaspad node {} log tail:\n{}", node.id, log_tail(&node.log_path));
            }
        }
    }
}

fn create_signed_transaction(
    utxos: Vec<UtxoInfo>,
    sender: &Address,
    recipient: &Address,
    amount: u64,
    fee: u64,
    mut sign_message: impl FnMut(&[u8]) -> Result<Vec<u8>, Box<dyn Error>>,
) -> Result<Transaction, Box<dyn Error>> {
    let total_input: u64 = utxos.iter().map(|utxo| utxo.amount).sum();
    if total_input < amount.saturating_add(fee) {
        return Err(format!("insufficient funds: {total_input} < {}", amount.saturating_add(fee)).into());
    }

    let inputs = utxos
        .iter()
        .map(|utxo| {
            TransactionInput::new(TransactionOutpoint { transaction_id: utxo.transaction_id, index: utxo.index }, vec![], 0, 1)
        })
        .collect::<Vec<_>>();

    let mut outputs = vec![TransactionOutput::new(amount, pay_to_address_script(recipient)?)];
    let change = total_input - amount - fee;
    if change > 0 {
        outputs.push(TransactionOutput::new(change, pay_to_address_script(sender)?));
    }

    let transaction = Transaction::new(0, inputs, outputs, 0, Default::default(), 0, vec![]);
    let utxo_entries = utxos
        .iter()
        .map(|utxo| UtxoEntry::new(utxo.amount, utxo.script_public_key.clone(), utxo.block_daa_score, utxo.is_coinbase))
        .collect::<Vec<_>>();
    let mut mutable = MutableTransaction::with_entries(transaction, utxo_entries);
    let masses = MassCalculator::new_with_consensus_params(&SIMNET_PARAMS)
        .calc_contextual_masses(&mutable.as_verifiable())
        .ok_or("cannot calculate legacy test transaction storage mass")?;
    mutable.tx.set_mass(masses.storage_mass);

    for index in 0..mutable.tx.inputs.len() {
        let reused_values = SigHashReusedValuesUnsync::new();
        let sighash = kaspa_consensus_core::hashing::sighash::calc_schnorr_signature_hash(
            &mutable.as_verifiable(),
            index,
            SIG_HASH_ALL,
            &reused_values,
        );
        let mut signature = sign_message(&sighash.as_bytes())?;
        signature.push(SIG_HASH_ALL.to_u8());
        mutable.tx.inputs[index].signature_script = ScriptBuilder::new().add_data(&signature).unwrap().drain();
    }

    mutable.tx.finalize();
    Ok(mutable.tx)
}

struct MLDSAWallet {
    keypair: MlDsaKeypair,
    address: Address,
}

impl MLDSAWallet {
    fn new() -> Self {
        let keypair = generate_keypair(MlDsaLevel::Level2).expect("generate ML-DSA keypair");
        let address = Address::new(Prefix::Simnet, Version::PubKeyMLDSA, keypair.public_key.as_bytes());
        Self { keypair, address }
    }

    fn create_transaction(
        &self,
        utxos: Vec<UtxoInfo>,
        recipient: &Address,
        amount: u64,
        fee: u64,
    ) -> Result<Transaction, Box<dyn Error>> {
        create_signed_transaction(utxos, &self.address, recipient, amount, fee, |message| {
            Ok(sign(message, &self.keypair.secret_key).expect("sign ML-DSA transaction").as_bytes().to_vec())
        })
    }
}

struct SchnorrWallet {
    keypair: Keypair,
    address: Address,
}

impl SchnorrWallet {
    fn new() -> Self {
        let (secret_key, _) = secp256k1::generate_keypair(&mut thread_rng());
        let keypair = Keypair::from_secret_key(SECP256K1, &secret_key);
        let public_key = keypair.x_only_public_key().0.serialize();
        let address = Address::new(Prefix::Simnet, Version::PubKey, &public_key);
        Self { keypair, address }
    }

    fn create_transaction(
        &self,
        utxos: Vec<UtxoInfo>,
        recipient: &Address,
        amount: u64,
        fee: u64,
    ) -> Result<Transaction, Box<dyn Error>> {
        create_signed_transaction(utxos, &self.address, recipient, amount, fee, |digest| {
            let message = Message::from_digest_slice(digest)?;
            let signature = SECP256K1.sign_schnorr_no_aux_rand(&message, &self.keypair);
            Ok(signature.as_ref().to_vec())
        })
    }
}

async fn spendable_funding(node: &TestNode, address: &Address, minimum: u64) -> Result<Vec<UtxoInfo>, Box<dyn Error>> {
    for _ in 0..CONDITION_TIMEOUT_ATTEMPTS {
        let mut entries = node.get_spendable_utxos(address).await?;
        entries.sort_by_key(|entry| Reverse(entry.amount));
        let mut total = 0u64;
        let mut selected = Vec::new();
        for entry in entries {
            total = total.checked_add(entry.amount).ok_or("funding amount overflow")?;
            selected.push(entry);
            if total >= minimum {
                return Ok(selected);
            }
        }
        sleep(POLL_INTERVAL).await;
    }
    Err("insufficient mature funding UTXOs".into())
}

async fn fund_mldsa_wallet(
    network: &TestNetwork,
    miner: &SchnorrWallet,
    recipient: &MLDSAWallet,
) -> Result<Vec<UtxoInfo>, Box<dyn Error>> {
    // A raw legacy ML-DSA public key exceeds the 150-byte simnet coinbase
    // payload limit. Mine to a valid Schnorr payout and fund ML-DSA via a
    // normal signed transaction. The strict PQ-only profile is separate.
    let seed = &network.nodes[0];
    seed.mine_blocks(&miner.address, SIMNET_PARAMS.coinbase_maturity() + 10, &[]).await?;
    assert!(network.wait_for_peers_at_sink().await?, "peers did not synchronize funding blocks");
    let funding = spendable_funding(seed, &miner.address, FUNDING_AMOUNT + FEE).await?;
    let transaction = miner.create_transaction(funding, &recipient.address, FUNDING_AMOUNT, FEE)?;
    let id = seed.submit_transaction(&transaction).await?;
    assert_eq!(id, transaction.id());
    for node in &network.nodes {
        assert!(node.wait_for_mempool(id).await?, "funding transaction did not propagate to node {}", node.id);
    }
    seed.mine_blocks(&miner.address, 1, &[id]).await?;
    seed.mine_blocks(&miner.address, 1, &[]).await?;
    assert!(network.wait_for_peers_at_sink().await?, "peers did not synchronize the funding payment");
    for node in &network.nodes {
        assert!(
            node.wait_for_output(&recipient.address, id, FUNDING_AMOUNT).await?.is_some(),
            "node {} did not index the exact funded ML-DSA output",
            node.id
        );
    }
    Ok(vec![seed.wait_for_output(&recipient.address, id, FUNDING_AMOUNT).await?.expect("funded output")])
}

#[tokio::test]
#[ignore]
async fn test_mldsa_transaction_creation_and_mining() -> Result<(), Box<dyn Error>> {
    let mut network = TestNetwork::new();
    network.add_node(None).await?;
    let seed_port = network.nodes[0].p2p_port;
    network.add_node(Some(seed_port)).await?;
    assert!(network.wait_for_connectivity().await?, "test nodes did not establish P2P connectivity");

    let wallet = MLDSAWallet::new();
    let recipient = MLDSAWallet::new();
    let miner = SchnorrWallet::new();
    let utxos = fund_mldsa_wallet(&network, &miner, &wallet).await?;
    let amount = PAYMENT_AMOUNT;
    let transaction = wallet.create_transaction(utxos, &recipient.address, amount, FEE)?;
    let transaction_id = network.nodes[0].submit_transaction(&transaction).await?;
    assert_eq!(transaction_id, transaction.id(), "RPC returned a different transaction ID");

    assert!(network.nodes[1].wait_for_mempool(transaction_id).await?, "exact ML-DSA transaction did not reach the peer mempool");

    let mined = network.nodes[0].mine_blocks(&miner.address, 1, &[transaction_id]).await?;
    assert_eq!(mined.len(), 1);
    network.nodes[0].mine_blocks(&miner.address, 1, &[]).await?;
    assert!(network.wait_for_peers_at_sink().await?, "peer did not synchronize the mined transaction block");

    let seed_output = network.nodes[0]
        .wait_for_output(&recipient.address, transaction_id, amount)
        .await?
        .expect("seed node did not index the exact ML-DSA recipient output");
    let peer_output = network.nodes[1]
        .wait_for_output(&recipient.address, transaction_id, amount)
        .await?
        .expect("peer did not index the exact ML-DSA recipient output");
    assert_eq!(seed_output.amount, amount);
    assert_eq!(peer_output.amount, amount);
    assert_eq!(seed_output.block_daa_score, peer_output.block_daa_score);
    network.mark_completed();
    Ok(())
}

#[tokio::test]
#[ignore]
async fn test_mixed_schnorr_mldsa_block() -> Result<(), Box<dyn Error>> {
    let mut network = TestNetwork::new();
    network.add_node(None).await?;
    let seed_port = network.nodes[0].p2p_port;
    network.add_node(Some(seed_port)).await?;
    assert!(network.wait_for_connectivity().await?, "test nodes did not establish P2P connectivity");

    let mldsa_sender = MLDSAWallet::new();
    let schnorr_sender = SchnorrWallet::new();
    let mldsa_recipient = MLDSAWallet::new();
    let schnorr_recipient = SchnorrWallet::new();

    let mldsa_utxos = fund_mldsa_wallet(&network, &schnorr_sender, &mldsa_sender).await?;
    let schnorr_utxos = spendable_funding(&network.nodes[0], &schnorr_sender.address, PAYMENT_AMOUNT + FEE).await?;
    let amount = PAYMENT_AMOUNT;

    let mldsa_transaction = mldsa_sender.create_transaction(mldsa_utxos, &mldsa_recipient.address, amount, FEE)?;
    let schnorr_transaction = schnorr_sender.create_transaction(schnorr_utxos, &schnorr_recipient.address, amount, FEE)?;
    let mldsa_id = network.nodes[0].submit_transaction(&mldsa_transaction).await?;
    let schnorr_id = network.nodes[0].submit_transaction(&schnorr_transaction).await?;
    assert_eq!(mldsa_id, mldsa_transaction.id());
    assert_eq!(schnorr_id, schnorr_transaction.id());

    assert!(network.nodes[1].wait_for_mempool(mldsa_id).await?, "ML-DSA transaction did not reach the peer mempool");
    assert!(network.nodes[1].wait_for_mempool(schnorr_id).await?, "Schnorr transaction did not reach the peer mempool");

    let mined = network.nodes[0].mine_blocks(&schnorr_sender.address, 1, &[mldsa_id, schnorr_id]).await?;
    assert_eq!(mined.len(), 1);
    network.nodes[0].mine_blocks(&schnorr_sender.address, 1, &[]).await?;
    assert!(network.wait_for_peers_at_sink().await?, "peer did not synchronize the mixed transaction block");

    let mldsa_seed = network.nodes[0]
        .wait_for_output(&mldsa_recipient.address, mldsa_id, amount)
        .await?
        .expect("ML-DSA output was not accepted in the mixed block");
    let schnorr_seed = network.nodes[0]
        .wait_for_output(&schnorr_recipient.address, schnorr_id, amount)
        .await?
        .expect("Schnorr output was not accepted in the mixed block");
    let mldsa_peer = network.nodes[1]
        .wait_for_output(&mldsa_recipient.address, mldsa_id, amount)
        .await?
        .expect("peer did not index the ML-DSA output");
    let schnorr_peer = network.nodes[1]
        .wait_for_output(&schnorr_recipient.address, schnorr_id, amount)
        .await?
        .expect("peer did not index the Schnorr output");

    assert_eq!(mldsa_seed.block_daa_score, schnorr_seed.block_daa_score, "both transaction families must be in the same block");
    assert_eq!(mldsa_seed.block_daa_score, mldsa_peer.block_daa_score);
    assert_eq!(schnorr_seed.block_daa_score, schnorr_peer.block_daa_score);
    network.mark_completed();
    Ok(())
}

#[tokio::test]
#[ignore]
async fn test_mldsa_transaction_propagation() -> Result<(), Box<dyn Error>> {
    let mut network = TestNetwork::new();
    network.add_node(None).await?;
    let seed_port = network.nodes[0].p2p_port;
    network.add_node(Some(seed_port)).await?;
    network.add_node(Some(seed_port)).await?;
    assert!(network.wait_for_connectivity().await?, "three-node network did not establish P2P connectivity");

    let wallet = MLDSAWallet::new();
    let recipient = MLDSAWallet::new();
    let miner = SchnorrWallet::new();
    let utxos = fund_mldsa_wallet(&network, &miner, &wallet).await?;
    let amount = PAYMENT_AMOUNT;
    let transaction = wallet.create_transaction(utxos, &recipient.address, amount, FEE)?;
    let transaction_id = network.nodes[0].submit_transaction(&transaction).await?;
    assert_eq!(transaction_id, transaction.id());

    for (index, peer) in network.nodes.iter().enumerate().skip(1) {
        assert!(peer.wait_for_mempool(transaction_id).await?, "exact ML-DSA transaction did not reach peer node {}", index + 1);
    }
    network.mark_completed();
    Ok(())
}
