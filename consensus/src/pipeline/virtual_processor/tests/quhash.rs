//! Synthetic PoW and accelerated maturity. All spends still use real script
//! validation and rewards from the compiled zero-distribution genesis.
use super::*;
use kaspa_consensus_core::{
    config::{Config, params::PqProfile},
    quhash::hash_utxo,
};
use kaspa_database::prelude::StoreResultExt;
use kaspa_quhash::{Cursor, Event, frame_root, link_frame};
use kaspa_quhash_store::{ActiveFrameStoreReader, BlockQueueStore};
use kaspa_txscript::pay_to_pq_commitment;

fn config(profile: PqProfile, workers: usize) -> Config {
    let mut config = ConfigBuilder::new(profile.params())
        .skip_proof_of_work()
        .edit_consensus_params(|params| {
            params.blockrate.coinbase_maturity = 2;
            params.min_difficulty_window_size = params.difficulty_window_size;
        })
        .build();
    config.perf.virtual_processor_num_threads = workers;
    config
}

#[tokio::test]
async fn testnet3_templates_and_validation_use_only_quhash() {
    let config = config(PqProfile::Testnet3, 1);
    let mut ctx = TestContext::new(TestConsensus::dag_fixture(&config));
    ctx.miner_data = MinerData::new(pay_to_pq_commitment(&[41; 32]), vec![]);
    let processor = ctx.consensus.virtual_processor().clone();
    let virtual_root = || {
        let state = processor.virtual_stores.read().state.get().unwrap();
        let UtxoCommitment::QuHash(hash) = &state.utxo_commitment else { panic!("expected a QuHash virtual state") };
        *hash
    };
    let mut sink = config.genesis.hash;
    assert_eq!(virtual_root(), Cursor::initial().commitment());
    assert_eq!(processor.block_queue_store.block_cursor(sink).unwrap(), Cursor::initial());
    assert!(processor.utxo_multisets_store.get(sink).optional().unwrap().is_none());
    let mut expected = Cursor::initial();

    // Each block commits to its past. The coinbase first appears in the next template.
    for _ in 0..10 {
        let root = expected.commitment();
        assert_eq!(virtual_root(), root);
        ctx.build_block_template_row(0..1);
        let block = &ctx.current_templates[0].block;
        assert_eq!(block.header.version, crate::constants::BLOCK_VERSION);
        assert_eq!(block.header.utxo_commitment, root);
        assert_eq!(ctx.build_block_template(1, ctx.simulated_time).block.header.utxo_commitment, root);
        sink = block.header.hash;
        let coinbase = block.transactions[0].clone();
        ctx.validate_and_insert_row().await.assert_valid_utxo_tip();
        assert_eq!(ctx.consensus.get_sink(), sink);
        assert_eq!(processor.block_queue_store.block_cursor(sink).unwrap(), expected);
        assert!(processor.utxo_multisets_store.get(sink).optional().unwrap().is_none());

        let daa_score = processor.virtual_stores.read().state.get().unwrap().daa_score;
        let events = coinbase_events(&coinbase, daa_score);
        if !events.is_empty() {
            expected.tail_hash = link_frame(&expected.tail_hash, events.len(), &frame_root(&events).unwrap());
            expected.next_seq += 1;
            expected.frame_count += 1;
            expected.length += events.len() as u64;
        }
    }

    let cursor = processor.block_queue_store.block_cursor(sink).unwrap();
    assert!(cursor.length > 0);
    let mut bad = ctx.build_block_template(0, ctx.simulated_time + config.target_time_per_block()).block;
    bad.header.utxo_commitment = Hash::from(42u64);
    bad.header.finalize();
    let hash = bad.header.hash;
    ctx.validate_and_insert_block(bad.to_immutable()).await;
    assert_eq!(ctx.consensus.block_status(hash), BlockStatus::StatusDisqualifiedFromChain);
    assert_eq!(ctx.consensus.get_sink(), sink);
    assert_eq!(virtual_root(), expected.commitment());
    assert!(processor.block_queue_store.block_cursor(hash).optional().unwrap().is_none());
    assert_eq!(processor.block_queue_store.block_cursor(sink).unwrap(), cursor);
    let active_frames = processor.active_frame_store.read();
    assert_eq!(active_frames.active_tail(cursor.next_seq - 1).unwrap(), cursor.tail_hash);
    assert!(active_frames.active_tail(cursor.next_seq).optional().unwrap().is_none());
}

fn creation(tx: &Transaction, index: u32, score: u64) -> Event {
    let output = &tx.outputs[index as usize];
    let entry = UtxoEntry::new(output.value, output.script_public_key.clone(), score, tx.is_coinbase());
    Event::create(tx.id(), hash_utxo(&TransactionOutpoint::new(tx.id(), index), &entry))
}

fn coinbase_events(tx: &Transaction, score: u64) -> Vec<Event> {
    assert!(tx.is_coinbase());
    (0..tx.outputs.len() as u32).map(|index| creation(tx, index, score)).collect()
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod signed {
    use super::*;
    use crate::model::stores::{acceptance_data::AcceptanceDataStoreReader, utxo_diffs::UtxoDiffsStoreReader};
    use kaspa_consensus_core::{
        hashing::sighash::pq_payment_signing_message_with_context, mass::MassCalculator, pq_payment::PqPaymentContext,
        tx::PopulatedTransaction,
    };
    use kaspa_mldsa::{PaymentKey, payment_commitment_for_suite};
    use kaspa_quhash::{EventKind, Hash384};
    use kaspa_quhash_store::{FrameDataStore, SpendSetStore};
    use kaspa_txscript::pq_signature_script_for_suite;

    type Funding = (TransactionOutpoint, UtxoEntry);

    async fn funded(profile: PqProfile, workers: usize) -> (TestContext, PaymentKey, Vec<Funding>) {
        let config = config(profile, workers);
        let key = PaymentKey::from_seed_for_suite(profile.payment_suite(), &[12; 32]).unwrap();
        let commitment = payment_commitment_for_suite(key.suite(), key.public_key().as_bytes()).unwrap();
        let mut ctx = TestContext::new(TestConsensus::dag_fixture(&config));
        ctx.miner_data = MinerData::new(pay_to_pq_commitment(&commitment), vec![]);
        for _ in 0..30 {
            ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
        }
        let score = ctx.consensus.virtual_processor().virtual_stores.read().state.get().unwrap().daa_score;
        let mut funds = ctx.consensus.get_virtual_utxos(None, 100, false);
        funds.retain(|(_, entry)| entry.is_coinbase && entry.block_daa_score + config.coinbase_maturity() <= score);
        funds.sort_by_key(|(_, entry)| std::cmp::Reverse(entry.block_daa_score));
        assert!(funds.len() >= 22);
        (ctx, key, funds)
    }

    fn payment(ctx: &TestContext, key: &PaymentKey, funding: &Funding, split: bool, tag: u8) -> Transaction {
        let params = ctx.consensus.params();
        let profile = params.validate_pq_profile().unwrap().unwrap();
        let script = &ctx.miner_data.script_public_key;
        let value = funding.1.amount - 20_000;
        let outputs = if split {
            vec![TransactionOutput::new(value / 2, script.clone()), TransactionOutput::new(value - value / 2, script.clone())]
        } else {
            vec![TransactionOutput::new(value, script.clone())]
        };
        let mut tx = Transaction::new(
            TX_VERSION,
            vec![TransactionInput::new(funding.0, vec![], MAX_TX_IN_SEQUENCE_NUM, 1)],
            outputs,
            0,
            SUBNETWORK_ID_NATIVE,
            0,
            vec![tag],
        );
        let populated = PopulatedTransaction::new(&tx, vec![funding.1.clone()]);
        let message = pq_payment_signing_message_with_context(&populated, 0, PqPaymentContext::from_profile(profile)).unwrap();
        let signature = key.sign(&message).unwrap();
        tx.inputs[0].signature_script =
            pq_signature_script_for_suite(key.suite(), signature.as_bytes(), key.public_key().as_bytes()).unwrap();
        tx.finalize();
        let populated = PopulatedTransaction::new(&tx, vec![funding.1.clone()]);
        tx.set_mass(MassCalculator::new_with_consensus_params(params).calc_contextual_masses(&populated).unwrap().storage_mass);
        tx
    }

    // Use a predetermined hash to make GHOSTDAG equal-work choices deterministic across thread counts.
    async fn insert(ctx: &mut TestContext, id: u64, parents: Vec<Hash>, txs: Vec<Transaction>) -> Block {
        let mut block = ctx.consensus.build_utxo_valid_block_with_parents(id.into(), parents, ctx.miner_data.clone(), txs);
        ctx.simulated_time += ctx.consensus.params().target_time_per_block();
        block.header.timestamp = ctx.simulated_time;
        let block = block.to_immutable();
        ctx.validate_and_insert_block(block.clone()).await;
        block
    }

    async fn check_frame_boundary(workers: usize, payments: usize, splits: usize, size: usize) -> Cursor {
        let (mut ctx, key, _) = funded(PqProfile::Testnet3, workers).await;
        for _ in 0..40 {
            ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
        }
        // The unforked chain has one reward per frame with distinct accepting
        // scores. Recover its FIFO from UTXOs independently of the queue stores.
        let mut funds = ctx.consensus.get_virtual_utxos(None, 100, false);
        funds.sort_by_key(|(_, entry)| entry.block_daa_score);
        let mut fifo = VecDeque::new();
        let mut tail = Cursor::initial().tail_hash;
        let mut tails = Vec::new();
        for (outpoint, entry) in &funds {
            let event = Event::create(outpoint.transaction_id, hash_utxo(outpoint, entry));
            tail = link_frame(&tail, 1, &frame_root(&[event]).unwrap());
            tails.push(tail);
            fifo.push_back(event);
        }
        let debits = &funds[50..50 + payments];
        let txs = debits.iter().enumerate().map(|(i, fund)| payment(&ctx, &key, fund, i < splits, i as u8)).collect();
        let base = ctx.consensus.get_sink();
        let body = insert(&mut ctx, 201, vec![base], txs).await;
        let processor = ctx.consensus.virtual_processor().clone();
        let state = processor.virtual_stores.read().state.get().unwrap();
        let mut expected = coinbase_events(&body.transactions[0], state.daa_score);
        for (tx, (outpoint, entry)) in body.transactions.iter().skip(1).zip(debits) {
            expected.push(Event::spend(outpoint.transaction_id, hash_utxo(outpoint, entry)));
            expected.extend(fifo.drain(..6));
            expected.extend((0..tx.outputs.len() as u32).map(|i| creation(tx, i, state.daa_score)));
        }
        assert_eq!(expected.len(), size);
        assert_eq!(state.utxo_diff.remove.len(), payments);
        assert_eq!(state.utxo_diff.add.len(), 1 + payments + splits);
        let cursor = Cursor {
            head_hash: tails[6 * payments - 1],
            tail_hash: link_frame(&tail, size, &frame_root(&expected).unwrap()),
            length: (fifo.len() + size) as u64,
            frame_count: (fifo.len() + 1) as u64,
            skip: 0,
            next_seq: (funds.len() + 1) as u64,
        };
        assert_eq!(state.utxo_commitment.hash(), cursor.commitment());
        let acceptor = insert(&mut ctx, 202, vec![body.hash()], vec![]).await;
        assert_eq!(ctx.consensus.get_sink(), acceptor.hash());
        assert_eq!(acceptor.header.utxo_commitment, cursor.commitment());
        assert_eq!(processor.block_queue_store.block_cursor(acceptor.hash()).unwrap(), cursor);
        assert_eq!(processor.frame_data_store.frame(cursor.next_seq - 1, cursor.tail_hash).unwrap().events(), expected);
        let active = processor.active_frame_store.read();
        tails.push(cursor.tail_hash);
        for (seq, expected) in tails.into_iter().enumerate() {
            assert_eq!(active.active_tail(seq as u64).unwrap(), expected);
        }
        cursor
    }

    #[tokio::test]
    async fn quhash_signed_frames_cross_page_boundary() {
        // One coinbase creation plus eight events per payment and one per split.
        for (payments, splits, size) in [(7, 6, 63), (7, 7, 64), (8, 0, 65)] {
            let sequential = check_frame_boundary(1, payments, splits, size).await;
            assert_eq!(sequential, check_frame_boundary(8, payments, splits, size).await);
        }
    }

    async fn spending_siblings() -> (TestContext, Vec<Hash384>) {
        let (mut ctx, key, funding) = funded(PqProfile::Testnet3, 8).await;
        let processor = ctx.consensus.virtual_processor().clone();
        let parent = ctx.consensus.get_sink();
        let mut previous = processor.virtual_stores.read().state.get().unwrap().utxo_commitment.hash();
        let mut spends = Vec::new();
        for (id, fund) in (1u64..=3).rev().zip(&funding) {
            let tx = payment(&ctx, &key, fund, false, id as u8);
            insert(&mut ctx, id, vec![parent], vec![tx]).await;
            assert_eq!(ctx.consensus.get_sink(), Hash::from(3u64));
            let stores = processor.virtual_stores.read();
            let state = stores.state.get().unwrap();
            spends.push(hash_utxo(&fund.0, &fund.1));
            assert_eq!(state.utxo_diff.remove.len(), spends.len());
            let root = state.utxo_commitment.hash();
            assert_ne!(root, previous);
            let seq = processor.block_queue_store.block_cursor(3u64.into()).unwrap().next_seq;
            assert!(processor.active_frame_store.read().active_tail(seq).optional().unwrap().is_none());
            assert!(stores.spend_set_store.is_spent_batch(&spends).all(|spent| !spent.unwrap()));
            previous = root;
        }
        (ctx, spends)
    }

    #[tokio::test]
    async fn quhash_queue_stays_at_sink_while_virtual_mergeset_grows() {
        let (mut ctx, spends) = spending_siblings().await;
        let processor = ctx.consensus.virtual_processor().clone();
        let expected = processor.virtual_stores.read().state.get().unwrap().utxo_commitment.hash();
        ctx.build_block_template_row(0..1);
        let header = &ctx.current_templates[0].block.header;
        assert_eq!(header.utxo_commitment, expected);
        let merge = header.hash;
        ctx.validate_and_insert_row().await;
        assert_eq!(ctx.consensus.get_sink(), merge);
        let stores = processor.virtual_stores.read();
        let cursor = processor.block_queue_store.block_cursor(merge).unwrap();
        assert_eq!(cursor.commitment(), expected);
        assert_eq!(processor.active_frame_store.read().active_tail(cursor.next_seq - 1).unwrap(), cursor.tail_hash);
        assert!(processor.frame_data_store.frame(cursor.next_seq - 1, cursor.tail_hash).is_ok());
        assert!(stores.spend_set_store.is_spent_batch(&spends).all(|spent| spent.unwrap()));
    }

    #[tokio::test]
    async fn quhash_double_search_disqualified_test() {
        let (mut ctx, spends) = spending_siblings().await;
        for _ in 0..10 {
            ctx.build_block_template_row(0..1).validate_and_insert_row().await.assert_valid_utxo_tip();
        }
        let sink = ctx.consensus.get_sink();
        let processor = ctx.consensus.virtual_processor().clone();
        let cursor = processor.block_queue_store.block_cursor(sink).unwrap();
        let active_tails = || {
            let active_frames = processor.active_frame_store.read();
            (0..cursor.next_seq).map(|seq| active_frames.active_tail(seq).unwrap()).collect::<Vec<_>>()
        };
        let original_tails = active_tails();
        for (sibling, spent) in [(2u64, spends[1]), (1u64, spends[2])] {
            let mut root = Hash::from(sibling);
            // Valid losing branch. Build descendants from its PoV, then change only
            // the final commitment when the new tip would beat the current sink.
            for n in 0..12 {
                let id = sibling * 20 + n;
                root = insert(&mut ctx, id, vec![root], vec![]).await.hash();
                assert_eq!(ctx.consensus.get_sink(), sink);
            }
            let mut bad =
                ctx.consensus.build_utxo_valid_block_with_parents(blockhash::NONE, vec![root], ctx.miner_data.clone(), vec![]);
            ctx.simulated_time += ctx.consensus.params().target_time_per_block();
            bad.header.timestamp = ctx.simulated_time;
            bad.header.utxo_commitment = 77u64.into();
            bad.header.finalize();
            let tip = bad.header.hash;
            ctx.validate_and_insert_block(bad.to_immutable()).await;
            assert_eq!(ctx.consensus.block_status(tip), BlockStatus::StatusDisqualifiedFromChain);
            assert_eq!(ctx.consensus.get_sink(), sink);
            assert_eq!(active_tails(), original_tails);
            let stores = processor.virtual_stores.read();
            assert!(processor.block_queue_store.block_cursor(tip).optional().unwrap().is_none());
            assert!(stores.spend_set_store.is_spent_batch(&spends).all(|spent| spent.unwrap()));
            let first_child = processor.block_queue_store.block_cursor((sibling * 20).into()).unwrap();
            let seq = first_child.next_seq - 1;
            let frame = processor.frame_data_store.frame(seq, first_child.tail_hash).unwrap();
            assert!(frame.events().iter().any(|event| event.kind() == EventKind::Spend && event.digest() == spent));
        }
    }

    // Competing same-work tips. The selected parent's spend of p must win
    // over B1's spend. B1 index two survives. B2 consumes its first output.
    async fn run_dag(profile: PqProfile, workers: usize) -> (Hash, Hash, Vec<Vec<u32>>) {
        let (mut ctx, key, funds) = funded(profile, workers).await;
        let base = ctx.consensus.get_sink();
        let processor = ctx.consensus.virtual_processor().clone();
        let p = &funds[0];
        let q = &funds[1];
        let winner = payment(&ctx, &key, p, false, 1);
        let loser = payment(&ctx, &key, p, false, 2);
        let split = payment(&ctx, &key, q, true, 3);
        let transient = TransactionOutpoint::new(split.id(), 0);
        let entry = UtxoEntry::new(split.outputs[0].value, split.outputs[0].script_public_key.clone(), 0, false);
        let child = payment(&ctx, &key, &(transient, entry), false, 4);
        let a1 = insert(&mut ctx, 41, vec![base], vec![]).await;
        let a2 = insert(&mut ctx, 42, vec![a1.hash()], vec![winner.clone()]).await;
        let b1 = insert(&mut ctx, 21, vec![base], vec![loser, split.clone()]).await;
        let b2 = insert(&mut ctx, 22, vec![b1.hash()], vec![child.clone()]).await;
        assert_eq!(ctx.consensus.get_sink(), a2.hash());
        let root = processor.virtual_stores.read().state.get().unwrap().utxo_commitment.hash();
        let merge = insert(&mut ctx, 51, vec![a2.hash(), b2.hash()], vec![]).await;
        assert_eq!(ctx.consensus.get_sink(), merge.hash());
        assert_eq!(merge.header.utxo_commitment, root);
        let acceptance = processor.acceptance_data_store.get(merge.hash()).unwrap();
        assert!(acceptance.iter().map(|b| b.block_hash).eq([a2.hash(), b1.hash(), b2.hash()]));
        let indices: Vec<Vec<u32>> =
            acceptance.iter().map(|block| block.accepted_transactions.iter().map(|tx| tx.index_within_block).collect()).collect();
        assert_eq!(indices, [vec![0, 1], vec![2], vec![1]]);
        assert!(acceptance.iter().flat_map(|b| b.accepted_transactions.iter().map(|e| e.transaction_id)).eq([
            a2.transactions[0].id(),
            winner.id(),
            split.id(),
            child.id()
        ]));
        let diff = processor.utxo_diffs_store.get(merge.hash()).unwrap();
        assert!(!diff.add.contains_key(&transient) && !diff.remove.contains_key(&transient));
        assert_eq!(diff.remove.len(), 2);
        assert_eq!(diff.remove[&p.0], p.1);
        assert_eq!(diff.remove[&q.0], q.1);
        let score = merge.header.daa_score;
        assert!(diff.add.values().all(|entry| entry.block_daa_score == score));
        if profile.uses_quhash() {
            // Replay a known, previously unspent parent history as a FIFO of
            // one-event reward frames. No production acceptance/rotation code.
            let parent = processor.block_queue_store.block_cursor(a2.hash()).unwrap();
            let active = processor.active_frame_store.read();
            let mut expected = coinbase_events(&a2.transactions[0], score);
            let mut inherited = parent.first_seq();
            for (fund, tx, index) in [(p, &winner, 0), (q, &split, 1)] {
                expected.push(Event::spend(fund.0.transaction_id, hash_utxo(&fund.0, &fund.1)));
                for _ in 0..6 {
                    let frame = processor.frame_data_store.frame(inherited, active.active_tail(inherited).unwrap()).unwrap();
                    assert_eq!(frame.events().len(), 1);
                    assert_eq!(frame.events()[0].kind(), EventKind::Create);
                    expected.push(frame.events()[0]);
                    inherited += 1;
                }
                expected.push(creation(tx, index, score));
            }
            expected.push(creation(&child, 0, score));
            let tail = link_frame(&parent.tail_hash, expected.len(), &frame_root(&expected).unwrap());
            let expected_cursor = Cursor {
                head_hash: active.active_tail(inherited - 1).unwrap(),
                tail_hash: tail,
                length: parent.length - 12 + expected.len() as u64,
                frame_count: parent.frame_count - 12 + 1,
                skip: 0,
                next_seq: parent.next_seq + 1,
            };
            assert_eq!(processor.block_queue_store.block_cursor(merge.hash()).unwrap(), expected_cursor);
            assert_eq!(root, expected_cursor.commitment());
            assert_eq!(active.active_tail(parent.next_seq).unwrap(), tail);
            assert_eq!(processor.frame_data_store.frame(parent.next_seq, tail).unwrap().events(), expected);
        } else {
            assert_eq!(processor.utxo_multisets_store.get(merge.hash()).unwrap().finalize(), root);
            assert!(processor.block_queue_store.block_cursor(merge.hash()).optional().unwrap().is_none());
        }
        let next = ctx.build_block_template(0, ctx.simulated_time + 100).block.header.utxo_commitment;
        (root, next, indices)
    }

    #[tokio::test]
    async fn muhash_quhash_mergeset_commitments_and_acceptance_test() {
        let legacy = run_dag(PqProfile::Testnet2, 1).await;
        let candidate = run_dag(PqProfile::Testnet3, 1).await;
        assert_eq!(candidate, run_dag(PqProfile::Testnet3, 8).await);
        assert_eq!(legacy.2, candidate.2);
        assert_ne!(legacy.0, candidate.0);
    }

    #[tokio::test]
    async fn quhash_partial_head_reorg_reopens_and_reattaches_cached_branch() {
        use crate::consensus::factory::configure_consensus_db;
        use kaspa_database::{prelude::ConnBuilder, utils::get_kaspa_tempdir};

        let profile = PqProfile::Testnet3;
        let directory = get_kaspa_tempdir().expect("failed to create test directory");
        let key = PaymentKey::from_seed_for_suite(profile.payment_suite(), &[52; 32]).unwrap();
        let commitment = payment_commitment_for_suite(key.suite(), key.public_key().as_bytes()).unwrap();
        let open = |fresh| {
            let mut config = config(profile, 1);
            config.process_genesis = fresh;
            let builder = ConnBuilder::default().with_db_path(directory.path().to_owned()).with_files_limit(10);
            let db = configure_consensus_db(builder, &config.params, fresh).build().unwrap();
            let (sender, _) = async_channel::unbounded();
            let mut ctx = TestContext::new(TestConsensus::quhash_dag_fixture(&config, Some(db), sender));
            ctx.miner_data = MinerData::new(pay_to_pq_commitment(&commitment), vec![]);
            ctx
        };

        let mut ctx = open(true);
        // Accept a single eight-output coinbase before the fork. A spend inspects
        // six entries, leaving a partially consumed oldest frame on either fork.
        ctx.build_block_template_row(0..8).validate_and_insert_row().await.assert_valid_utxo_tip();
        let parents = ctx.current_tips.iter().copied().collect();
        let merged = insert(&mut ctx, 11, parents, vec![]).await;
        let coinbase = &merged.transactions[0];
        assert_eq!(coinbase.outputs.len(), 8);
        let mut parent = merged.hash();
        for id in 12..=15 {
            parent = insert(&mut ctx, id, vec![parent], vec![]).await.hash();
        }
        let funds = ctx.consensus.get_virtual_utxos(None, 100, false);
        let funded = |index| funds.iter().find(|(outpoint, _)| *outpoint == TransactionOutpoint::new(coinbase.id(), index)).unwrap();
        let a = funded(7);
        let b = funded(6);
        let digests = [hash_utxo(&a.0, &a.1), hash_utxo(&b.0, &b.1)];
        let check = |ctx: &TestContext, id: u64, markers: [bool; 2]| {
            let processor = ctx.consensus.virtual_processor();
            assert_eq!(ctx.consensus.get_sink(), Hash::from(id));
            let cursor = processor.block_queue_store.block_cursor(id.into()).unwrap();
            assert_eq!(cursor.skip, 6);
            assert!(processor.virtual_stores.read().spend_set_store.is_spent_batch(&digests).map(Result::unwrap).eq(markers));
            assert_eq!(processor.active_frame_store.read().active_tail(cursor.next_seq - 1).unwrap(), cursor.tail_hash);
            cursor
        };

        let tx_a = payment(&ctx, &key, a, false, 11);
        let tx_b = payment(&ctx, &key, b, false, 22);
        insert(&mut ctx, 31, vec![parent], vec![tx_a]).await;
        insert(&mut ctx, 32, vec![31u64.into()], vec![]).await;
        let cursor_a = check(&ctx, 32, [true, false]);
        insert(&mut ctx, 41, vec![parent], vec![tx_b]).await;
        insert(&mut ctx, 42, vec![41u64.into()], vec![]).await;
        let cursor_b = check(&ctx, 42, [false, true]);
        assert_eq!(cursor_a.next_seq, cursor_b.next_seq);
        assert_ne!(cursor_a.tail_hash, cursor_b.tail_hash);
        let time = ctx.simulated_time;
        let template = ctx.build_block_template(0, time + 100).block.header;
        let expected_utxos = ctx.consensus.get_virtual_utxos(None, 100, false);
        drop(ctx);

        let mut ctx = open(false);
        ctx.simulated_time = time;
        assert_eq!(check(&ctx, 42, [false, true]), cursor_b);
        assert_eq!(ctx.consensus.get_virtual_utxos(None, 100, false), expected_utxos);
        let reopened = ctx.build_block_template(0, time + 100).block.header;
        assert_eq!(template.utxo_commitment, reopened.utxo_commitment);
        assert_eq!(template.accepted_id_merkle_root, reopened.accepted_id_merkle_root);

        // PoV construction must not publish its cached rewind. Only insertion
        // can make A's old tail active again, followed by A3's own tail.
        let mut a3 =
            ctx.consensus.build_utxo_valid_block_with_parents(33u64.into(), vec![32u64.into()], ctx.miner_data.clone(), vec![]);
        a3.header.timestamp = time + 100;
        assert_eq!(check(&ctx, 42, [false, true]), cursor_b);
        ctx.validate_and_insert_block(a3.to_immutable()).await;
        let cursor = check(&ctx, 33, [true, false]);
        assert_eq!(cursor.next_seq, cursor_a.next_seq + 1);
        let processor = ctx.consensus.virtual_processor();
        assert_eq!(processor.active_frame_store.read().active_tail(cursor_a.next_seq - 1).unwrap(), cursor_a.tail_hash);
        assert!(processor.frame_data_store.frame(cursor_b.next_seq - 1, cursor_b.tail_hash).is_ok());
    }
}
