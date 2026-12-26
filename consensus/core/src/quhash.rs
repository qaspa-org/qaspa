#[cfg(test)]
use crate::tx::VerifiableTransaction;
use crate::{
    config::bps::TenBps,
    constants::{PQ_PAYMENT_MAX_OUTPUTS, TRANSIENT_BYTE_TO_MASS_FACTOR},
    muhash::write_utxo,
    tx::{TransactionOutpoint, UtxoEntry},
    utxo::{UtxoAccumulator, utxo_diff::UtxoDiff},
};
use alloc::vec::Vec;
use kaspa_hashes::HasherBase;
use kaspa_quhash::{Event, EventKind, Hash384, RecordHasher};

/// Upper bound on a complete frame, including any consumed prefix. Testnet3
/// requires a 7,226-byte witness even when a prior signature check is reused.
/// Each ordinary input costs at least 52 more transient bytes and permits at
/// most one spend, six rotations and two creations. Only the selected parent
/// contributes a coinbase. This bounds decoding, independently of chunk size.
pub const MAX_FRAME_EVENTS: u64 = {
    let inputs_per_block = 2_000_000 / (TRANSIENT_BYTE_TO_MASS_FACTOR * (52 + 7_226));
    let events_per_input = 1 + kaspa_quhash::INSPECTIONS_PER_SPEND + PQ_PAYMENT_MAX_OUTPUTS as u64;
    inputs_per_block * TenBps::mergeset_size_limit() * events_per_input + TenBps::ghostdag_k() as u64 + 2
};

/// Qaspa has no covenant ID. QuHash commits to its absence with one zero byte.
fn write_record(writer: &mut impl HasherBase, entry: &UtxoEntry, outpoint: &TransactionOutpoint) {
    write_utxo(writer, entry, outpoint);
    writer.update([0]);
}

/// The same QuHash record digest identifies both the creation and the spend.
pub fn hash_utxo(outpoint: &TransactionOutpoint, entry: &UtxoEntry) -> Hash384 {
    let mut hasher = RecordHasher::new();
    write_record(&mut hasher, entry, outpoint);
    hasher.finalize()
}

/// Keep the outpoint alongside the event until the mergeset diff is complete.
#[derive(Debug, PartialEq, Eq)]
pub struct HashedEvent {
    outpoint: TransactionOutpoint,
    event: Event,
}

impl UtxoAccumulator for Vec<HashedEvent> {
    fn with_capacity(capacity: usize) -> Self {
        Vec::with_capacity(capacity)
    }

    fn add_utxo(&mut self, outpoint: &TransactionOutpoint, entry: &UtxoEntry) {
        self.push(HashedEvent { outpoint: *outpoint, event: Event::create(outpoint.transaction_id, hash_utxo(outpoint, entry)) });
    }

    fn remove_utxo(&mut self, outpoint: &TransactionOutpoint, entry: &UtxoEntry) {
        self.push(HashedEvent { outpoint: *outpoint, event: Event::spend(outpoint.transaction_id, hash_utxo(outpoint, entry)) });
    }

    fn merge(&mut self, other: Self) {
        self.extend(other);
    }
}

/// Hash spends in input order, then creations in output order at the accepting DAA score.
#[cfg(test)]
pub fn transaction_events(tx: &impl VerifiableTransaction, pov_daa_score: u64) -> Vec<HashedEvent> {
    Vec::from_transaction(tx, pov_daa_score)
}

/// Return the net events for [`kaspa_quhash::Queue::apply`], preserving consensus order.
/// `events` and `diff` must cover the same accepted transactions in a single mergeset.
/// Within that mergeset each outpoint is created at most once and spent at most once.
pub fn net_events(events: Vec<HashedEvent>, diff: &UtxoDiff) -> Vec<Event> {
    let len = diff.add.len() + diff.remove.len();
    // Only outputs created and spent in this mergeset can reduce the event count.
    if events.len() == len {
        return events.into_iter().map(|e| e.event).collect();
    }

    let mut net = Vec::with_capacity(len);
    net.extend(
        events
            .into_iter()
            .filter(|e| match e.event.kind() {
                EventKind::Create => diff.add.contains_key(&e.outpoint),
                EventKind::Spend => diff.remove.contains_key(&e.outpoint),
            })
            .map(|e| e.event),
    );
    debug_assert_eq!(net.len(), len);
    net
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tx::scriptvec;
    use crate::{
        subnets::{SUBNETWORK_ID_COINBASE, SUBNETWORK_ID_NATIVE},
        tx::{PopulatedTransaction, ScriptPublicKey, Transaction, TransactionInput, TransactionOutput, ValidatedTransaction},
    };
    use alloc::{sync::Arc, vec};
    use hex_literal::hex;
    use kaspa_hashes::Hash;
    use kaspa_muhash::MuHash;
    use kaspa_quhash::{Cursor, Frame, Queue, QueueReader};

    #[derive(Default)]
    struct Bytes(Vec<u8>);

    impl HasherBase for Bytes {
        fn update<A: AsRef<[u8]>>(&mut self, data: A) -> &mut Self {
            self.0.extend_from_slice(data.as_ref());
            self
        }
    }

    #[test]
    fn test_utxo_hashing() {
        let outpoint = TransactionOutpoint::new(Hash::from_bytes([0x11; 32]), 0x1234_5678);
        let script = ScriptPublicKey::new(0, scriptvec![0x51, 0x21, 0xac]);
        let entry = UtxoEntry::new(123_456_789, script, 0x0102_0304_0506_0708, true);
        // Fixed absent-ID vector from 08c686251, consensus/core/src/hashing/utxo.rs.
        let expected = hex!(
            "1111111111111111111111111111111111111111111111111111111111111111
             78563412 0807060504030201 15cd5b0700000000 01 0000 0300000000000000 5121ac 00"
        );
        let mut legacy = Bytes::default();
        write_utxo(&mut legacy, &entry, &outpoint);
        assert_eq!(legacy.0, &expected[..66]);
        let mut tagged = Bytes::default();
        write_record(&mut tagged, &entry, &outpoint);
        assert_eq!(tagged.0, expected);
        assert_eq!(
            MuHash::from_utxo(&outpoint, &entry).finalize(),
            Hash::from_bytes(hex!("7effc2e7103f3dbd19d3301942c5d55445d0cd4885d0992082ba614b6005ada1"))
        );
        assert_eq!(
            hash_utxo(&outpoint, &entry).as_bytes(),
            &hex!("ea9ac9047c1864439840d236cd2dbd2a69ef7d280cd9601a7ab661303fca6bd1954ba2e087a7bd997665ffdaa82fbb53")
        );
    }

    fn input(outpoint: TransactionOutpoint) -> TransactionInput {
        TransactionInput::new(outpoint, vec![], 0, 0)
    }

    fn output(amount: u64) -> TransactionOutput {
        TransactionOutput::new(amount, ScriptPublicKey::default())
    }

    #[test]
    fn spends_precede_creations_in_transaction_order() {
        let a = TransactionOutpoint::new(Hash::from_bytes([0xab; 32]), 3);
        let b = TransactionOutpoint::new(a.transaction_id, 0);
        let outputs = vec![output(7), output(8)];
        let tx = Transaction::new(0, vec![input(a), input(b)], outputs, 0, SUBNETWORK_ID_NATIVE, 0, vec![]);
        let entries =
            vec![UtxoEntry::new(10, ScriptPublicKey::default(), 12, false), UtxoEntry::new(6, ScriptPublicKey::default(), 17, false)];
        let tx = PopulatedTransaction::new(&tx, entries);
        let mut diff = UtxoDiff::default();
        diff.add_transaction(&tx, 42).unwrap();
        let x = TransactionOutpoint::new(tx.id(), 0);
        let y = TransactionOutpoint::new(tx.id(), 1);
        assert_eq!(
            net_events(transaction_events(&tx, 42), &diff),
            [
                Event::spend(a.transaction_id, hash_utxo(&a, &diff.remove[&a])),
                Event::spend(b.transaction_id, hash_utxo(&b, &diff.remove[&b])),
                Event::create(x.transaction_id, hash_utxo(&x, &diff.add[&x])),
                Event::create(y.transaction_id, hash_utxo(&y, &diff.add[&y])),
            ]
        );
    }

    #[test]
    fn coinbase_uses_accepting_daa_score() {
        let tx = Transaction::new(0, vec![], vec![output(50)], 0, SUBNETWORK_ID_COINBASE, 0, vec![]);
        let events = transaction_events(&ValidatedTransaction::new_coinbase(&tx), 42);
        let outpoint = TransactionOutpoint::new(tx.id(), 0);
        let entry = UtxoEntry::new(50, ScriptPublicKey::default(), 42, true);
        assert_ne!(events, transaction_events(&ValidatedTransaction::new_coinbase(&tx), 43));
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].outpoint, outpoint);
        assert_eq!(events[0].event, Event::create(outpoint.transaction_id, hash_utxo(&outpoint, &entry)));
    }

    #[test]
    fn cancel_a_spent_output_across_transactions() {
        let a = TransactionOutpoint::new(Hash::from_bytes([1; 32]), 0);
        let entry = UtxoEntry::new(10, ScriptPublicKey::default(), 12, false);
        let first = Transaction::new(0, vec![input(a)], vec![output(5), output(4)], 0, SUBNETWORK_ID_NATIVE, 0, vec![]);
        let first = PopulatedTransaction::new(&first, vec![entry]);
        let mut diff = UtxoDiff::default();
        diff.add_transaction(&first, 42).unwrap();
        let mut events = transaction_events(&first, 42);

        // A later block spends output 0. Output 1 must retain its position.
        let transient = TransactionOutpoint::new(first.id(), 0);
        let second = Transaction::new(0, vec![input(transient)], vec![output(3)], 0, SUBNETWORK_ID_NATIVE, 0, vec![]);
        let second = PopulatedTransaction::new(&second, vec![diff.add[&transient].clone()]);
        diff.add_transaction(&second, 42).unwrap();
        events.merge(transaction_events(&second, 42));

        let x = TransactionOutpoint::new(first.id(), 1);
        let y = TransactionOutpoint::new(second.id(), 0);
        let parent_digest = hash_utxo(&a, &diff.remove[&a]);
        let expected = [
            Event::spend(a.transaction_id, parent_digest),
            Event::create(x.transaction_id, hash_utxo(&x, &diff.add[&x])),
            Event::create(y.transaction_id, hash_utxo(&y, &diff.add[&y])),
        ];
        let net = net_events(events, &diff);
        assert_eq!(net, expected);

        let seed = Queue::new(Cursor::initial(), &Reader(None)).apply(&[Event::create(a.transaction_id, parent_digest)]).unwrap();
        let reader = Reader(seed.frame.map(Arc::new));
        let actual = Queue::new(seed.cursor, &reader).apply(&net).unwrap();
        let reference = Queue::new(seed.cursor, &reader).apply(&expected).unwrap();
        assert_eq!(actual.cursor, reference.cursor);
        assert_eq!(actual.frame.unwrap().events(), &expected[1..]);
        assert!(actual.spends.added.is_empty() && actual.spends.removed.is_empty());
    }

    #[test]
    fn quhash_record_creation_and_drain() {
        // Independent struct.pack and hashlib vectors in testing/fixtures/quhash_v1.json.
        let id = Hash::from_bytes([0xab; 32]);
        let outpoint = TransactionOutpoint::new(id, 7);
        let entry = UtxoEntry::new(100_000, ScriptPublicKey::from_vec(1, (0..32).collect()), 1_001, false);
        let mut bytes = Bytes::default();
        write_record(&mut bytes, &entry, &outpoint);
        assert_eq!(
            bytes.0,
            hex!(
                "abababababababababababababababababababababababababababababababab
             07000000 e903000000000000 a086010000000000 00 0100 2000000000000000
             000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f 00"
            )
        );
        let digest = hash_utxo(&outpoint, &entry);
        assert_eq!(
            digest.as_bytes(),
            &hex!("2b3e0a5fd562b2a27a75618bdbf962f524a1a1856d50bcf201cd7d6825f685a265fd1a5a5ce3519187c942d6832e8028")
        );
        let initial = Cursor::initial();
        let create = Queue::new(initial, &Reader(None)).apply(&[Event::create(id, digest)]).unwrap();
        let frame = create.frame.unwrap();
        assert_eq!(frame.event_bytes()[0], 0xab);
        assert_eq!(
            frame.frame_root().as_bytes(),
            &hex!("c53103531b1db3e85bf2dc90295e1be17d979757c282cecfdb6e5ba1bb4e9561092c5f6066a4d726e012e8bcf96b261c")
        );
        assert_eq!(
            create.cursor.tail_hash.as_bytes(),
            &hex!("cea959e663bb588d6a809724ff2ef42198a216e6d2609993a388852a1b4089e1e86eae329fea5c1095e29f5eb519ca84")
        );
        assert_eq!(
            create.cursor.commitment(),
            Hash::from_bytes(hex!("d8b1c086b5a982e78f51f09c9745743c0284b7472129062e535541def447f16e"))
        );
        let reader = Reader(Some(Arc::new(frame)));
        let drained = Queue::new(create.cursor, &reader).apply(&[Event::spend(id, digest)]).unwrap();
        assert!(drained.frame.is_none());
        assert_eq!(drained.cursor.length, 0);
        assert_eq!(
            drained.cursor.commitment(),
            Hash::from_bytes(hex!("6a5ff74c63f77760d309164bb6e04c437508b07695d72deca6d75cefb051c427"))
        );
        assert_ne!(drained.cursor.commitment(), initial.commitment());
    }

    #[test]
    fn quhash_full_frame_limit_includes_skipped_prefix() {
        use kaspa_quhash::{
            QueueUpdate,
            wire::{FrameDecoder, Position, encode_link},
        };
        assert_eq!(MAX_FRAME_EVENTS, 151_902);
        let event = (Hash::default(), Hash384::from_bytes([42; 48]));
        for count in [151_902, 151_903] {
            let update = QueueUpdate::seeded(std::iter::repeat_n(event, count));
            let frame = update.frame.unwrap();
            let mut position = Position::new(Cursor { skip: 1, length: count as u64 - 1, ..update.cursor });
            let saved = position;
            let mut decoder = FrameDecoder::default();
            let link = encode_link(&frame);
            let start = decoder.read(&mut link.as_slice(), &mut position, MAX_FRAME_EVENTS);
            if count == 151_903 {
                assert_eq!(start.err(), Some("frame exceeds the event limit"));
                assert_eq!(position, saved);
                continue;
            }
            assert!(start.unwrap().is_none());
            assert_eq!(position, saved);
            let verified = decoder.read(&mut frame.event_bytes(), &mut position, MAX_FRAME_EVENTS).unwrap().unwrap();
            assert_eq!(verified.skip, 1);
            assert_eq!(verified.frame.event_bytes().len(), 7_443_198);
            assert!(position.complete());
        }
    }

    struct Reader(Option<Arc<Frame>>);

    impl QueueReader for Reader {
        type Error = ();

        fn frame(&self, seq: u64) -> Result<Arc<Frame>, Self::Error> {
            assert_eq!(seq, 0);
            self.0.clone().ok_or(())
        }

        fn is_spent(&self, _: &Hash384) -> Result<bool, Self::Error> {
            Ok(false)
        }
    }
}
