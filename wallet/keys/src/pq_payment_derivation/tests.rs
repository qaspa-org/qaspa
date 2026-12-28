//! Agreement with the independent reference testing/fixtures/pq_root_wallet_v1.py and the refusals of A1/A2.

use super::*;
use kaspa_consensus_core::config::genesis::{PQ_DEVNET_CHAIN_ID, PQ_TESTNET_CHAIN_ID};

/// The ML-DSA-44 pq-testnet-2 instance of 2026-12-20. The frozen version 1 vectors stay bound to it.
const RETIRED_TESTNET: &str = "d6c302407cab7919b99e4607e5c624d80362815ae7debfadb2a5cd41126923d7";
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../../testing/fixtures/pq_root_wallet_v1.json");

fn fixture() -> Value {
    serde_json::from_str(FIXTURE).unwrap()
}

fn hex(value: &Value) -> Vec<u8> {
    let s = value.as_str().unwrap();
    let mut out = vec![0u8; s.len() / 2];
    faster_hex::hex_decode(s.as_bytes(), &mut out).unwrap();
    out
}

fn chain(fixture: &Value, name: &str) -> [u8; 32] {
    hex(&fixture["chains"][name]).try_into().unwrap()
}

/// A context for the derivation itself. `PqRootContext::new` admits only the profiles that support a root.
fn context(chain_id: [u8; 32]) -> PqRootContext {
    PqRootContext { chain_id, suite: PAYMENT_SUITE }
}

fn retired_testnet() -> [u8; 32] {
    hex(&Value::from(RETIRED_TESTNET)).try_into().unwrap()
}

#[test]
fn the_fixture_chains_are_the_pilot_and_the_retired_testnet() {
    let fixture = fixture();
    assert_eq!(chain(&fixture, "pq-devnet-1"), PQ_DEVNET_CHAIN_ID);
    assert_eq!(chain(&fixture, "pq-testnet-2"), retired_testnet());
    let pilot = PqRootContext::new(PQ_ROOT_DERIVATION_VERSION, PQ_DEVNET_CHAIN_ID, PAYMENT_SUITE).unwrap();
    assert_eq!(pilot, context(PQ_DEVNET_CHAIN_ID));
}

#[test]
fn bip39_codec_agrees_with_the_published_vectors() {
    for vector in fixture()["bip39_trezor_vectors"].as_array().unwrap() {
        let words = vector["words"].as_str().unwrap();
        let root = PqRoot::from_words(words).unwrap();
        assert_eq!(root.entropy().as_slice(), hex(&vector["entropy"]).as_slice());
        assert_eq!(root.words().unwrap().as_str(), words);
        let mnemonic = Mnemonic::new(words, Language::English).unwrap();
        assert_eq!(mnemonic.to_seed("TREZOR").as_bytes().as_slice(), hex(&vector["seed_trezor"]).as_slice());
    }
}

#[test]
fn child_seeds_agree_with_the_independent_reference() {
    let fixture = fixture();
    let mut checked = 0;
    for root_vector in fixture["roots"].as_array().unwrap() {
        let root = PqRoot::from_entropy(&hex(&root_vector["entropy"])).unwrap();
        assert_eq!(root.words().unwrap().as_str(), root_vector["words"].as_str().unwrap());
        let words_root = PqRoot::from_words(root_vector["words"].as_str().unwrap()).unwrap();
        assert_eq!(words_root.entropy(), root.entropy());
        for child in root_vector["children"].as_array().unwrap() {
            let ctx = context(chain(&fixture, child["chain"].as_str().unwrap()));
            let slot = child["slot"].as_u64().unwrap() as u32;
            assert_eq!(ctx.child_info(slot).unwrap().as_slice(), hex(&child["info"]).as_slice());
            let session = root.session(ctx).unwrap();
            assert_eq!(session.child_seed(slot).unwrap().as_slice(), hex(&child["child_seed"]).as_slice());
            checked += 1;
        }
    }
    assert_eq!(checked, 24);
}

/// The commitments come from the pinned ML-DSA dependency (implementation agreement, not independent ML-DSA).
#[test]
fn child_keys_are_ordinary_payment_keys_with_the_recorded_commitments() {
    let fixture = fixture();
    let recorded = fixture["implementation_commitments"].as_array().unwrap();
    assert!(!recorded.is_empty());
    for entry in recorded {
        let root = PqRoot::from_entropy(&hex(&entry["entropy"])).unwrap();
        let session = root.session(context(chain(&fixture, entry["chain"].as_str().unwrap()))).unwrap();
        let slot = entry["slot"].as_u64().unwrap() as u32;
        let commitment = session.child_commitment(slot).unwrap();
        assert_eq!(commitment.as_slice(), hex(&entry["commitment"]).as_slice());
        let rebuilt = PaymentKey::from_seed(session.child_seed(slot).unwrap().as_slice()).unwrap();
        assert_eq!(payment_commitment(rebuilt.public_key().as_bytes()).unwrap(), commitment);
    }
}

#[test]
fn contexts_and_slots_separate_children() {
    let root = PqRoot::from_entropy(&[7u8; 32]).unwrap();
    let devnet = root.session(context(PQ_DEVNET_CHAIN_ID)).unwrap();
    let testnet = root.session(context(retired_testnet())).unwrap();
    assert_eq!(*devnet.child_seed(5).unwrap(), *root.session(context(PQ_DEVNET_CHAIN_ID)).unwrap().child_seed(5).unwrap());
    assert_ne!(*devnet.child_seed(5).unwrap(), *testnet.child_seed(5).unwrap());
    assert_ne!(*devnet.child_seed(5).unwrap(), *devnet.child_seed(6).unwrap());
    let other = PqRoot::from_entropy(&[8u8; 32]).unwrap().session(context(PQ_DEVNET_CHAIN_ID)).unwrap();
    assert_ne!(*devnet.child_seed(5).unwrap(), *other.child_seed(5).unwrap());
    let reserved = [PQ_ROOT_RECOVERY_RECEIVE_SLOT, PQ_ROOT_RECOVERY_CHANGE_SLOT, PQ_ROOT_RECOVERY_PAYOUT_SLOT];
    assert_eq!(reserved, [0, 1, 2]);
    assert_eq!(PQ_ROOT_FIRST_FRESH_SLOT, 3);
}

#[test]
fn unsupported_context_and_range_refuse_before_derivation() {
    let candidate = kaspa_consensus_core::config::params::PqProfile::Testnet3.params().pq_chain_id.unwrap();
    for chain in [candidate, PQ_TESTNET_CHAIN_ID, retired_testnet(), [0x55; 32]] {
        assert_eq!(PqRootContext::new(1, chain, 1), Err(PqRootError::UnsupportedChain));
        assert_eq!(PqRootContext::new(1, chain, 2), Err(PqRootError::UnsupportedSuite(2)));
    }
    assert_eq!(PqRootContext::new(0, PQ_DEVNET_CHAIN_ID, PAYMENT_SUITE), Err(PqRootError::UnsupportedVersion(0)));
    assert_eq!(PqRootContext::new(2, PQ_DEVNET_CHAIN_ID, PAYMENT_SUITE), Err(PqRootError::UnsupportedVersion(2)));
    assert_eq!(PqRootContext::new(1, PQ_DEVNET_CHAIN_ID, 2), Err(PqRootError::UnsupportedSuite(2)));
    let session = PqRoot::from_entropy(&[7u8; 32]).unwrap().session(context(PQ_DEVNET_CHAIN_ID)).unwrap();
    assert!(session.child_seed(PQ_ROOT_SLOT_COUNT - 1).is_ok());
    for slot in [PQ_ROOT_SLOT_COUNT, PQ_ROOT_SLOT_COUNT + 1, u32::MAX] {
        assert_eq!(session.child_seed(slot).err(), Some(PqRootError::SlotOutOfRange(slot)));
        assert_eq!(session.child_key(slot).err(), Some(PqRootError::SlotOutOfRange(slot)));
    }
    for len in [0, 16, 31, 33, 64] {
        assert_eq!(PqRoot::from_entropy(&vec![1u8; len]).err(), Some(PqRootError::InvalidEntropyLength));
    }
}

#[test]
fn words_refuse_without_secret_output() {
    let valid = fixture()["roots"][1]["words"].as_str().unwrap().to_owned();
    let words: Vec<&str> = valid.split(' ').collect();
    // separators: any run of ASCII whitespace, leading and trailing ignored
    let spaced = format!("\n  {}\t\r\n", words.join(" \t "));
    assert_eq!(PqRoot::from_words(&spaced).unwrap().entropy(), PqRoot::from_words(&valid).unwrap().entropy());
    let mut wrong_checksum = words.clone();
    wrong_checksum.swap(0, 1);
    let mut unknown = words.clone();
    unknown[5] = "qaspa";
    let cases = [
        "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about".to_owned(), // valid 12
        words[..23].join(" "),
        format!("{valid} abandon"),
        wrong_checksum.join(" "),
        unknown.join(" "),
        valid.to_uppercase(),
        valid.replacen(words[3], &words[3].to_uppercase(), 1),
        valid.replacen(' ', "\u{00a0}", 1), // a non-ASCII space
        valid.replacen('a', "\u{0430}", 1), // a Cyrillic look-alike
        valid.replacen(' ', ",", 1),
        String::new(),
    ];
    for case in cases {
        let err = PqRoot::from_words(&case).err().unwrap_or_else(|| panic!("accepted {} chars", case.len()));
        assert_eq!(err, PqRootError::InvalidWords);
        let message = format!("{err} {err:?}");
        let tokens: Vec<&str> = message.split(|c: char| !c.is_ascii_alphabetic()).collect();
        assert!(words.iter().all(|word| !tokens.contains(word)), "the error names a recovery word: {message}");
    }
}

struct FailingRng;

impl RngCore for FailingRng {
    fn next_u32(&mut self) -> u32 {
        unreachable!()
    }
    fn next_u64(&mut self) -> u64 {
        unreachable!()
    }
    fn fill_bytes(&mut self, _: &mut [u8]) {
        unreachable!()
    }
    fn try_fill_bytes(&mut self, _: &mut [u8]) -> std::result::Result<(), rand::Error> {
        Err(rand::Error::new(std::io::Error::other("no entropy")))
    }
}

#[test]
fn generation_fails_closed() {
    assert_eq!(PqRoot::generate_with(&mut FailingRng).err(), Some(PqRootError::EntropyUnavailable));
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        let (a, b) = (PqRoot::generate().unwrap(), PqRoot::generate().unwrap());
        assert_ne!(a.entropy(), b.entropy());
        let words = a.words().unwrap();
        assert_eq!(words.split(' ').count(), PQ_ROOT_WORD_COUNT);
        assert_eq!(PqRoot::from_words(&words).unwrap().entropy(), a.entropy());
    } else {
        assert_eq!(PqRoot::generate().err(), Some(PqRootError::UnsupportedPlatform));
    }
}
