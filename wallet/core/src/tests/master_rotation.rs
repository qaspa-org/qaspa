//! Master rotation and the delegations of the old anchor (#76).
//!
//! Rotation overwrites the master seed and public key and keeps no history, so after it nothing can sign a revocation
//! for a delegation under the old anchor. The wallet therefore refuses to rotate while any such delegation may still
//! be in force, replaces a loaded master object with one loaded from the committed record, and serializes rotation with
//! issuance, offline signing, apply and revocation through the wallet guard.

use crate::account::delegation::{DelegationId, DelegationRecordV1, DelegationStatus, delegation_message_hash, verify_against_anchor};
use crate::account::variants::mldsa_master::{MasterSignDomain, MldsaMasterAccount};
use crate::api::traits::WalletApi;
use crate::encryption::{EncryptionKind, encrypt_xchacha20poly1305};
use crate::imports::*;
use crate::message::{MasterDelegationRequestBodyV1, calc_request_id};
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

#[cfg(not(target_arch = "wasm32"))]
async fn delegation_sidecar_failure_recovers_after_reopen(revoke: bool) {
    let dir = tempfile::tempdir().unwrap();
    let f = populate(create_wallet(Arc::new(LocalStore::at_folder(dir.path().to_str().unwrap()))).await).await;
    let anchor = *f.anchor.as_bytes();
    let id = f.wallet.link_stealth_to_master(&secret(), f.stealth_id, anchor, 0, None).await.expect("initial grant");
    let mut header = crate::message::DelegationRecordHeaderV1::from(&f.wallet.delegation_store().by_id(id).unwrap());
    header.nonce += 1;
    let mut request = MasterDelegationRequestBodyV1 {
        version: 1,
        master_anchor: anchor,
        master_level: MlDsaLevel::Level2 as u8,
        network_id: network(),
        delegations: vec![header],
        created_at_unixtime: 0,
        request_id: [0; 32],
    };
    request.request_id = calc_request_id(&request).unwrap();
    let response = if revoke {
        None
    } else {
        Some(f.wallet.sign_master_delegation_request(&secret(), request.clone(), false).await.expect("authorize apply").response)
    };
    let root = f.wallet.store().location().unwrap().data_root().unwrap();
    let sidecar = std::path::Path::new(&root).join("delegations").join(network().to_string()).join("delegations.dlgt");
    let backup = sidecar.with_extension("saved");
    std::fs::rename(&sidecar, &backup).unwrap();
    std::fs::create_dir(&sidecar).unwrap();
    let err = if let Some(response) = response {
        f.wallet.apply_master_delegation_response(&secret(), request, response, false).await.expect_err("sidecar-only failure")
    } else {
        f.wallet.revoke_delegation(&secret(), id).await.expect_err("sidecar-only failure")
    };
    assert!(matches!(err, Error::WalletStorageUncertain(_)), "{err}");
    // The acknowledged wallet replacement and staged inventory must stay together until reopen.
    assert!(dir.path().join(format!("{FILENAME}.wallet.sidecar-rotation")).exists());
    std::fs::remove_dir(&sidecar).unwrap();
    std::fs::rename(&backup, &sidecar).unwrap();
    f.wallet.close().await.expect("close uncertain wallet after safely revoking cached keys");
    let wallet = reopen(dir.path()).await;
    let records = wallet.list_delegations_for_master(anchor).await.unwrap();
    let (latest_id, latest) = records.iter().max_by_key(|(_, record)| record.nonce).unwrap();
    assert_eq!(records.len(), 2);
    assert_eq!(latest.nonce, 2);
    assert_eq!(matches!(latest.status, DelegationStatus::Revoked { .. }), revoke);
    let guard = wallet.guard();
    let guard = guard.lock().await;
    let account = wallet.get_account_by_id(&f.stealth_id, &guard).await.unwrap().unwrap().as_stealth_account().unwrap();
    assert_eq!(account.delegation_id(), if revoke { None } else { Some(*latest_id) });
    assert!(!dir.path().join(format!("{FILENAME}.wallet.sidecar-rotation")).exists());
}

#[cfg(not(target_arch = "wasm32"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn delegation_apply_recovers_sidecar_only_failure_after_reopen() {
    delegation_sidecar_failure_recovers_after_reopen(false).await;
}

#[cfg(not(target_arch = "wasm32"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn delegation_revoke_recovers_sidecar_only_failure_after_reopen() {
    delegation_sidecar_failure_recovers_after_reopen(true).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn delegation_changes_require_the_wallet_password_even_with_an_unlocked_master() {
    let f = populate(create_wallet(Wallet::resident_store().unwrap()).await).await;
    let anchor = *f.anchor.as_bytes();
    let wrong_secret = Secret::new(b"incorrect test password".to_vec());

    assert!(f.wallet.link_stealth_to_master(&wrong_secret, f.stealth_id, anchor, 0, None).await.is_err());
    assert!(f.wallet.list_delegations_for_master(anchor).await.unwrap().is_empty());

    let id = f.wallet.link_stealth_to_master(&secret(), f.stealth_id, anchor, 0, None).await.expect("authorized creation");
    let original = f.wallet.list_delegations_for_master(anchor).await.unwrap();
    assert!(f.wallet.revoke_delegation(&wrong_secret, id).await.is_err());
    assert_eq!(f.wallet.list_delegations_for_master(anchor).await.unwrap(), original);
    f.wallet.revoke_delegation(&secret(), id).await.expect("authorized revocation");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn offline_delegation_signing_returns_a_valid_signature_and_leaves_the_master_locked() {
    let f = populate(create_wallet(Wallet::resident_store().unwrap()).await).await;
    let anchor = *f.anchor.as_bytes();
    f.wallet.link_stealth_to_master(&secret(), f.stealth_id, anchor, 0, None).await.expect("create delegation");
    let (_, record) = f.wallet.list_delegations_for_master(anchor).await.unwrap().pop().unwrap();
    let master = loaded_master(&f.wallet, &f.master_id);
    master.lock().await;

    let mut request = MasterDelegationRequestBodyV1 {
        version: 1,
        master_anchor: anchor,
        master_level: master.level() as u8,
        network_id: network(),
        delegations: vec![(&record).into()],
        created_at_unixtime: 0,
        request_id: [0; 32],
    };
    request.request_id = calc_request_id(&request).unwrap();
    let signed = f.wallet.sign_master_delegation_request(&secret(), request, false).await.expect("offline sign");
    assert_eq!(signed.response.delegations.len(), 1);
    assert!(verify_against_anchor(&f.anchor, &f.pubkey, &signed.response.delegations[0]).unwrap());
    assert!(matches!(master.sign_message(&MasterSignDomain::AnchorExport, b"locked").await, Err(crate::error::Error::AccountLocked)));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn delegation_password_failure_preserves_inventory() {
    let dir = tempfile::tempdir().unwrap();
    let f = populate(create_wallet(Arc::new(LocalStore::at_folder(dir.path().to_str().unwrap()))).await).await;
    let anchor = *f.anchor.as_bytes();
    let anchor_hex = f.anchor.to_string();
    let id = f.wallet.clone().delegation_create(secret(), anchor_hex.clone(), f.stealth_id, None).await.expect("create");
    let root = f.wallet.store().location().unwrap().data_root().unwrap();
    let path = std::path::Path::new(&root).join("delegations").join(network().to_string()).join("delegations.dlgt");
    let original = std::fs::read(&path).expect("saved inventory");
    let records = f.wallet.list_delegations_for_master(anchor).await.unwrap();
    let wrong = Secret::from("incorrect wallet password");

    let err = f.wallet.clone().delegation_create(wrong.clone(), anchor_hex, f.stealth_id, None).await.expect_err("reject create");
    assert!(matches!(err, Error::Chacha20poly1305(_)), "{err}");
    assert_eq!(f.wallet.list_delegations_for_master(anchor).await.unwrap(), records);
    assert_eq!(std::fs::read(&path).unwrap(), original);

    let err = f.wallet.clone().delegation_revoke(wrong, id).await.expect_err("reject revoke");
    assert!(matches!(err, Error::Chacha20poly1305(_)), "{err}");
    assert_eq!(f.wallet.list_delegations_for_master(anchor).await.unwrap(), records);
    assert_eq!(std::fs::read(&path).unwrap(), original);

    f.wallet.close().await.expect("close without pending changes");
    let wallet = reopen(dir.path()).await;
    assert_eq!(wallet.list_delegations_for_master(anchor).await.unwrap(), records);
    activate_and_unlock(&wallet, f.master_id, f.stealth_id, &f.seed, MlDsaLevel::Level2).await;
    wallet.delegation_revoke(secret(), id).await.expect("revoke with the correct password");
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
    assert!(err.to_string().contains(&format!("in force (ids {})", delegation.0)), "{err}");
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn delegation_cache_isolated_across_wallet_creation() {
    let dir = tempfile::tempdir().unwrap();
    let f = populate(create_wallet(Arc::new(LocalStore::at_folder(dir.path().to_str().unwrap()))).await).await;
    let secret = secret();
    let anchor = *f.anchor.as_bytes();
    let delegation = f.wallet.link_stealth_to_master(&secret, f.stealth_id, anchor, 0, None).await.expect("link");
    f.wallet.close().await.expect("close original wallet");

    let wallet = reopen(dir.path()).await;
    assert_eq!(wallet.list_delegations_for_master(anchor).await.unwrap()[0].0, delegation);
    wallet.close().await.expect("close after loading delegations");
    assert!(wallet.list_delegations_for_master(anchor).await.unwrap().is_empty());

    let new_secret = Secret::from("new-wallet-test-secret");
    let args = WalletCreateArgs::new(Some("fresh".into()), Some("fresh".into()), EncryptionKind::XChaCha20Poly1305, None, false);
    wallet.create_wallet(&new_secret, args).await.expect("create fresh wallet");
    assert!(wallet.is_open());
    assert!(wallet.list_delegations_for_master(anchor).await.unwrap().is_empty());

    let guard = wallet.guard();
    let guard = guard.lock().await;
    wallet.open(&secret, Some(FILENAME.into()), WalletOpenArgs::default(), &guard).await.expect("reopen original wallet");
    let records = wallet.list_delegations_for_master(anchor).await.unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].0, delegation);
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
    tokio::time::timeout(std::time::Duration::from_secs(30), f.wallet.clone().accounts_deactivate(Some(vec![f.master_id])))
        .await
        .expect("deactivation returns instead of waiting on the wallet guard (#113)")
        .expect("deactivate");
    assert!(f.wallet.active_accounts().get(&f.master_id).is_none(), "deactivation removes the master from the active map");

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

/// #112 review: a grant without expiry followed by a finite one. The older grant keeps rotation refused; it cannot be
/// revoked by its own id (its nonce is no longer the account's newest), so the error names the newest record, and
/// revoking that ends both and lets the rotation through.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_older_grant_without_expiry_blocks_rotation_until_the_newest_record_is_revoked() {
    let f = populate(create_wallet(Wallet::resident_store().unwrap()).await).await;
    let secret = secret();
    let unbounded = f.wallet.link_stealth_to_master(&secret, f.stealth_id, *f.anchor.as_bytes(), 0, None).await.expect("link");
    // Seed a signed finite grant at the last nonce available to active grants.
    let mut record = f.wallet.delegation_store().by_id(unbounded).expect("first grant");
    record.nonce = u64::MAX - 1;
    record.valid_until_daa = Some(10);
    record.signature.clear();
    let hash = delegation_message_hash(&record).expect("hash");
    record.signature = loaded_master(&f.wallet, &f.master_id).sign_delegation_hash(&hash).await.expect("sign").as_bytes().to_vec();
    let finite = f.wallet.delegation_store().upsert(record, None).expect("second grant");
    assert_ne!(unbounded, finite);
    let link_result = f.wallet.link_stealth_to_master(&secret, f.stealth_id, *f.anchor.as_bytes(), 0, None).await;
    assert!(matches!(link_result, Err(crate::error::Error::MasterDelegationFinalNonceReserved { .. })));

    let new_seed = master_seed(1);
    let err = f.wallet.rotate_master_account(&secret, &f.master_id, None, Some(new_seed.clone())).await.expect_err("refused");
    let err = err.to_string();
    assert!(err.contains(&format!("may still be in force (ids {}, {})", unbounded.0, finite.0)), "{err}");
    assert!(err.contains(&format!("of their accounts (ids {})", finite.0)), "{err}");

    assert!(f.wallet.revoke_delegation(&secret, unbounded).await.is_err(), "the older record's nonce is stale");
    f.wallet.revoke_delegation(&secret, finite).await.expect("revoke the newest record");
    let records = f.wallet.list_delegations_for_master(*f.anchor.as_bytes()).await.unwrap();
    assert!(records.iter().any(|(_, r)| r.nonce == u64::MAX && matches!(r.status, DelegationStatus::Revoked { .. })));
    let link_result = f.wallet.link_stealth_to_master(&secret, f.stealth_id, *f.anchor.as_bytes(), 0, None).await;
    assert!(matches!(link_result, Err(crate::error::Error::MasterDelegationNonceExhausted { .. })));
    f.wallet.rotate_master_account(&secret, &f.master_id, None, Some(new_seed.clone())).await.expect("rotation after revoke");
    assert_eq!(stored_anchor(&f.wallet, &f.master_id).await, *anchor_of(&new_seed, MlDsaLevel::Level2).0.as_bytes());
}

/// #112 review: a selected master that was stopped is no longer in `active_accounts` but is still reachable through the
/// selection. Rotation locks it, replaces the selection with the rotated master and keeps it stopped.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_selected_but_stopped_master_is_locked_replaced_and_stays_stopped() {
    let f = populate(create_wallet(Wallet::resident_store().unwrap()).await).await;
    let old = loaded_master(&f.wallet, &f.master_id);
    f.wallet.select(Some(&old.clone().as_dyn_arc())).await.expect("select");
    old.clone().as_dyn_arc().stop().await.expect("stop");
    assert!(f.wallet.active_accounts().get(&f.master_id).is_none(), "stopped");
    old.sign_message(&MasterSignDomain::AnchorExport, b"before").await.expect("still unlocked while stopped");

    let new_seed = master_seed(1);
    f.wallet.rotate_master_account(&secret(), &f.master_id, None, Some(new_seed.clone())).await.expect("rotate");

    assert!(old.sign_message(&MasterSignDomain::AnchorExport, b"after").await.is_err(), "the old object is locked");
    assert!(f.wallet.active_accounts().get(&f.master_id).is_none(), "the replacement is not started");
    let selected = f.wallet.account().expect("selected").downcast_arc::<MldsaMasterAccount>().expect("master");
    assert!(!Arc::ptr_eq(&selected, &old), "the selection was replaced");
    assert_eq!(selected.anchor(), &anchor_of(&new_seed, MlDsaLevel::Level2).0);
}

/// The rule itself. A consumer may select any `Active` record, so a newer `Active` record does not retire an older one;
/// only a `Revoked` record with a higher nonce of the same account, or a known DAA score past `valid_until_daa`, does.
/// `revoke` names the newest record of each blocking account, the one a revocation must be issued for.
#[test]
fn live_delegations_counts_every_active_record_a_consumer_may_still_select() {
    let record = |account: u64, nonce: u64, until: Option<u64>, status: DelegationStatus| {
        let id = AccountId(kaspa_hashes::Hash::from_u64_word(account));
        let mut r = DelegationRecordV1::new(MlDsaLevel::Level2, [7; 32], id, [0; 32], [0; 32], 0, until, nonce, status);
        r.signature = vec![1];
        r
    };
    let ids = |ids: &[u64]| ids.iter().map(|id| DelegationId(*id)).collect::<Vec<_>>();
    let records = vec![
        // account 1: one grant without expiry
        (DelegationId(1), record(1, 1, None, DelegationStatus::Active)),
        // account 2: one finite grant
        (DelegationId(2), record(2, 1, Some(100), DelegationStatus::Active)),
        // account 3: a grant, then its revocation
        (DelegationId(3), record(3, 1, None, DelegationStatus::Active)),
        (DelegationId(4), record(3, 2, None, DelegationStatus::Revoked { revoked_daa: 5 })),
        // account 4: only an expired record
        (DelegationId(5), record(4, 1, Some(50), DelegationStatus::Expired { expired_daa: 50 })),
        // account 5: a revocation, then a new grant above it
        (DelegationId(6), record(5, 2, None, DelegationStatus::Active)),
        (DelegationId(7), record(5, 1, None, DelegationStatus::Revoked { revoked_daa: 1 })),
        // account 6 (#112 review): a grant without expiry, then a finite one that expires first
        (DelegationId(8), record(6, 1, None, DelegationStatus::Active)),
        (DelegationId(9), record(6, 2, Some(100), DelegationStatus::Active)),
        // account 7 (#112 review): a grant without expiry, its revocation, then a finite grant above it
        (DelegationId(11), record(7, 1, None, DelegationStatus::Active)),
        (DelegationId(12), record(7, 2, None, DelegationStatus::Revoked { revoked_daa: 3 })),
        (DelegationId(13), record(7, 3, Some(100), DelegationStatus::Active)),
    ];
    let unknown = live_delegations(records.clone(), None);
    assert_eq!(unknown.live, ids(&[1, 2, 6, 8, 9, 13]));
    assert_eq!(unknown.revoke, ids(&[1, 2, 6, 9, 13]));
    assert_eq!(live_delegations(records.clone(), Some(100)).live, ids(&[1, 2, 6, 8, 9, 13]));

    // once the finite grants have expired, account 6's older grant without expiry still blocks, and is ended by
    // revoking account 6's newest record; account 7's grant without expiry stays revoked and does not block
    let expired = live_delegations(records.clone(), Some(101));
    assert_eq!(expired.live, ids(&[1, 6, 8]));
    assert_eq!(expired.revoke, ids(&[1, 6, 9]));

    let mut revoked = records;
    revoked.push((DelegationId(10), record(6, 3, Some(100), DelegationStatus::Revoked { revoked_daa: 90 })));
    assert_eq!(live_delegations(revoked, Some(101)).live, ids(&[1, 6]));
}
