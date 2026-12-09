//! End-to-end ML-DSA and mixed Schnorr/ML-DSA transaction tests.
//!
//! These tests launch real kaspad processes, use the supported gRPC RPC API,
//! mine on an isolated simnet, and verify exact transaction outputs on peers.
//! Run with: cargo test -p kaspa-txscript --release --test mldsa_transactions_e2e -- --ignored --nocapture

use kaspa_addresses::{Address, Prefix, Version};
use kaspa_consensus_core::{
    hashing::sighash::SigHashReusedValuesUnsync,
    hashing::sighash_type::SIG_HASH_ALL,
    header::Header,
    tx::{
        MutableTransaction, ScriptPublicKey, Transaction, TransactionInput, TransactionOutpoint, TransactionOutput,
        UtxoEntry,
    },
};
use kaspa_grpc_client::GrpcClient;
use kaspa_hashes::Hash;
use kaspa_mldsa::{MlDsaKeypair, MlDsaLevel, generate_keypair, sign};
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_txscript::{pay_to_address_script, script_builder::ScriptBuilder};
use rand::thread_rng;
use secp256k1::{Keypair, Message, SECP256K1};
use std::{
    error::Error,
    fs::{self, File},
    net::{SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::Duration,
};
use tempfile::TempDir;
use tokio::time::sleep;

const COINBASE_MATURITY: u64 = 100;
const RPC_START_TIMEOUT_ATTEMPTS: usize = 120;
const CONDITION_TIMEOUT_ATTEMPTS: usize = 120;
const POLL_INTERVAL: Duration = Duration::from_millis(250);

fn kaspad_bin() -> PathBuf {
    std::env::current_exe()
        .expect("current test executable path")
        .parent()
        .and_then(Path::parent)
        .expect("integration test executable must be under target/<profile>/deps")
        .join("kaspad")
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
    script_public_key: Vec<u8>,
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
    async fn spawn(
        id: usize,
        seed_port: Option<u16>,
        root: &Path,
    ) -> Result<Self, Box<dyn Error>> {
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

        let mut command = Command::new(kaspad_bin());
        command
            .arg("--simnet")
            .arg("--enable-unsynced-mining")
            .arg("--unsafe-rpc")
            .arg("--utxoindex")
            .arg("--disable-upnp")
            .arg("--nodnsseed")
            .arg("--loglevel")
            .arg("info")
            .arg("--listen")
            .arg(format!("127.0.0.1:{p2p_port}"))
            .arg("--rpclisten")
            .arg(format!("127.0.0.1:{rpc_port}"))
            .arg("--appdir")
            .arg(&data_dir)
            .env("KASPA_DISABLE_STEALTH_POLICY", "1")
            .stdout(Stdio::from(log_file))
            .stderr(Stdio::from(stderr_file));

        if let Some(seed) = seed_port {
            command.arg("--connect").arg(format!("127.0.0.1:{seed}"));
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
        Err(format!(
            "kaspad node {id} did not become ready on gRPC port {rpc_port}; last error: {last_error}\n{log}"
        )
        .into())
    }

    async fn peer_count(&self) -> Result<usize, Box<dyn Error>> {
        Ok(self.client.get_connected_peer_info().await?.peer_info.len())
    }

    async fn wait_for_daa_score(&self, expected: u64) -> Result<bool, Box<dyn Error>> {
        for _ in 0..CONDITION_TIMEOUT_ATTEMPTS {
            if self.client.get_block_dag_info().await?.virtual_daa_score >= expected {
                return Ok(true);
            }
            sleep(POLL_INTERVAL).await;
        }
        Ok(false)
    }

    async fn mine_blocks(&self, address: &Address, count: u64) -> Result<Vec<Hash>, Box<dyn Error>> {
        let mut mined = Vec::with_capacity(count as usize);

        for _ in 0..count {
            let before = self.client.get_block_dag_info().await?.virtual_daa_score;
            let template = self.client.get_block_template(address.clone(), vec![]).await?;
            let header: Header = (&template.block.header).try_into()?;
            let block_hash = header.hash;

            self.client.submit_block(template.block, false).await?;

            let mut accepted = false;
            for _ in 0..CONDITION_TIMEOUT_ATTEMPTS {
                let dag = self.client.get_block_dag_info().await?;
                if dag.tip_hashes.contains(&block_hash) || dag.virtual_daa_score > before {
                    accepted = true;
                    break;
                }
                sleep(Duration::from_millis(25)).await;
            }

            if !accepted {
                return Err(format!("node {} did not accept mined block {block_hash}", self.id).into());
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
                script_public_key: entry.utxo_entry.script_public_key.script().to_vec(),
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
                !utxo.is_coinbase || utxo.block_daa_score.saturating_add(COINBASE_MATURITY) <= virtual_daa_score
            })
            .collect())
    }

    async fn submit_transaction(&self, transaction: &Transaction) -> Result<Hash, Box<dyn Error>> {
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

    async fn wait_for_output(
        &self,
        address: &Address,
        transaction_id: Hash,
        amount: u64,
    ) -> Result<Option<UtxoInfo>, Box<dyn Error>> {
        for _ in 0..CONDITION_TIMEOUT_ATTEMPTS {
            if let Some(output) = self
                .get_utxos_by_address(address)
                .await?
                .into_iter()
                .find(|utxo| utxo.transaction_id == transaction_id && utxo.amount >= amount)
            {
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
        let binary = kaspad_bin();
        assert!(binary.is_file(), "kaspad binary is required for Docker E2E: {}", binary.display());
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

    async fn wait_for_peers_at_daa(&self) -> Result<bool, Box<dyn Error>> {
        let expected = self.nodes[0].client.get_block_dag_info().await?.virtual_daa_score;
        for node in self.nodes.iter().skip(1) {
            if !node.wait_for_daa_score(expected).await? {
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
            TransactionInput::new(
                TransactionOutpoint { transaction_id: utxo.transaction_id, index: utxo.index },
                vec![],
                0,
                1,
            )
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
        .map(|utxo| {
            UtxoEntry::new(
                utxo.amount,
                ScriptPublicKey::new(0, utxo.script_public_key.clone().into()),
                utxo.block_daa_score,
                utxo.is_coinbase,
            )
        })
        .collect::<Vec<_>>();
    let mut mutable = MutableTransaction::with_entries(transaction, utxo_entries);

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

async fn fund_wallet(
    network: &TestNetwork,
    address: &Address,
) -> Result<Vec<UtxoInfo>, Box<dyn Error>> {
    network.nodes[0].mine_blocks(address, COINBASE_MATURITY + 10).await?;
    assert!(network.wait_for_peers_at_daa().await?, "peer nodes did not synchronize the funding chain");
    let utxos = network.nodes[0].get_spendable_utxos(address).await?;
    assert!(!utxos.is_empty(), "mined coinbase outputs did not mature");
    Ok(utxos)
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
    let utxos = fund_wallet(&network, &wallet.address).await?;
    let amount = 1_000_000_000;
    let transaction = wallet.create_transaction(utxos, &recipient.address, amount, 100_000)?;
    let transaction_id = network.nodes[0].submit_transaction(&transaction).await?;
    assert_eq!(transaction_id, transaction.id(), "RPC returned a different transaction ID");

    assert!(
        network.nodes[1].wait_for_mempool(transaction_id).await?,
        "exact ML-DSA transaction did not reach the peer mempool"
    );

    let mined = network.nodes[0].mine_blocks(&wallet.address, 1).await?;
    assert_eq!(mined.len(), 1);
    assert!(
        network.nodes[1].wait_for_daa_score(network.nodes[0].client.get_block_dag_info().await?.virtual_daa_score).await?,
        "peer did not synchronize the mined transaction block"
    );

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

    let mldsa_utxos = fund_wallet(&network, &mldsa_sender.address).await?;
    let schnorr_utxos = fund_wallet(&network, &schnorr_sender.address).await?;
    let amount = 1_000_000_000;

    let mldsa_transaction = mldsa_sender.create_transaction(mldsa_utxos, &mldsa_recipient.address, amount, 100_000)?;
    let schnorr_transaction = schnorr_sender.create_transaction(schnorr_utxos, &schnorr_recipient.address, amount, 100_000)?;
    let mldsa_id = network.nodes[0].submit_transaction(&mldsa_transaction).await?;
    let schnorr_id = network.nodes[0].submit_transaction(&schnorr_transaction).await?;
    assert_eq!(mldsa_id, mldsa_transaction.id());
    assert_eq!(schnorr_id, schnorr_transaction.id());

    assert!(network.nodes[1].wait_for_mempool(mldsa_id).await?, "ML-DSA transaction did not reach the peer mempool");
    assert!(network.nodes[1].wait_for_mempool(schnorr_id).await?, "Schnorr transaction did not reach the peer mempool");

    let mined = network.nodes[0].mine_blocks(&mldsa_sender.address, 1).await?;
    assert_eq!(mined.len(), 1);
    let seed_daa = network.nodes[0].client.get_block_dag_info().await?.virtual_daa_score;
    assert!(network.nodes[1].wait_for_daa_score(seed_daa).await?, "peer did not synchronize the mixed transaction block");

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
    let utxos = fund_wallet(&network, &wallet.address).await?;
    let amount = 1_000_000_000;
    let transaction = wallet.create_transaction(utxos, &recipient.address, amount, 100_000)?;
    let transaction_id = network.nodes[0].submit_transaction(&transaction).await?;
    assert_eq!(transaction_id, transaction.id());

    for (index, peer) in network.nodes.iter().enumerate().skip(1) {
        assert!(
            peer.wait_for_mempool(transaction_id).await?,
            "exact ML-DSA transaction did not reach peer node {}",
            index + 1
        );
    }
    network.mark_completed();
    Ok(())
}
