use crate::{
    consensus::test_consensus::TestConsensus,
    model::{
        services::reachability::ReachabilityService,
        stores::{
            utxo_multisets::{UtxoMultisetsStore, UtxoMultisetsStoreReader},
            utxo_set::UtxoSetStore,
            virtual_state::{UtxoCommitment, VirtualStateStore, VirtualStateStoreReader},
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

mod emission;
mod quhash;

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

/// The first block after a long IBD finds the acceptance cursor far behind the sink. Only the most
/// recent chain blocks may be read, or the transactions of the whole gap would be loaded into memory.
#[tokio::test]
async fn accepted_transactions_query_reads_a_bounded_chain_suffix() {
    const LIMIT: usize = 10;
    let config = ConfigBuilder::new(MAINNET_PARAMS)
        .skip_proof_of_work()
        .edit_consensus_params(|p| {
            p.blockrate.mergeset_size_limit = LIMIT as u64;
            p.blockrate.coinbase_maturity = 0;
        })
        .build();
    let mut ctx = TestContext::new(TestConsensus::new(&config));
    let payout_script = ScriptPublicKey::new(0, ScriptVec::from_slice(&[0x51]));
    ctx.miner_data = MinerData::new(payout_script.clone(), vec![]);
    let outpoint = TransactionOutpoint::new(Hash::from_bytes([1; 32]), 0);
    let entry = UtxoEntry::new(1_000_000, payout_script.clone(), config.genesis.daa_score, false);
    seed_test_utxos(&ctx.consensus, &[(outpoint, entry.clone())]);

    let start = ctx.consensus.get_sink();
    let transaction = fee_transaction(&config.params, outpoint, &entry, 17, &payout_script);
    ctx.build_and_insert_row_with_transactions(vec![vec![transaction.clone()]]).await;
    let accepted_since_start = |ctx: &TestContext| {
        let (_, _, transactions) = ctx.consensus.get_virtual_accepted_transactions([Some(start), None]).unwrap();
        transactions.iter().map(Transaction::id).collect::<Vec<_>>()
    };

    // The next chain block accepts the transaction, and stays within the limit for LIMIT - 1 more blocks.
    for _ in 0..LIMIT {
        ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
        assert_eq!(accepted_since_start(&ctx), vec![transaction.id()]);
    }
    ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
    assert!(accepted_since_start(&ctx).is_empty());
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

    let start = ctx.consensus.get_sink();
    let transactions = [
        fee_transaction(&config.params, funding[0].0, &funding[0].1, 17, &payout_script),
        fee_transaction(&config.params, funding[1].0, &funding[1].1, 31, &payout_script),
    ];
    let expected_ids = BlockHashSet::from_iter(transactions.iter().map(Transaction::id));
    let siblings =
        ctx.build_and_insert_row_with_transactions(vec![vec![], vec![transactions[0].clone()], vec![transactions[1].clone()]]).await;
    ctx.assert_tips_num(3);
    let sink = ctx.consensus.get_sink();
    // At this point both transactions are accepted by virtual, even without a new chain block.
    let (_, _, virtual_transactions) = ctx.consensus.get_virtual_accepted_transactions([Some(sink), None]).unwrap();
    assert_eq!(virtual_transactions.len(), expected_ids.len());
    assert_eq!(BlockHashSet::from_iter(virtual_transactions.iter().map(Transaction::id)), expected_ids);

    ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();

    let merger = ctx.consensus.get_sink();
    let (reported_sink, _, chain_transactions) = ctx.consensus.get_virtual_accepted_transactions([Some(start), None]).unwrap();
    assert_eq!(reported_sink, merger);
    assert_eq!(chain_transactions.len(), expected_ids.len());
    assert_eq!(BlockHashSet::from_iter(chain_transactions.iter().map(Transaction::id)), expected_ids);
    let (_, _, already_processed) = ctx.consensus.get_virtual_accepted_transactions([Some(merger), None]).unwrap();
    assert!(already_processed.is_empty());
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
        virtual_state.utxo_commitment = UtxoCommitment::MuHash(multiset.clone());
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
