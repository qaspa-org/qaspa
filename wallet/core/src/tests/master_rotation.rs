//! Master rotation and the delegations of the old anchor (#76).
//!
//! Rotation overwrites the master seed and public key and keeps no history, so after it nothing can sign a revocation
//! for a delegation under the old anchor. The wallet therefore refuses to rotate while any such delegation may still
//! be in force, replaces a loaded master object with one loaded from the committed record, and serializes rotation with
//! issuance, offline signing, apply and revocation through the wallet guard.

use crate::account::delegation::{DelegationId, DelegationRecordV1, DelegationStatus, verify_against_anchor};
use crate::account::variants::mldsa_master::{MasterSignDomain, MldsaMasterAccount};
use crate::api::traits::WalletApi;
use crate::encryption::{EncryptionKind, encrypt_xchacha20poly1305};
use crate::imports::*;
use crate::storage::keydata::PrvKeyData;
use crate::storage::keydata::data::MlDsaMasterPayload;
use crate::storage::local::interface::LocalStore;
use crate::wallet::args::{WalletCreateArgs, WalletOpenArgs};
use crate::wallet::{Wallet, live_delegations};
use kaspa_bip32::{Language, Mnemonic, WordCount};
use kaspa_consensus_core::network::{NetworkId, NetworkType};
use kaspa_mldsa::{MasterSeed, MlDsaLevel};
use kaspa_wallet_keys::keypair_mldsa::{MasterAnchor, MlDsaKeypair};
use kaspa_wallet_keys::secret::Secret;

const FILENAME: &str = "rotation";

fn secret() -> Secret {
    Secret::new(b"rotation-test-secret".to_vec())
}

fn network() -> NetworkId {
    NetworkId::with_suffix(NetworkType::Testnet, 17)
}

/// A master seed from a distinct BIP39 root: `tag` selects the root, so two tags give two unrelated masters.
fn master_seed(tag: u8) -> MasterSeed {
    let mut root = [0u8; 64];
    for (i, b) in root.iter_mut().enumerate() {
        *b = (i as u8).wrapping_mul(5).wrapping_add(tag);
    }
    let (_, _, seed) = MlDsaKeypair::from_bip39_root_seed(&root, 0, MlDsaLevel::Level2).expect("derive");
    seed
}

fn anchor_of(seed: &MasterSeed, level: MlDsaLevel) -> (MasterAnchor, Vec<u8>) {
    let (pair, anchor) = MlDsaKeypair::from_master_seed(seed, level).expect("derive");
    (anchor, pair.public_key_bytes().to_vec())
}

struct Fixture {
    wallet: Arc<Wallet>,
    master_id: AccountId,
    stealth_id: AccountId,
    seed: MasterSeed,
    anchor: MasterAnchor,
    pubkey: Vec<u8>,
}

async fn create_wallet(store: Arc<dyn crate::storage::Interface>) -> Arc<Wallet> {
    let wallet = Arc::new(Wallet::try_with_rpc(None, store, Some(network())).expect("wallet"));
    let args = WalletCreateArgs::new(Some("rotation".into()), Some(FILENAME.into()), EncryptionKind::XChaCha20Poly1305, None, true);
    wallet.clone().wallet_create(secret(), args).await.expect("wallet create");
    wallet
}

/// A master (Level2, activated, unlocked) and a stealth account (activated) in `wallet`.
async fn populate(wallet: Arc<Wallet>) -> Fixture {
    let secret = secret();
    let seed = master_seed(0);
    let (anchor, pubkey) = anchor_of(&seed, MlDsaLevel::Level2);
    let seed_cipher = encrypt_xchacha20poly1305(seed.as_bytes(), &secret).expect("encrypt seed");
    let prv = PrvKeyData::try_new_mldsa_master(MlDsaMasterPayload::new(MlDsaLevel::Level2, anchor, seed_cipher)).expect("prv");
    let prv_id = prv.id;
    wallet.store().as_prv_key_data_store().expect("prv store").store(&secret, prv).await.expect("store prv");
    let master = wallet.create_account_mldsa_master(&secret, prv_id, MlDsaLevel::Level2, Some("master".into())).await.expect("master");
    let master_id = *master.id();

    let mnemonic = Mnemonic::random(WordCount::Words12, Language::English).expect("mnemonic");
    let prv = PrvKeyData::try_new_from_mnemonic(mnemonic, None, EncryptionKind::XChaCha20Poly1305).expect("prv key data");
    let prv_id = prv.id;
    wallet.store().as_prv_key_data_store().expect("prv store").store(&secret, prv).await.expect("store prv");
    let stealth = wallet.create_account_stealth(&secret, prv_id, None, Some("stealth".into()), Some(0)).await.expect("stealth");
    let stealth_id = *stealth.id();

    activate_and_unlock(&wallet, master_id, stealth_id, &seed, MlDsaLevel::Level2).await;
    Fixture { wallet, master_id, stealth_id, seed, anchor, pubkey }
}

async fn activate_and_unlock(wallet: &Arc<Wallet>, master_id: AccountId, stealth_id: AccountId, seed: &MasterSeed, level: MlDsaLevel) {
    let guard = wallet.guard();
    let guard = guard.lock().await;
    wallet.activate_accounts(Some(&[master_id, stealth_id]), &guard).await.expect("activate");
    drop(guard);
    loaded_master(wallet, &master_id).unlock_with_master_seed(seed, level).await.expect("unlock master");
}

fn loaded_master(wallet: &Arc<Wallet>, master_id: &AccountId) -> Arc<MldsaMasterAccount> {
    wallet.active_accounts().get(master_id).expect("master is loaded").downcast_arc::<MldsaMasterAccount>().expect("master")
}

async fn stored_anchor(wallet: &Arc<Wallet>, master_id: &AccountId) -> [u8; 32] {
    let masters = wallet.list_master_accounts().await.expect("list masters");
    masters.into_iter().find(|m| m.account_id == *master_id).expect("stored master").anchor
}

/// A fresh wallet over the same folder, opened from disk: nothing survives from the old instance's memory.
async fn reopen(dir: &std::path::Path) -> Arc<Wallet> {
    let store = Arc::new(LocalStore::at_folder(dir.to_str().unwrap()));
    let wallet = Arc::new(Wallet::try_with_rpc(None, store, Some(network())).expect("wallet"));
    let guard = wallet.guard();
    let guard = guard.lock().await;
    wallet.open(&secret(), Some(FILENAME.into()), WalletOpenArgs::default(), &guard).await.expect("reopen");
    drop(guard);
    wallet
}

/// The reproduction from #76, on a wallet stored on disk: an active delegation without expiry blocks rotation, so the
/// old key is still there after a reopen to revoke it; rotation then succeeds and every old record is preserved.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn rotation_waits_for_an_active_delegation_without_expiry_which_stays_revocable_after_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let f = populate(create_wallet(Arc::new(LocalStore::at_folder(dir.path().to_str().unwrap()))).await).await;
    let secret = secret();
    let delegation = f.wallet.link_stealth_to_master(&secret, f.stealth_id, *f.anchor.as_bytes(), 0, None).await.expect("link");

    let new_seed = master_seed(1);
    let err = f.wallet.rotate_master_account(&secret, &f.master_id, None, Some(new_seed.clone())).await.expect_err("refused");
    assert!(err.to_string().contains("master rotation refused"), "{err}");
    assert!(err.to_string().contains(&format!("ids {}", delegation.0)), "{err}");
    assert_eq!(stored_anchor(&f.wallet, &f.master_id).await, *f.anchor.as_bytes(), "nothing was rotated");
    assert_eq!(loaded_master(&f.wallet, &f.master_id).anchor(), &f.anchor, "the loaded master is untouched");

    // after a reopen the old key still exists, so the old delegation can be revoked
    f.wallet.close().await.expect("close");
    let wallet = reopen(dir.path()).await;
    activate_and_unlock(&wallet, f.master_id, f.stealth_id, &f.seed, MlDsaLevel::Level2).await;
    wallet.revoke_delegation(&secret, delegation).await.expect("the old delegation is revocable");

    wallet.rotate_master_account(&secret, &f.master_id, None, Some(new_seed.clone())).await.expect("rotation after revoke");
    let (new_anchor, _) = anchor_of(&new_seed, MlDsaLevel::Level2);
    assert_eq!(stored_anchor(&wallet, &f.master_id).await, *new_anchor.as_bytes());

    // the old records are kept as they were: the original grant and the signed revocation, both under the old anchor
    wallet.close().await.expect("close");
    let wallet = reopen(dir.path()).await;
    assert_eq!(stored_anchor(&wallet, &f.master_id).await, *new_anchor.as_bytes(), "the rotation is durable");
    let mut old = wallet.list_delegations_for_master(*f.anchor.as_bytes()).await.unwrap();
    old.sort_by_key(|(_, record)| record.nonce);
    assert_eq!(old.len(), 2, "{old:?}");
    assert!(matches!(old[0].1.status, DelegationStatus::Active));
    assert!(matches!(old[1].1.status, DelegationStatus::Revoked { .. }));
    for (_, record) in &old {
        assert!(verify_against_anchor(&f.anchor, &f.pubkey, record).unwrap(), "signed by the old master: {record:?}");
    }
    assert!(wallet.list_delegations_for_master(*new_anchor.as_bytes()).await.unwrap().is_empty());
}

/// A loaded and selected master is replaced by an object of the new key in the same state; the old object is locked
/// and can no longer be resolved by its anchor.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_loaded_selected_master_is_replaced_by_the_rotated_one() {
    let f = populate(create_wallet(Wallet::resident_store().unwrap()).await).await;
    let secret = secret();
    let old = loaded_master(&f.wallet, &f.master_id);
    f.wallet.select(Some(&old.clone().as_dyn_arc())).await.expect("select");
    old.sign_message(&MasterSignDomain::AnchorExport, b"before").await.expect("unlocked before rotation");

    let new_seed = master_seed(1);
    f.wallet.rotate_master_account(&secret, &f.master_id, None, Some(new_seed.clone())).await.expect("rotate");
    let (new_anchor, _) = anchor_of(&new_seed, MlDsaLevel::Level2);

    let replacement = loaded_master(&f.wallet, &f.master_id);
    assert!(!Arc::ptr_eq(&old, &replacement), "the loaded object was replaced");
    assert_eq!(replacement.anchor(), &new_anchor);
    assert_eq!(f.wallet.account().expect("selected").id(), &f.master_id);
    let selected = f.wallet.account().unwrap().downcast_arc::<MldsaMasterAccount>().expect("master");
    assert!(Arc::ptr_eq(&selected, &replacement), "the selection follows the replacement");

    assert!(old.sign_message(&MasterSignDomain::AnchorExport, b"after").await.is_err(), "the old object is locked");
    let err = f.wallet.link_stealth_to_master(&secret, f.stealth_id, *f.anchor.as_bytes(), 0, None).await.expect_err("old anchor");
    assert!(err.to_string().contains("master anchor not found"), "{err}");

    // the replacement unlocks only with the new seed and then signs delegations under the new anchor
    assert!(replacement.unlock_with_master_seed(&f.seed, MlDsaLevel::Level2).await.is_err());
    replacement.unlock_with_master_seed(&new_seed, MlDsaLevel::Level2).await.expect("unlock with the new seed");
    f.wallet.link_stealth_to_master(&secret, f.stealth_id, *new_anchor.as_bytes(), 0, None).await.expect("link under new anchor");
}

/// A master that is not loaded is rotated in storage only; nothing is loaded or started for it.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_master_that_is_not_loaded_stays_unloaded() {
    let f = populate(create_wallet(Wallet::resident_store().unwrap()).await).await;
    // `Wallet::deactivate_accounts` locks the wallet guard its caller already holds and never returns (inherited, out
    // of scope here), so the master is stopped directly.
    f.wallet.active_accounts().get(&f.master_id).expect("master is loaded").stop().await.expect("stop");
    assert!(f.wallet.active_accounts().get(&f.master_id).is_none(), "stop removes the master from the active map");

    let new_seed = master_seed(1);
    f.wallet.rotate_master_account(&secret(), &f.master_id, None, Some(new_seed.clone())).await.expect("rotate");
    assert!(f.wallet.active_accounts().get(&f.master_id).is_none());
    assert_eq!(stored_anchor(&f.wallet, &f.master_id).await, *anchor_of(&new_seed, MlDsaLevel::Level2).0.as_bytes());
}

/// A level change derives a new anchor from the same seed, so it is refused like a new seed. Re-sealing the same seed
/// at the same level keeps the anchor and the key, so live delegations stay revocable and it is allowed.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_level_change_is_refused_with_a_live_delegation_but_the_same_anchor_is_not() {
    let f = populate(create_wallet(Wallet::resident_store().unwrap()).await).await;
    let secret = secret();
    f.wallet.link_stealth_to_master(&secret, f.stealth_id, *f.anchor.as_bytes(), 0, None).await.expect("link");

    let err = f.wallet.rotate_master_account(&secret, &f.master_id, Some(MlDsaLevel::Level3), None).await.expect_err("refused");
    assert!(err.to_string().contains("master rotation refused"), "{err}");
    assert_eq!(stored_anchor(&f.wallet, &f.master_id).await, *f.anchor.as_bytes());

    f.wallet.rotate_master_account(&secret, &f.master_id, None, None).await.expect("same seed and level");
    assert_eq!(stored_anchor(&f.wallet, &f.master_id).await, *f.anchor.as_bytes(), "the anchor is unchanged");
    let master = loaded_master(&f.wallet, &f.master_id);
    assert_eq!(master.anchor(), &f.anchor);
    master.unlock_with_master_seed(&f.seed, MlDsaLevel::Level2).await.expect("the same seed still unlocks it");
}

/// Rotation and revocation of the same anchor, started together, never interleave: either the revocation runs first
/// and the rotation succeeds after it, or the rotation runs first and is refused. In both cases the revocation is
/// signed by the old master and verifies against the old anchor.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_rotation_and_revocation_serialize() {
    let mut orders = [0usize; 2];
    for _ in 0..16 {
        let f = populate(create_wallet(Wallet::resident_store().unwrap()).await).await;
        let secret = secret();
        let delegation = f.wallet.link_stealth_to_master(&secret, f.stealth_id, *f.anchor.as_bytes(), 0, None).await.expect("link");
        let new_seed = master_seed(1);

        let (rotated, revoked) = {
            let (w1, w2, s1, s2, id) = (f.wallet.clone(), f.wallet.clone(), secret.clone(), secret.clone(), f.master_id);
            let rotate = tokio::spawn(async move { w1.rotate_master_account(&s1, &id, None, Some(new_seed)).await });
            let revoke = tokio::spawn(async move { w2.revoke_delegation(&s2, delegation).await });
            (rotate.await.unwrap(), revoke.await.unwrap())
        };
        revoked.expect("the revocation always succeeds");
        match rotated {
            Ok(()) => orders[0] += 1,
            Err(err) => {
                assert!(err.to_string().contains("master rotation refused"), "{err}");
                orders[1] += 1;
            }
        }

        let records = f.wallet.list_delegations_for_master(*f.anchor.as_bytes()).await.unwrap();
        let revocation = records.iter().find(|(_, r)| matches!(r.status, DelegationStatus::Revoked { .. })).expect("revocation");
        assert!(verify_against_anchor(&f.anchor, &f.pubkey, &revocation.1).unwrap(), "revocation signed by the old master");
    }
    println!("revoke then rotate: {}, rotate refused first: {}", orders[0], orders[1]);
}

/// The rule itself: per account only the newest record counts, and a finite delegation ends only when a known current
/// DAA score is past its `valid_until_daa`.
#[test]
fn live_delegations_judges_expiry_only_against_a_known_daa_score() {
    let record = |account: u64, nonce: u64, until: Option<u64>, status: DelegationStatus| {
        let id = AccountId(kaspa_hashes::Hash::from_u64_word(account));
        let mut r = DelegationRecordV1::new(MlDsaLevel::Level2, [7; 32], id, [0; 32], [0; 32], 0, until, nonce, status);
        r.signature = vec![1];
        r
    };
    let records = vec![
        (DelegationId(1), record(1, 1, None, DelegationStatus::Active)),
        (DelegationId(2), record(2, 1, Some(100), DelegationStatus::Active)),
        (DelegationId(3), record(3, 1, None, DelegationStatus::Active)),
        (DelegationId(4), record(3, 2, None, DelegationStatus::Revoked { revoked_daa: 5 })),
        (DelegationId(5), record(4, 1, Some(50), DelegationStatus::Expired { expired_daa: 50 })),
        (DelegationId(6), record(5, 2, None, DelegationStatus::Active)),
        (DelegationId(7), record(5, 1, None, DelegationStatus::Revoked { revoked_daa: 1 })),
    ];
    assert_eq!(live_delegations(records.clone(), None), vec![DelegationId(1), DelegationId(2), DelegationId(6)]);
    assert_eq!(live_delegations(records.clone(), Some(100)), vec![DelegationId(1), DelegationId(2), DelegationId(6)]);
    assert_eq!(live_delegations(records, Some(101)), vec![DelegationId(1), DelegationId(6)]);
}
