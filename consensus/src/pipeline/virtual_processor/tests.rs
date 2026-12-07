use crate::{
    consensus::test_consensus::TestConsensus,
    model::{
        services::reachability::ReachabilityService,
        stores::{
            utxo_multisets::{UtxoMultisetsStore, UtxoMultisetsStoreReader},
            utxo_set::UtxoSetStore,
            virtual_state::{VirtualStateStore, VirtualStateStoreReader},
        },
    },
};
use kaspa_consensus_core::{
    BlockHashSet,
    api::ConsensusApi,
    block::{Block, BlockTemplate, MutableBlock, TemplateBuildMode, TemplateTransactionSelector},
    blockhash,
    blockstatus::BlockStatus,
    coinbase::MinerData,
    config::{ConfigBuilder, params::MAINNET_PARAMS},
    constants::{MAX_TX_IN_SEQUENCE_NUM, TX_VERSION},
    muhash::MuHashExtensions,
    subnets::SUBNETWORK_ID_NATIVE,
    tx::{ScriptPublicKey, ScriptVec, Transaction, TransactionInput, TransactionOutpoint, TransactionOutput, UtxoEntry},
};
use kaspa_hashes::Hash;
use std::{collections::VecDeque, sync::Arc, thread::JoinHandle};

struct OnetimeTxSelector {
    txs: Option<Vec<Transaction>>,
}

impl OnetimeTxSelector {
    fn new(txs: Vec<Transaction>) -> Self {
        Self { txs: Some(txs) }
    }
}

impl TemplateTransactionSelector for OnetimeTxSelector {
    fn select_transactions(&mut self) -> Vec<Transaction> {
        self.txs.take().unwrap()
    }

    fn reject_selection(&mut self, _tx_id: kaspa_consensus_core::tx::TransactionId) {
        unimplemented!()
    }

    fn is_successful(&self) -> bool {
        true
    }
}

struct TestContext {
    consensus: TestConsensus,
    join_handles: Vec<JoinHandle<()>>,
    miner_data: MinerData,
    simulated_time: u64,
    current_templates: VecDeque<BlockTemplate>,
    current_tips: BlockHashSet,
}

impl Drop for TestContext {
    fn drop(&mut self) {
        self.consensus.shutdown(std::mem::take(&mut self.join_handles));
    }
}

impl TestContext {
    fn new(consensus: TestConsensus) -> Self {
        let join_handles = consensus.init();
        let genesis_hash = consensus.params().genesis.hash;
        let simulated_time = consensus.params().genesis.timestamp;
        Self {
            consensus,
            join_handles,
            miner_data: new_miner_data(),
            simulated_time,
            current_templates: Default::default(),
            current_tips: BlockHashSet::from_iter([genesis_hash]),
        }
    }

    pub fn build_block_template_row(&mut self, nonces: impl Iterator<Item = usize>) -> &mut Self {
        for nonce in nonces {
            self.simulated_time += self.consensus.params().target_time_per_block();
            self.current_templates.push_back(self.build_block_template(nonce as u64, self.simulated_time));
        }
        self
    }

    pub fn assert_row_parents(&mut self) -> &mut Self {
        for t in self.current_templates.iter() {
            assert_eq!(self.current_tips, BlockHashSet::from_iter(t.block.header.direct_parents().iter().copied()));
        }
        self
    }

    pub async fn validate_and_insert_row(&mut self) -> &mut Self {
        self.current_tips.clear();
        while let Some(t) = self.current_templates.pop_front() {
            self.current_tips.insert(t.block.header.hash);
            self.validate_and_insert_block(t.block.to_immutable()).await;
        }
        self
    }
    pub async fn build_and_insert_row_with_transactions(&mut self, transactions: Vec<Vec<Transaction>>) -> Vec<Hash> {
        let parents = self.current_tips.iter().copied().collect::<Vec<_>>();
        let mut blocks = Vec::with_capacity(transactions.len());
        for (nonce, txs) in transactions.into_iter().enumerate() {
            self.simulated_time += self.consensus.params().target_time_per_block();
            let mut block =
                self.consensus.build_utxo_valid_block_with_parents(blockhash::NONE, parents.clone(), self.miner_data.clone(), txs);
            block.header.timestamp = self.simulated_time;
            block.header.nonce = nonce as u64;
            block.header.finalize();
            blocks.push(block);
        }

        self.current_tips.clear();
        let mut hashes = Vec::with_capacity(blocks.len());
        for block in blocks {
            let hash = block.header.hash;
            self.validate_and_insert_block(block.to_immutable()).await;
            self.current_tips.insert(hash);
            hashes.push(hash);
        }
        hashes
    }

    pub async fn build_and_insert_disqualified_chain(&mut self, mut parents: Vec<Hash>, len: usize) -> Hash {
        // The chain will be disqualified since build_block_with_parents builds utxo-invalid blocks
        for _ in 0..len {
            self.simulated_time += self.consensus.params().target_time_per_block();
            let b = self.build_block_with_parents(parents, 0, self.simulated_time);
            parents = vec![b.header.hash];
            self.validate_and_insert_block(b.to_immutable()).await;
        }
        parents[0]
    }

    pub fn build_block_template(&self, nonce: u64, timestamp: u64) -> BlockTemplate {
        let mut t = self
            .consensus
            .build_block_template(
                self.miner_data.clone(),
                Box::new(OnetimeTxSelector::new(Default::default())),
                TemplateBuildMode::Standard,
            )
            .unwrap();
        t.block.header.timestamp = timestamp;
        t.block.header.nonce = nonce;
        t.block.header.finalize();
        t
    }

    pub fn build_block_with_parents(&self, parents: Vec<Hash>, nonce: u64, timestamp: u64) -> MutableBlock {
        let mut b = self.consensus.build_block_with_parents_and_transactions(blockhash::NONE, parents, Default::default());
        b.header.timestamp = timestamp;
        b.header.nonce = nonce;
        b.header.finalize(); // This overrides the NONE hash we passed earlier with the actual hash
        b
    }

    pub async fn validate_and_insert_block(&mut self, block: Block) -> &mut Self {
        let status = self.consensus.validate_and_insert_block(block).virtual_state_task.await.unwrap();
        assert!(status.has_block_body());
        self
    }

    pub fn assert_tips(&mut self) -> &mut Self {
        assert_eq!(BlockHashSet::from_iter(self.consensus.get_tips().into_iter()), self.current_tips);
        self
    }

    pub fn assert_tips_num(&mut self, expected_num: usize) -> &mut Self {
        assert_eq!(BlockHashSet::from_iter(self.consensus.get_tips().into_iter()).len(), expected_num);
        self
    }

    pub fn assert_virtual_parents_subset(&mut self) -> &mut Self {
        assert!(self.consensus.get_virtual_parents().is_subset(&self.current_tips));
        self
    }

    pub fn assert_valid_utxo_tip(&mut self) -> &mut Self {
        // Assert that at least one body tip was resolved with valid UTXO
        assert!(self.consensus.body_tips().iter().copied().any(|h| self.consensus.block_status(h) == BlockStatus::StatusUTXOValid));
        self
    }
}

#[tokio::test]
async fn template_mining_sanity_test() {
    let config = ConfigBuilder::new(MAINNET_PARAMS).skip_proof_of_work().build();
    let mut ctx = TestContext::new(TestConsensus::new(&config));
    let rounds = 10;
    let width = 3;
    for _ in 0..rounds {
        ctx.build_block_template_row(0..width)
            .assert_row_parents()
            .validate_and_insert_row()
            .await
            .assert_tips()
            .assert_virtual_parents_subset()
            .assert_valid_utxo_tip();
    }
}

#[tokio::test]
async fn antichain_merge_test() {
    let config = ConfigBuilder::new(MAINNET_PARAMS)
        .skip_proof_of_work()
        .edit_consensus_params(|p| {
            p.max_block_parents = 4;
            p.mergeset_size_limit = 10;
        })
        .build();

    let mut ctx = TestContext::new(TestConsensus::new(&config));

    // Build a large 32-wide antichain
    ctx.build_block_template_row(0..32)
        .validate_and_insert_row()
        .await
        .assert_tips()
        .assert_virtual_parents_subset()
        .assert_valid_utxo_tip();

    // Mine a long enough chain s.t. the antichain is fully merged
    for _ in 0..32 {
        ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
    }
    ctx.assert_tips_num(1);
}

#[tokio::test]
async fn merged_reward_queries_use_actual_coinbase_accounting() {
    // Exercise the same payout script across several blue/red siblings, both
    // with a positive subsidy and with zero subsidy (no coinbase output).
    for subsidy in [0, MAINNET_PARAMS.pre_deflationary_phase_base_subsidy] {
        let config = ConfigBuilder::new(MAINNET_PARAMS)
            .skip_proof_of_work()
            .edit_consensus_params(|p| {
                p.blockrate.ghostdag_k = 1;
                p.blockrate.max_block_parents = 4;
                p.blockrate.mergeset_size_limit = 10;
                p.pre_deflationary_phase_base_subsidy = subsidy;
            })
            .build();
        let mut ctx = TestContext::new(TestConsensus::new(&config));
        ctx.build_block_template_row(0..3).validate_and_insert_row().await.assert_tips();
        let siblings = ctx.current_tips.clone();

        ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
        let merger = ctx.consensus.get_sink();
        let ghostdag = ctx.consensus.get_ghostdag_data(merger).unwrap();
        assert!(!ghostdag.mergeset_reds.is_empty(), "fixture must contain a red block");
        let block = ctx.consensus.get_block(merger).unwrap();
        let own_red = if subsidy == 0 {
            assert!(block.transactions[0].outputs.is_empty());
            0
        } else {
            block.transactions[0].outputs.last().unwrap().value
        };

        let mut blue_total = 0u64;
        for sibling in siblings {
            let merged = ctx.consensus.get_merged_block_context(sibling).unwrap().unwrap();
            assert_eq!(merged.merging_chain_block_hash, merger);
            assert_eq!(ctx.consensus.get_current_block_color(sibling), Some(merged.is_blue));
            if merged.is_blue {
                blue_total += ctx.consensus.get_merged_blue_reward(sibling, merger).unwrap();
            } else {
                assert!(ctx.consensus.get_merged_blue_reward(sibling, merger).is_err());
            }
        }
        assert_eq!(blue_total + own_red, block.transactions[0].outputs.iter().map(|out| out.value).sum::<u64>());
        assert!(ctx.consensus.get_merged_block_context(merger).unwrap().is_none());

        ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
        let accepting = ctx.consensus.get_sink();
        let captured_context = ctx.consensus.get_merged_block_context(merger).unwrap().unwrap();
        assert_eq!(captured_context.merging_chain_block_hash, accepting);
        let accepting_block = ctx.consensus.get_block(accepting).unwrap();
        let blue_reward = accepting_block.transactions[0].outputs.first().map_or(0, |out| out.value);
        let expected = blue_reward + own_red;
        assert_eq!(ctx.consensus.get_merged_blue_reward(merger, accepting).unwrap(), expected);
        assert_eq!(captured_context.merging_chain_block_hash, accepting);

        if subsidy > 0 {
            // Retain the old merge context while a longer valid competing chain becomes selected.
            let mut tip = ctx.consensus.params().genesis.hash;
            for tag in 1..=12u8 {
                let next = Hash::from_bytes([tag; 32]);
                let status = ctx.consensus.add_empty_utxo_valid_block_with_parents(next, vec![tip]).await.unwrap();
                assert!(status.has_block_body());
                tip = next;
            }
            assert_eq!(ctx.consensus.get_sink(), tip);
            assert!(!ctx.consensus.is_chain_block(merger).unwrap());
            assert!(
                ctx.consensus.get_merged_block_context(merger).unwrap().is_none(),
                "the current chain must no longer expose the captured merger context"
            );
            assert_eq!(
                ctx.consensus.get_merged_blue_reward(merger, captured_context.merging_chain_block_hash).unwrap(),
                expected,
                "reward calculation must use the merger captured before the reorg"
            );
        }
    }
}

#[tokio::test]
async fn merged_reward_queries_preserve_omitted_blue_output_positions_and_distinct_fees() {
    let config = ConfigBuilder::new(MAINNET_PARAMS)
        .skip_proof_of_work()
        .edit_consensus_params(|p| {
            p.blockrate.ghostdag_k = 3;
            p.blockrate.max_block_parents = 4;
            p.blockrate.mergeset_size_limit = 10;
            p.blockrate.coinbase_maturity = 0;
            p.pre_deflationary_phase_base_subsidy = 0;
        })
        .build();
    let mut ctx = TestContext::new(TestConsensus::new(&config));
    let payout_script = ScriptPublicKey::new(0, ScriptVec::from_slice(&[0x51]));
    ctx.miner_data = MinerData::new(payout_script.clone(), vec![]);

    let funding = (1..=2u8)
        .map(|tag| {
            let outpoint = TransactionOutpoint::new(Hash::from_bytes([tag; 32]), 0);
            let entry = UtxoEntry::new(1_000_000, payout_script.clone(), config.genesis.daa_score, false);
            (outpoint, entry)
        })
        .collect::<Vec<_>>();
    seed_test_utxos(&ctx.consensus, &funding);

    let siblings = ctx
        .build_and_insert_row_with_transactions(vec![
            vec![],
            vec![fee_transaction(&config.params, funding[0].0, &funding[0].1, 17, &payout_script)],
            vec![fee_transaction(&config.params, funding[1].0, &funding[1].1, 31, &payout_script)],
        ])
        .await;
    ctx.assert_tips_num(3);
    ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();

    let merger = ctx.consensus.get_sink();
    let ghostdag = ctx.consensus.get_ghostdag_data(merger).unwrap();
    assert_eq!(ghostdag.mergeset_blues.len(), siblings.len());
    assert!(siblings.iter().all(|hash| ghostdag.mergeset_blues.contains(hash)));
    assert!(ghostdag.mergeset_reds.is_empty());

    let coinbase = &ctx.consensus.get_block(merger).unwrap().transactions[0];
    assert_eq!(coinbase.outputs.len(), 2, "the zero-reward first blue must have no output");
    assert!(coinbase.outputs.iter().all(|output| output.script_public_key == payout_script));
    let mut output_values = coinbase.outputs.iter().map(|output| output.value).collect::<Vec<_>>();
    output_values.sort_unstable();
    assert_eq!(output_values, vec![17u64, 31]);

    let mut queried_total = 0;
    for (hash, expected) in siblings.iter().zip([0u64, 17, 31]) {
        let context = ctx.consensus.get_merged_block_context(*hash).unwrap().unwrap();
        assert!(context.is_blue);
        assert_eq!(context.merging_chain_block_hash, merger);
        let actual = ctx.consensus.get_merged_blue_reward(*hash, merger).unwrap();
        assert_eq!(actual, expected);
        queried_total += actual;
    }
    assert_eq!(queried_total, coinbase.outputs.iter().map(|output| output.value).sum::<u64>());
}

#[tokio::test]
async fn merged_reward_queries_include_zero_and_positive_selected_parent_red_aggregates() {
    for with_fees in [false, true] {
        let config = ConfigBuilder::new(MAINNET_PARAMS)
            .skip_proof_of_work()
            .edit_consensus_params(|p| {
                p.blockrate.ghostdag_k = 1;
                p.blockrate.max_block_parents = 4;
                p.blockrate.mergeset_size_limit = 10;
                p.blockrate.coinbase_maturity = 0;
                p.pre_deflationary_phase_base_subsidy = 0;
            })
            .build();
        let mut ctx = TestContext::new(TestConsensus::new(&config));
        let payout_script = ScriptPublicKey::new(0, ScriptVec::from_slice(&[0x51]));
        ctx.miner_data = MinerData::new(payout_script.clone(), vec![]);

        let funding = (1..=3u8)
            .map(|tag| {
                let outpoint = TransactionOutpoint::new(Hash::from_bytes([tag; 32]), 0);
                let entry = UtxoEntry::new(1_000_000, payout_script.clone(), config.genesis.daa_score, false);
                (outpoint, entry)
            })
            .collect::<Vec<_>>();
        if with_fees {
            seed_test_utxos(&ctx.consensus, &funding);
        }

        let transactions = if with_fees {
            vec![
                vec![fee_transaction(&config.params, funding[0].0, &funding[0].1, 11, &payout_script)],
                vec![fee_transaction(&config.params, funding[1].0, &funding[1].1, 23, &payout_script)],
                vec![fee_transaction(&config.params, funding[2].0, &funding[2].1, 37, &payout_script)],
            ]
        } else {
            vec![vec![], vec![], vec![]]
        };
        let siblings = ctx.build_and_insert_row_with_transactions(transactions).await;
        ctx.assert_tips_num(3);
        ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();

        let merger = ctx.consensus.get_sink();
        let ghostdag = ctx.consensus.get_ghostdag_data(merger).unwrap();
        assert!(!ghostdag.mergeset_reds.is_empty(), "fixture must contain red blocks");
        let fees: [u64; 3] = if with_fees { [11, 23, 37] } else { [0, 0, 0] };
        let fee_by_hash = siblings.iter().copied().zip(fees).collect::<std::collections::HashMap<_, _>>();
        let expected_red = ghostdag.mergeset_reds.iter().map(|hash| fee_by_hash[hash]).sum::<u64>();
        let merging_coinbase = &ctx.consensus.get_block(merger).unwrap().transactions[0];
        let actual_red = if expected_red == 0 { 0 } else { merging_coinbase.outputs.last().unwrap().value };
        assert_eq!(actual_red, expected_red);
        if expected_red == 0 {
            assert!(merging_coinbase.outputs.is_empty());
        } else {
            assert!(merging_coinbase.outputs.iter().all(|output| output.script_public_key == payout_script));
        }

        // Capture the merger context, then query it after a child block accepts the selected parent.
        ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
        let accepting = ctx.consensus.get_sink();
        let captured = ctx.consensus.get_merged_block_context(merger).unwrap().unwrap();
        assert!(captured.is_blue);
        assert_eq!(captured.merging_chain_block_hash, accepting);
        assert_eq!(ctx.consensus.get_merged_blue_reward(merger, accepting).unwrap(), expected_red);
    }
}

#[tokio::test]
async fn basic_utxo_disqualified_test() {
    kaspa_core::log::try_init_logger("info");
    let config = ConfigBuilder::new(MAINNET_PARAMS)
        .skip_proof_of_work()
        .edit_consensus_params(|p| {
            p.max_block_parents = 4;
            p.mergeset_size_limit = 10;
        })
        .build();

    let mut ctx = TestContext::new(TestConsensus::new(&config));

    // Mine a valid chain
    for _ in 0..10 {
        ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
    }

    // Get current sink
    let sink = ctx.consensus.get_sink();

    // Mine a longer disqualified chain
    let disqualified_tip = ctx.build_and_insert_disqualified_chain(vec![config.genesis.hash], 20).await;

    assert_ne!(sink, disqualified_tip);
    assert_eq!(sink, ctx.consensus.get_sink());
    assert_eq!(BlockHashSet::from_iter([sink, disqualified_tip]), BlockHashSet::from_iter(ctx.consensus.get_tips().into_iter()));
    assert!(!ctx.consensus.get_virtual_parents().contains(&disqualified_tip));
}

#[tokio::test]
async fn double_search_disqualified_test() {
    // TODO: add non-coinbase transactions and concurrency in order to complicate the test

    kaspa_core::log::try_init_logger("info");
    let config = ConfigBuilder::new(MAINNET_PARAMS)
        .skip_proof_of_work()
        .edit_consensus_params(|p| {
            p.max_block_parents = 4;
            p.mergeset_size_limit = 10;
            p.min_difficulty_window_size = p.difficulty_window_size;
        })
        .build();
    let mut ctx = TestContext::new(TestConsensus::new(&config));

    // Mine 3 valid blocks over genesis
    ctx.build_block_template_row(0..3)
        .validate_and_insert_row()
        .await
        .assert_tips()
        .assert_virtual_parents_subset()
        .assert_valid_utxo_tip();

    // Mark the one expected to remain on virtual chain
    let original_sink = ctx.consensus.get_sink();

    // Find the roots to be used for the disqualified chains
    let mut virtual_parents = ctx.consensus.get_virtual_parents();
    assert!(virtual_parents.remove(&original_sink));
    let mut iter = virtual_parents.into_iter();
    let root_1 = iter.next().unwrap();
    let root_2 = iter.next().unwrap();
    assert_eq!(iter.next(), None);

    // Mine a valid chain
    for _ in 0..10 {
        ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
    }

    // Get current sink
    let sink = ctx.consensus.get_sink();

    assert!(ctx.consensus.reachability_service().is_chain_ancestor_of(original_sink, sink));

    // Mine a long disqualified chain
    let disqualified_tip_1 = ctx.build_and_insert_disqualified_chain(vec![root_1], 30).await;

    // And another shorter disqualified chain
    let disqualified_tip_2 = ctx.build_and_insert_disqualified_chain(vec![root_2], 20).await;

    assert_eq!(ctx.consensus.get_block_status(root_1), Some(BlockStatus::StatusUTXOValid));
    assert_eq!(ctx.consensus.get_block_status(root_2), Some(BlockStatus::StatusUTXOValid));

    assert_ne!(sink, disqualified_tip_1);
    assert_ne!(sink, disqualified_tip_2);
    assert_eq!(sink, ctx.consensus.get_sink());
    assert_eq!(
        BlockHashSet::from_iter([sink, disqualified_tip_1, disqualified_tip_2]),
        BlockHashSet::from_iter(ctx.consensus.get_tips().into_iter())
    );
    assert!(!ctx.consensus.get_virtual_parents().contains(&disqualified_tip_1));
    assert!(!ctx.consensus.get_virtual_parents().contains(&disqualified_tip_2));

    // Mine a long enough valid chain s.t. both disqualified chains are fully merged
    for _ in 0..30 {
        ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
    }
    ctx.assert_tips_num(1);
}

fn seed_test_utxos(consensus: &TestConsensus, utxos: &[(TransactionOutpoint, UtxoEntry)]) {
    let genesis = consensus.params().genesis.hash;
    let mut multiset = consensus.utxo_multisets_store.get(genesis).unwrap();
    for (outpoint, entry) in utxos {
        multiset.add_utxo(outpoint, entry);
    }

    {
        let stores = consensus.virtual_stores();
        let mut stores = stores.write();
        stores.utxo_set.write_many(utxos).unwrap();
        let mut virtual_state = (*stores.state.get().unwrap()).clone();
        virtual_state.multiset = multiset.clone();
        stores.state.set(Arc::new(virtual_state)).unwrap();
    }

    consensus.utxo_multisets_store.delete(genesis).unwrap();
    consensus.utxo_multisets_store.insert(genesis, multiset).unwrap();
}

fn fee_transaction(
    params: &kaspa_consensus_core::config::params::Params,
    outpoint: TransactionOutpoint,
    entry: &UtxoEntry,
    fee: u64,
    script: &ScriptPublicKey,
) -> Transaction {
    assert!(fee > 0 && fee < entry.amount);
    let tx = Transaction::new(
        TX_VERSION,
        vec![TransactionInput::new(outpoint, vec![], MAX_TX_IN_SEQUENCE_NUM, 0)],
        vec![TransactionOutput::new(entry.amount - fee, script.clone())],
        0,
        SUBNETWORK_ID_NATIVE,
        0,
        vec![],
    );
    let populated = kaspa_consensus_core::tx::PopulatedTransaction::new(&tx, vec![entry.clone()]);
    let storage_mass = kaspa_consensus_core::mass::MassCalculator::new_with_consensus_params(params)
        .calc_contextual_masses(&populated)
        .expect("test fee transaction must have a contextual storage mass")
        .storage_mass;
    tx.set_mass(storage_mass);
    tx
}

fn new_miner_data() -> MinerData {
    let secp = secp256k1::Secp256k1::new();
    let mut rng = rand::thread_rng();
    let (_sk, pk) = secp.generate_keypair(&mut rng);
    let script = ScriptVec::from_slice(&pk.serialize());
    MinerData::new(ScriptPublicKey::new(0, script), vec![])
}

// RQ01 research-only trace. This isolated test does not alter consensus rules.
fn rq01_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut s, "{byte:02x}").unwrap();
    }
    s
}

fn rq01_key(outpoint: &TransactionOutpoint) -> Vec<u8> {
    let mut bytes = outpoint.transaction_id.as_bytes().to_vec();
    bytes.extend(outpoint.index.to_le_bytes());
    bytes
}

fn rq01_record(outpoint: &TransactionOutpoint, entry: &UtxoEntry) -> String {
    let mut bytes = rq01_key(outpoint);
    bytes.extend(entry.block_daa_score.to_le_bytes());
    bytes.extend(entry.amount.to_le_bytes());
    bytes.push(u8::from(entry.is_coinbase));
    bytes.extend(entry.script_public_key.version().to_le_bytes());
    let script = entry.script_public_key.script();
    bytes.extend((script.len() as u64).to_le_bytes());
    bytes.extend(script);
    rq01_hex(&bytes)
}

fn rq01_records<'a>(records: impl Iterator<Item = (&'a TransactionOutpoint, &'a UtxoEntry)>) -> Vec<String> {
    let mut rows: Vec<_> = records.map(|(o, e)| rq01_record(o, e)).collect();
    rows.sort_unstable();
    rows
}

fn rq01_rebuild(records: &kaspa_consensus_core::utxo::utxo_collection::UtxoCollection) -> Hash {
    let mut acc = kaspa_muhash::MuHash::new();
    for (outpoint, entry) in records {
        acc.add_utxo(outpoint, entry);
    }
    acc.finalize()
}

fn rq01_capture(ctx: &TestContext) -> (Hash, serde_json::Value) {
    let stores = ctx.consensus.virtual_stores();
    let view = stores.read();
    let state = view.state.get().unwrap();
    let records: kaspa_consensus_core::utxo::utxo_collection::UtxoCollection = view
        .utxo_set
        .iterator()
        .map(|r| {
            let (o, e) = r.unwrap();
            (o, e.as_ref().clone())
        })
        .collect();
    let rebuilt = rq01_rebuild(&records);
    let root = state.multiset.clone().finalize();
    assert_eq!(root, rebuilt);
    let sink = state.ghostdag_data.selected_parent;
    (sink, serde_json::json!({
        "sink": sink.to_string(),
        "native_root": root.to_string(),
        "rebuilt_root": rebuilt.to_string(),
        "remove": rq01_records(state.utxo_diff.remove.iter()),
        "add": rq01_records(state.utxo_diff.add.iter()),
        "records": rq01_records(records.iter()),
    }))
}

#[tokio::test]
#[ignore = "isolated RQ01 research trace, no new required gate"]
async fn rq01_native_dag_trace() {
    use crate::model::stores::utxo_diffs::UtxoDiffsStoreReader;
    use kaspa_consensus_core::utxo::utxo_collection::UtxoCollection;
    use std::collections::{HashMap, HashSet};

    let config = ConfigBuilder::new(MAINNET_PARAMS)
        .skip_proof_of_work()
        .edit_consensus_params(|p| {
            p.blockrate.ghostdag_k = 1;
            p.blockrate.max_block_parents = 4;
            p.blockrate.mergeset_size_limit = 10;
            p.blockrate.coinbase_maturity = 0;
        })
        .build();
    let mut ctx = TestContext::new(TestConsensus::new(&config));
    let script = ScriptPublicKey::new(0, ScriptVec::from_slice(&[0x51]));
    ctx.miner_data = MinerData::new(script.clone(), vec![]);
    let genesis = ctx.consensus.params().genesis.hash;
    // Existing test-only seeding mechanism; not a claim of public-genesis validity or PQ spend.
    let funding: Vec<_> = (1..=2u8).map(|tag| {
        (TransactionOutpoint::new(Hash::from_bytes([tag; 32]), 0),
         UtxoEntry::new(1_000_000, script.clone(), config.genesis.daa_score, false))
    }).collect();
    seed_test_utxos(&ctx.consensus, &funding);
    let base: UtxoCollection = funding.iter().cloned().collect();
    assert_eq!(ctx.consensus.utxo_multisets_store.get(genesis).unwrap().finalize(), rq01_rebuild(&base));
    let mut observations = vec![rq01_capture(&ctx)];

    let a = fee_transaction(&config.params, funding[0].0, &funding[0].1, 11, &script);
    let b = fee_transaction(&config.params, funding[0].0, &funding[0].1, 23, &script);
    let independent = fee_transaction(&config.params, funding[1].0, &funding[1].1, 37, &script);
    let conflict_ids = [a.id(), b.id()];
    let independent_id = independent.id();
    ctx.build_and_insert_row_with_transactions(vec![vec![a], vec![b], vec![independent]]).await;
    ctx.assert_tips_num(3);
    ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
    let merger = ctx.consensus.get_sink();
    let ghostdag = ctx.consensus.get_ghostdag_data(merger).unwrap();
    assert!(!ghostdag.mergeset_reds.is_empty());
    let accepted = ctx.consensus.get_block_acceptance_data(merger).unwrap();
    let ids: HashSet<_> = accepted.iter().flat_map(|m| m.accepted_transactions.iter().map(|a| a.transaction_id)).collect();
    assert_eq!(conflict_ids.iter().filter(|id| ids.contains(*id)).count(), 1);
    assert!(ids.contains(&independent_id));
    observations.push(rq01_capture(&ctx));
    ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
    observations.push(rq01_capture(&ctx));

    // Same explicit competing-chain pattern as existing merged-reward/reorg regression.
    let mut tip = genesis;
    for tag in 1..=12u8 {
        let next = Hash::from_bytes([tag; 32]);
        let status = ctx.consensus.add_empty_utxo_valid_block_with_parents(next, vec![tip]).await.unwrap();
        assert!(status.has_block_body());
        tip = next;
        observations.push(rq01_capture(&ctx));
    }
    assert_eq!(ctx.consensus.get_sink(), tip);
    assert!(!ctx.consensus.is_chain_block(merger).unwrap());

    // Export only native UTXO-valid selected-parent paths (lazy-computed other tips are not required).
    let mut seen = HashSet::from([genesis]);
    let mut order = Vec::new();
    for (sink, _) in &observations {
        let mut current = *sink;
        let mut path = Vec::new();
        while !seen.contains(&current) {
            path.push(current);
            current = ctx.consensus.get_ghostdag_data(current).unwrap().selected_parent;
        }
        for hash in path.into_iter().rev() {
            assert!(seen.insert(hash));
            order.push(hash);
        }
    }
    let mut states = HashMap::from([(genesis, base.clone())]);
    let mut rows = Vec::new();
    for hash in order {
        assert_eq!(ctx.consensus.block_status(hash), BlockStatus::StatusUTXOValid);
        let parent = ctx.consensus.get_ghostdag_data(hash).unwrap().selected_parent;
        let block = ctx.consensus.get_block(hash).unwrap();
        let diff = ctx.consensus.utxo_diffs_store.get(hash).unwrap();
        let mut live = states.get(&parent).unwrap().clone();
        for (o, e) in &diff.remove {
            assert_eq!(live.remove(o).as_ref(), Some(e));
        }
        for (o, e) in &diff.add {
            assert!(live.insert(*o, e.clone()).is_none());
        }
        let rebuilt = rq01_rebuild(&live);
        let stored = ctx.consensus.utxo_multisets_store.get(hash).unwrap().finalize();
        assert_eq!(rebuilt, stored);
        assert_eq!(stored, block.header.utxo_commitment);
        assert!(states.insert(hash, live).is_none());

        let mut accepted_txs = Vec::new();
        for item in ctx.consensus.get_block_acceptance_data(hash).unwrap().iter() {
            let source = ctx.consensus.get_block(item.block_hash).unwrap();
            for tx_ref in &item.accepted_transactions {
                let tx = &source.transactions[tx_ref.index_within_block as usize];
                assert_eq!(tx.id(), tx_ref.transaction_id);
                accepted_txs.push(serde_json::json!({
                    "source_block": item.block_hash.to_string(),
                    "source_index": tx_ref.index_within_block,
                    "id": rq01_hex(&tx.id().as_bytes()),
                    "coinbase": tx.is_coinbase(),
                    "inputs": tx.inputs.iter().map(|i| rq01_hex(&rq01_key(&i.previous_outpoint))).collect::<Vec<_>>(),
                    "outputs": tx.outputs.iter().map(|o| serde_json::json!({
                        "amount": o.value,
                        "version": o.script_public_key.version(),
                        "script": rq01_hex(o.script_public_key.script()),
                    })).collect::<Vec<_>>(),
                }));
            }
        }
        let groups = if hash == merger {
            vec![conflict_ids.iter().map(|id| rq01_hex(&id.as_bytes())).collect::<Vec<_>>()]
        } else { Vec::new() };
        rows.push(serde_json::json!({
            "hash": hash.to_string(), "parent": parent.to_string(), "daa_score": block.header.daa_score,
            "header_root": block.header.utxo_commitment.to_string(), "store_root": stored.to_string(), "rebuilt_root": rebuilt.to_string(),
            "remove": rq01_records(diff.remove.iter()), "add": rq01_records(diff.add.iter()),
            "accepted": accepted_txs, "conflict_groups": groups,
        }));
    }
    assert!(rows.len() >= 12);
    let trace = serde_json::json!({
        "schema": "rq01-dag-trace-v1",
        "source": "native TestConsensus / seeded MAINNET_PARAMS / PoW skipped / research only",
        "base": {"hash": genesis.to_string(), "records": rq01_records(base.iter())},
        "blocks": rows,
        "observations": observations.into_iter().map(|(_, obs)| obs).collect::<Vec<_>>(),
    });
    let path = std::env::var_os("RQ01_TRACE").expect("research output path");
    std::fs::write(path, serde_json::to_vec_pretty(&trace).unwrap()).unwrap();
}

#[tokio::test]
#[ignore = "isolated RQ01 receiver integrity research, not a release gate"]
async fn rq01_native_receiver_integrity() {
    use kaspa_consensus_core::errors::pruning::PruningImportError;
    use kaspa_muhash::MuHash;

    let config = ConfigBuilder::new(MAINNET_PARAMS).skip_proof_of_work().build();
    let ctx = TestContext::new(TestConsensus::new(&config));
    let c = &ctx.consensus;
    let pp = c.pruning_point();
    assert_eq!(pp, c.params().genesis.hash);
    let initial = rq01_capture(&ctx);
    let script = ScriptPublicKey::new(0, ScriptVec::from_slice(&[0x51]));
    let key = |i| TransactionOutpoint::new(Hash::from_bytes([77; 32]), i);
    let old = UtxoEntry::new(100, script.clone(), 10, false);
    let updated = UtxoEntry::new(100, script, 11, false);

    // Exercise real import append and RocksDB overwrite, not just a model map.
    for same_page in [false, true] {
        for same_value in [false, true] {
            c.clear_pruning_utxo_set();
            let last = if same_value { old.clone() } else { updated.clone() };
            let first = (key(0), old.clone());
            let second = (key(0), last.clone());
            let mut received = MuHash::new();
            if same_page {
                c.append_imported_pruning_point_utxos(&[first, second], &mut received);
            } else {
                c.append_imported_pruning_point_utxos(&[first], &mut received);
                c.append_imported_pruning_point_utxos(&[second], &mut received);
            }
            c.append_imported_pruning_point_utxos(&[], &mut received);
            let rows = c.get_pruning_point_utxos(pp, None, 10, false).unwrap();
            assert_eq!(rows, vec![(key(0), last)]);
            let mut persisted = MuHash::new();
            persisted.add_utxo(&rows[0].0, &rows[0].1);
            assert_ne!(received.clone().finalize(), persisted.finalize(),
                       "duplicate incoming multiplicity differs from stored map");
            assert!(matches!(
                c.import_pruning_point_utxo_set(pp, received),
                Err(PruningImportError::ImportedMultisetHashMismatch(_, _))
            ), "wrong authentic genesis root must be rejected");
            assert!(!c.is_pruning_utxoset_stable());
            assert_eq!(rq01_capture(&ctx), initial, "wrong root must not modify virtual state");
        }
    }

    // Real byte-ordered pagination: little-endian key order differs from numerical index order.
    // Padded fixed-width keys and their canonical zero-trimmed representations have the same order.
    c.clear_pruning_utxo_set();
    let mut incoming = MuHash::new();
    let records: Vec<_> = [2, 257, 0, 1, 256].into_iter()
        .map(|i| (key(i), old.clone())).collect();
    c.append_imported_pruning_point_utxos(&records, &mut incoming);
    let rows = c.get_pruning_point_utxos(pp, None, 20, false).unwrap();
    assert_eq!(rows.iter().map(|(o, _)| o.index).collect::<Vec<_>>(), vec![0, 256, 1, 257, 2]);
    let mut rebuilt = MuHash::new();
    for (o, e) in &rows { rebuilt.add_utxo(o, e); }
    assert_eq!(rebuilt.finalize(), incoming.finalize());

    let first = c.get_pruning_point_utxos(pp, None, 2, false).unwrap();
    let second = c.get_pruning_point_utxos(pp, Some(first[1].0), 2, true).unwrap();
    let third = c.get_pruning_point_utxos(pp, Some(second[1].0), 2, true).unwrap();
    assert_eq!([first, second, third].concat(), rows);

    // Synthetic missing cursor: current seek + unconditional skip discards next existing key.
    let absent = key(512);
    let unskipped = c.get_pruning_point_utxos(pp, Some(absent), 1, false).unwrap();
    let skipped = c.get_pruning_point_utxos(pp, Some(absent), 1, true).unwrap();
    assert_eq!(unskipped[0].0, key(1));
    assert_eq!(skipped[0].0, key(257));

    // A direct read returns data even with stable=false; not evidence of a reachable peer race.
    assert!(!c.is_pruning_utxoset_stable());
    c.clear_pruning_utxo_set();
    assert!(c.get_pruning_point_utxos(pp, None, 2, false).unwrap().is_empty());
    assert_eq!(rq01_capture(&ctx), initial);
    println!("RQ01_NATIVE_RECEIVER duplicate_cases=4 wrong_root_rejected=4 unchanged_virtual=4 byte_order=PASS pagination=PASS missing_cursor_observed=1 unstable_read_observed=1 empty_terminal=PASS");
}
