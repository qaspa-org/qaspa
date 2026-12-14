//! The controlled plan of Python test_accepted_state_db.py / test_recovery_db.py (#55 befb5a13) as typed getBlocks
//! blocks, stored through the real raw unit, and a node stand-in that answers V2 selected-chain deltas from a
//! selected chain the test chooses. All chain data is synthetic.
#![allow(dead_code)]

use super::TestDb;
use super::chain::{CORPUS_ADDRESS, block, h, hex_of};
use kaspa_rpc_core::{
    RpcAddress, RpcBlock, RpcBlueWorkType, RpcHash, RpcScriptClass, RpcScriptPublicKey, RpcSubnetworkId, RpcTransaction,
    RpcTransactionInput, RpcTransactionOutpoint, RpcTransactionOutput, RpcTransactionOutputVerboseData, RpcTransactionVerboseData,
};
use simply_kaspa_database::client::KaspaDbClient;
use simply_kaspa_indexer::blocks::fetch_blocks::SourceLost;
use simply_kaspa_indexer::blocks::process_blocks::RawCluster;
use simply_kaspa_indexer::virtual_chain::fetch_virtual_chain::{AcceptingBlock, ChainAnswer, ChainDelta, ChainSource};
use simply_kaspa_mapping::mapper::KaspaDbMapper;
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const GENESIS: u8 = 100;
// transactions
pub const CB1: u8 = 51;
pub const PAY: u8 = 52;
pub const SPEND: u8 = 53;
pub const CONFLICT: u8 = 54;
pub const LATE: u8 = 55;
pub const ANCIENT: u8 = 99;
pub const NONSTD: u8 = 56;
pub const JUNK: u8 = 57;
pub const NOWHERE: u8 = 98;
// blocks (DAA in `plan`): B1..B5, competing B3b/B3c/B4b, B2dup repeats pay
pub const B1: u8 = 1;
pub const B2: u8 = 2;
pub const B3: u8 = 3;
pub const B4: u8 = 4;
pub const B5: u8 = 5;
pub const B3B: u8 = 13;
pub const B3C: u8 = 23;
pub const B4B: u8 = 14;
pub const B2DUP: u8 = 12;
pub const B6: u8 = 6;
pub const B7: u8 = 7;
// addresses
pub const MINER: u8 = 201;
pub const ALICE: u8 = 202;
pub const BOB: u8 = 203;
pub const CAROL: u8 = 204;
pub const DAVE: u8 = 205;

/// A compact PQ address of the PQ devnet (prefix and version of the Core corpus address, payload `[n; 32]`).
pub fn address(n: u8) -> String {
    let base = RpcAddress::try_from(CORPUS_ADDRESS).unwrap();
    RpcAddress::new(base.prefix, base.version, &[n; 32]).to_string()
}

pub fn ptx(id: u8, outputs: &[(u64, u8)], inputs: &[(u8, u32)], coinbase: bool) -> RpcTransaction {
    RpcTransaction {
        version: 0,
        inputs: inputs
            .iter()
            .map(|(t, i)| RpcTransactionInput {
                previous_outpoint: RpcTransactionOutpoint { transaction_id: h(*t), index: *i },
                signature_script: vec![0xab; 64],
                sequence: 0,
                sig_op_count: 1,
                verbose_data: None,
            })
            .collect(),
        outputs: outputs
            .iter()
            .map(|(value, a)| RpcTransactionOutput {
                value: *value,
                script_public_key: RpcScriptPublicKey::from_vec(1, vec![*a; 32]),
                verbose_data: Some(RpcTransactionOutputVerboseData {
                    script_public_key_type: RpcScriptClass::PubKeyMLDSAHash,
                    script_public_key_address: RpcAddress::try_from(address(*a).as_str()).unwrap(),
                }),
            })
            .collect(),
        lock_time: 0,
        subnetwork_id: RpcSubnetworkId::from_byte(if coinbase { 1 } else { 0 }),
        gas: 0,
        payload: if coinbase { vec![0xc0, id] } else { vec![] },
        mass: 0,
        verbose_data: Some(RpcTransactionVerboseData {
            transaction_id: h(id),
            hash: h(id.wrapping_add(100)),
            compute_mass: 1000,
            block_hash: h(0),
            block_time: 1_700_000_000_000,
        }),
    }
}

/// Block `n` at `daa` (also blue score and blue work) with selected parent `parent`.
pub fn pblock(n: u8, daa: u64, parent: u8, txs: Vec<RpcTransaction>) -> RpcBlock {
    let mut b = block(n, &[parent], txs);
    b.header.daa_score = daa;
    b.header.blue_score = daa;
    b.header.blue_work = RpcBlueWorkType::from_u64(daa);
    b.header.timestamp = 1_700_000_000_000 + daa;
    b
}

/// B1 mines cb1 (50,000 to the miner), accepted by B2. pay (in B2) sends 30,000 to alice and 19,000 change, accepted
/// by B3. spend (B4) sends alice's output on to bob (29,000); conflict (B4b) spends the same output to carol. B3b/B3c
/// compete with B3. late (B5) spends an output from before the indexed history. B2dup includes pay again. B6 has an
/// output without an address (Python `NONSTANDARD`) next to one to alice; B7 (child of B3) holds junk, spending an
/// output that never existed.
pub fn plan() -> HashMap<u8, RpcBlock> {
    let cb1 = ptx(CB1, &[(50_000, MINER)], &[], true);
    let pay = ptx(PAY, &[(30_000, ALICE), (19_000, MINER)], &[(CB1, 0)], false);
    let spend = ptx(SPEND, &[(29_000, BOB)], &[(PAY, 0)], false);
    let conflict = ptx(CONFLICT, &[(29_500, CAROL)], &[(PAY, 0)], false);
    let late = ptx(LATE, &[(10_000, DAVE)], &[(ANCIENT, 0)], false);
    let mut nonstd = ptx(NONSTD, &[(5, ALICE), (7, ALICE)], &[], false);
    nonstd.outputs[0].script_public_key = RpcScriptPublicKey::from_vec(0, vec![0x6a]);
    nonstd.outputs[0].verbose_data = None;
    let junk = ptx(JUNK, &[(1, CAROL)], &[(NOWHERE, 0)], false);
    // every block has a coinbase of its own (a body always holds one); only cb1 is accepted in this plan
    let own = |n: u8| ptx(150 + n % 100, &[(1, MINER)], &[], true);
    HashMap::from([
        (B1, pblock(B1, 1, GENESIS, vec![cb1])),
        (B2, pblock(B2, 2, B1, vec![own(B2), pay.clone()])),
        (B3, pblock(B3, 3, B2, vec![own(B3)])),
        (B4, pblock(B4, 4, B3, vec![own(B4), spend])),
        (B5, pblock(B5, 5, B4, vec![own(B5), late])),
        (B3B, pblock(B3B, 3, B2, vec![own(B3B)])),
        (B3C, pblock(B3C, 3, B2, vec![own(B3C)])),
        (B4B, pblock(B4B, 4, B3, vec![own(B4B), conflict])),
        (B2DUP, pblock(B2DUP, 2, B1, vec![own(B2DUP), pay])),
        (B6, pblock(B6, 6, B5, vec![own(B6), nonstd])),
        (B7, pblock(B7, 4, B3, vec![own(B7), junk])),
    ])
}

pub fn mapper() -> KaspaDbMapper {
    use clap::Parser;
    KaspaDbMapper::new(simply_kaspa_cli::cli_args::CliArgs::parse_from(["indexer"]))
}

/// The bound identity of a genesis-backed index starting at GENESIS (as `initialize_chain_identity` writes it).
pub async fn bind(db: &TestDb) {
    super::set_vars(
        &db.pool,
        &[
            ("network_name", "test"),
            ("history_start_hash", &hex_of(GENESIS)),
            ("history_from_genesis", "true"),
            ("expected_genesis_hash", &hex_of(GENESIS)),
        ],
    )
    .await;
}

/// A migrated, bound database and its writer (lock held, so writes are fenced).
pub async fn bound() -> (TestDb, KaspaDbClient) {
    let db = TestDb::new(Some(4)).await;
    bind(&db).await;
    let mut w = KaspaDbClient::new(&db.url, 4).await.unwrap();
    w.hold_writer_lock().await.unwrap();
    (db, w)
}

/// Store plan blocks through the real raw unit (one cluster).
pub async fn ingest(w: &KaspaDbClient, names: &[u8]) {
    let (plan, m, mut cluster) = (plan(), mapper(), RawCluster::default());
    for n in names {
        cluster.add_block(&m, &plan[n]).unwrap();
    }
    cluster.commit(w, w.epoch()).await.unwrap();
}

/// The durable acceptance cursor: the last applied chain block, else the bound history start.
pub async fn cursor(db: &TestDb) -> String {
    sqlx::query_scalar(
        "SELECT coalesce((SELECT value FROM vars WHERE key = 'vspc_last_start_hash'), \
         (SELECT value FROM vars WHERE key = 'history_start_hash'))",
    )
    .fetch_one(&db.pool)
    .await
    .unwrap()
}

pub fn accepted(items: &[(u8, &[u8])], removed: &[u8]) -> ChainDelta {
    let plan = plan();
    ChainDelta {
        removed: removed.iter().map(|n| hex_of(*n)).collect(),
        added: items.iter().map(|(b, _)| hex_of(*b)).collect(),
        accepted: items
            .iter()
            .map(|(b, txs)| AcceptingBlock {
                hash: hex_of(*b),
                transactions: txs.iter().map(|t| (hex_of(*t), payload(&plan, *t))).collect(),
            })
            .collect(),
        malformed: false,
    }
}

/// The payload V2 Full serves for a plan transaction (gRPC: always bytes).
fn payload(plan: &HashMap<u8, RpcBlock>, id: u8) -> Option<Vec<u8>> {
    plan.values()
        .flat_map(|b| &b.transactions)
        .find(|t| t.verbose_data.as_ref().unwrap().transaction_id == h(id))
        .map(|t| t.payload.clone())
}

/// Node stand-in: the selected chain it currently follows, answering deltas like `calculate_chain_path` (removed: from
/// the start down the selected parents to the chain; added: the chain after that block).
pub struct PlanNode {
    pub chain: Vec<(u8, Vec<u8>)>,
    pub asked: Vec<RpcHash>,
    /// The history start the index is bound to (GENESIS, or a pruning point of a partial history).
    pub start: u8,
}

impl PlanNode {
    pub fn new() -> PlanNode {
        PlanNode { chain: vec![], asked: vec![], start: GENESIS }
    }

    pub fn select(&mut self, chain: &[(u8, &[u8])]) {
        self.chain = chain.iter().map(|(b, txs)| (*b, txs.to_vec())).collect();
    }

    pub fn delta(&self, start: u8) -> ChainDelta {
        let plan = plan();
        let mut on_chain = vec![self.start];
        on_chain.extend(self.chain.iter().map(|(b, _)| *b));
        let (mut removed, mut cur) = (vec![], start);
        while !on_chain.contains(&cur) {
            removed.push(cur);
            let parent = plan[&cur].verbose_data.as_ref().unwrap().selected_parent_hash;
            cur = parent.as_bytes()[0];
        }
        let at = on_chain.iter().position(|b| *b == cur).unwrap();
        let added: Vec<(u8, &[u8])> = self.chain[at..].iter().map(|(b, t)| (*b, t.as_slice())).collect();
        accepted(&added, &removed)
    }
}

impl ChainSource for PlanNode {
    async fn chain_from(&mut self, start: RpcHash) -> Result<ChainAnswer, SourceLost> {
        self.asked.push(start);
        Ok(Ok(self.delta(start.as_bytes()[0])))
    }
}

/// Monetary and acceptance state as plain values (Python `state()`/`snapshot()`).
#[derive(Debug, PartialEq, Eq, Clone)]
pub struct State {
    pub utxos: BTreeMap<(String, i32), (String, i64, bool, i64)>,
    pub spent: BTreeMap<(String, i32), (String, i32)>,
    pub accepted: BTreeMap<String, (String, i64, i64)>,
    pub history: BTreeMap<(String, String, bool), (i64, i64, i64)>,
    pub chain_blocks: BTreeSet<String>,
    pub cursor: Option<String>,
    pub balances: BTreeMap<String, i64>,
}

pub async fn state(db: &TestDb) -> State {
    let p = &db.pool;
    let utxos: Vec<(String, i32, String, i64, bool, i64)> =
        sqlx::query_as("SELECT transaction_id, output_index, address, amount, is_coinbase, block_daa_score FROM utxos")
            .fetch_all(p)
            .await
            .unwrap();
    let spent: Vec<(String, i32, String, i32)> =
        sqlx::query_as("SELECT transaction_id, output_index, spending_tx_id, spending_input_index FROM tx_outputs WHERE is_spent")
            .fetch_all(p)
            .await
            .unwrap();
    let accepted: Vec<(String, String, i64, i64)> = sqlx::query_as(
        "SELECT transaction_id, accepting_block_hash, accepting_block_blue_score, accepting_block_time FROM transactions WHERE is_accepted",
    )
    .fetch_all(p)
    .await
    .unwrap();
    let history: Vec<(String, String, bool, i64, i64, i64)> =
        sqlx::query_as("SELECT address, transaction_id, is_input, amount, block_daa_score, block_time FROM address_tx")
            .fetch_all(p)
            .await
            .unwrap();
    let chain_blocks = sqlx::query_scalar("SELECT hash FROM blocks WHERE is_chain_block").fetch_all(p).await.unwrap();
    let cursor = sqlx::query_scalar("SELECT value FROM vars WHERE key = 'vspc_last_start_hash'").fetch_optional(p).await.unwrap();
    let mut balances = BTreeMap::new();
    for u in &utxos {
        *balances.entry(u.2.clone()).or_insert(0) += u.3;
    }
    State {
        utxos: utxos.into_iter().map(|u| ((u.0, u.1), (u.2, u.3, u.4, u.5))).collect(),
        spent: spent.into_iter().map(|s| ((s.0, s.1), (s.2, s.3))).collect(),
        accepted: accepted.into_iter().map(|a| (a.0, (a.1, a.2, a.3))).collect(),
        history: history.into_iter().map(|a| ((a.0, a.1, a.2), (a.3, a.4, a.5))).collect(),
        chain_blocks: chain_blocks.into_iter().collect(),
        cursor,
        balances,
    }
}

pub async fn var(db: &TestDb, key: &str) -> Option<String> {
    sqlx::query_scalar("SELECT value FROM vars WHERE key = $1").bind(key).fetch_optional(&db.pool).await.unwrap()
}

/// `index_incomplete_reason`, "" when absent (Python reads None/"" alike for a fresh index).
pub async fn incomplete(db: &TestDb) -> String {
    var(db, "index_incomplete_reason").await.unwrap_or_default()
}
