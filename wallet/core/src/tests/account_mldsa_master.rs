use crate::account::Account;
use crate::account::delegation::{DelegationRecordV1, DelegationStatus, sign_with_master};
use crate::account::variants::mldsa_master::{MasterSignDomain, MasterStatus, MldsaMasterAccount};
use crate::account::variants::stealth::StealthAccount;
use crate::api::traits::WalletApi;
use crate::encryption::{EncryptionKind, encrypt_xchacha20poly1305};
use crate::error::Error;
use crate::message::{DelegationRecordHeaderV1, MasterDelegationRequestBodyV1, MasterDelegationResponseBodyV1, calc_request_id};
use crate::storage::keydata::PrvKeyData;
use crate::storage::keydata::PrvKeyDataId;
use crate::storage::keydata::data::MlDsaMasterPayload;
use crate::wallet::Wallet;
use crate::wallet::args::WalletCreateArgs;
use kaspa_bip32::{Language, Mnemonic, WordCount};
use kaspa_consensus_core::network::{NetworkId, NetworkType};
use kaspa_mldsa::{MasterSeed, MlDsaKeypair as CryptoMlDsaKeypair, MlDsaLevel};
use kaspa_wallet_keys::keypair_mldsa::MlDsaKeypair;
use kaspa_wallet_keys::secret::Secret;
use std::sync::Arc;

async fn setup_wallet() -> Arc<Wallet> {
    let store = Wallet::resident_store().expect("resident store");
    let wallet = Arc::new(Wallet::try_with_rpc(None, store, None).expect("wallet"));
    let wallet_secret = Secret::new(b"test-wallet-secret".to_vec());
    let args = WalletCreateArgs::new(Some("mldsa-master-test".into()), None, EncryptionKind::XChaCha20Poly1305, None, true);
    wallet.clone().wallet_create(wallet_secret.clone(), args).await.expect("wallet create");
    wallet
}

fn make_seed_and_anchor(level: MlDsaLevel) -> ([u8; 48], MlDsaKeypair, [u8; 32]) {
    let mut root_seed = [0u8; 64];
    for (i, b) in root_seed.iter_mut().enumerate() {
        *b = (i as u8).wrapping_mul(5);
    }
    let (pair, anchor, master_seed) = MlDsaKeypair::from_bip39_root_seed(&root_seed, 0, level).expect("derive");
    (master_seed.into_bytes(), pair, *anchor.as_bytes())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn create_and_unlock_master_account() {
    let wallet = setup_wallet().await;
    let wallet_secret = Secret::new(b"test-wallet-secret".to_vec());
    let (seed_bytes, _pair, anchor_bytes) = make_seed_and_anchor(MlDsaLevel::Level2);
    let seed_cipher = encrypt_xchacha20poly1305(&seed_bytes, &wallet_secret).expect("encrypt seed");
    let payload =
        MlDsaMasterPayload::new(MlDsaLevel::Level2, kaspa_wallet_keys::keypair_mldsa::MasterAnchor::new(anchor_bytes), seed_cipher);
    let mut prv = PrvKeyData::try_new_mldsa_master(payload).expect("prv");
    prv.name = Some("test-master-prv".into());
    let prv_id = prv.id;

    wallet.store().as_prv_key_data_store().expect("prv store").store(&wallet_secret, prv).await.expect("store prv");

    let account = wallet
        .create_account_mldsa_master(&wallet_secret, prv_id, MlDsaLevel::Level2, Some("master-acc".into()))
        .await
        .expect("create account");

    let guard = wallet.guard();
    let guard = guard.lock().await;
    let loaded = wallet.get_account_by_id(account.id(), &guard).await.expect("get account").expect("account missing");
    drop(guard);
    let master = loaded.clone().downcast_arc::<MldsaMasterAccount>().expect("downcast master");

    let master_seed = MasterSeed::from_slice(&seed_bytes).expect("seed len");
    master.unlock_with_master_seed(&master_seed, MlDsaLevel::Level2).await.expect("unlock");

    let sig = master.sign_message(&MasterSignDomain::AnchorExport, b"hello").await.expect("sign");
    assert!(!sig.as_bytes().is_empty(), "signature must be non-empty");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn master_sign_does_not_panic_with_keypair_constructed_from_raw_bytes() {
    let wallet = setup_wallet().await;

    let level = MlDsaLevel::Level2;
    let public_bytes = vec![0u8; level.public_key_len()];
    let secret_bytes = vec![0u8; level.secret_key_len()];
    let crypto = CryptoMlDsaKeypair::from_bytes(&public_bytes, &secret_bytes, level).expect("construct keypair");

    let pair = MlDsaKeypair::new(crypto, level);
    let anchor = pair.anchor();

    let master_id = PrvKeyDataId::new(1);
    let master = MldsaMasterAccount::try_new(
        &wallet,
        Some("bad-master".into()),
        master_id,
        anchor,
        public_bytes,
        level,
        0,
        MasterStatus::Active,
        vec![],
    )
    .await
    .expect("create master");

    master.unlock_with_master_keypair(pair).await.expect("unlock");

    let sig = master.sign_delegation_hash(b"hello").await.expect("sign");
    assert!(!sig.as_bytes().is_empty(), "signature must be non-empty");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn anchor_corrected_even_if_payload_anchor_wrong() {
    let wallet = setup_wallet().await;
    let wallet_secret = Secret::new(b"test-wallet-secret".to_vec());
    let (seed_bytes, _pair, anchor_bytes) = make_seed_and_anchor(MlDsaLevel::Level2);

    // Wrong anchor on purpose
    let wrong_anchor = [9u8; 32];
    let seed_cipher = encrypt_xchacha20poly1305(&seed_bytes, &wallet_secret).expect("encrypt seed");
    let payload =
        MlDsaMasterPayload::new(MlDsaLevel::Level2, kaspa_wallet_keys::keypair_mldsa::MasterAnchor::new(wrong_anchor), seed_cipher);
    let prv = PrvKeyData::try_new_mldsa_master(payload).expect("prv");
    let prv_id = prv.id;
    wallet.store().as_prv_key_data_store().expect("prv store").store(&wallet_secret, prv).await.expect("store prv");

    let account = wallet
        .create_account_mldsa_master(&wallet_secret, prv_id, MlDsaLevel::Level2, Some("master-acc-bad".into()))
        .await
        .expect("create account");

    let guard = wallet.guard();
    let guard = guard.lock().await;
    let loaded = wallet.get_account_by_id(account.id(), &guard).await.expect("get account").expect("account missing");
    drop(guard);
    let master = loaded.clone().downcast_arc::<MldsaMasterAccount>().expect("downcast master");

    // The wallet must keep a consistent anchor (without overusing the payload contents)
    assert_ne!(master.anchor().as_bytes(), &wrong_anchor);
    assert_eq!(master.anchor().as_bytes(), &anchor_bytes);
}

#[cfg(not(target_arch = "wasm32"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn apply_delegation_relinks_account_when_record_already_present() {
    use crate::storage::{delegation_store::DelegationStore, interface::StorageDescriptor, local::interface::LocalStore};
    use std::path::PathBuf;

    let dir = tempfile::tempdir().expect("wallet folder");
    let store = Arc::new(LocalStore::at_folder(dir.path().to_str().unwrap()));
    let network_id = NetworkId::with_suffix(NetworkType::Testnet, 17);
    let wallet = Arc::new(Wallet::try_with_rpc(None, store, Some(network_id)).expect("wallet"));
    let wallet_secret = Secret::new(b"test-wallet-secret".to_vec());
    let args = WalletCreateArgs::new(Some("delegation-apply-test".into()), None, EncryptionKind::XChaCha20Poly1305, None, true);
    wallet.clone().wallet_create(wallet_secret.clone(), args).await.expect("wallet create");

    // Create MLDSA master account
    let (seed_bytes, master_key, anchor_bytes) = make_seed_and_anchor(MlDsaLevel::Level2);
    let seed_cipher = encrypt_xchacha20poly1305(&seed_bytes, &wallet_secret).expect("encrypt seed");
    let payload =
        MlDsaMasterPayload::new(MlDsaLevel::Level2, kaspa_wallet_keys::keypair_mldsa::MasterAnchor::new(anchor_bytes), seed_cipher);
    let prv_master = PrvKeyData::try_new_mldsa_master(payload).expect("prv master");
    let prv_master_id = prv_master.id;
    wallet.store().as_prv_key_data_store().expect("prv store").store(&wallet_secret, prv_master).await.expect("store master prv");
    let master = wallet
        .create_account_mldsa_master(&wallet_secret, prv_master_id, MlDsaLevel::Level2, Some("master".into()))
        .await
        .expect("create master");
    let master_id = *master.id();

    // Create Stealth account
    let mnemonic = Mnemonic::random(WordCount::Words12, Language::English).expect("mnemonic");
    let prv = PrvKeyData::try_new_from_mnemonic(mnemonic, None, EncryptionKind::XChaCha20Poly1305).expect("prv key data");
    let prv_id = prv.id;
    wallet.store().as_prv_key_data_store().expect("prv store").store(&wallet_secret, prv).await.expect("store prv");
    let account =
        wallet.create_account_stealth(&wallet_secret, prv_id, None, Some("stealth".into()), Some(0)).await.expect("create stealth");
    let account_id = *account.id();

    let guard = wallet.guard();
    let guard = guard.lock().await;
    wallet.activate_accounts(Some(&[master_id, account_id]), &guard).await.expect("activate accounts");
    drop(guard);

    let guard = wallet.guard();
    let guard = guard.lock().await;
    let loaded = wallet.get_account_by_id(&account_id, &guard).await.expect("get account").expect("account missing");
    drop(guard);
    let stealth = loaded.downcast_arc::<StealthAccount>().expect("downcast stealth");

    let spend_pubkey = stealth.spend_pubkey().expect("spend pubkey").serialize();
    let scan_pubkey = stealth.scan_pubkey().expect("scan pubkey").serialize();

    let header = DelegationRecordHeaderV1 {
        version: 1,
        level: MlDsaLevel::Level2 as u8,
        anchor: anchor_bytes,
        account_id,
        spend_pubkey,
        scan_pubkey,
        valid_from_daa: 0,
        valid_until_daa: Some(100),
        nonce: 1,
        status: DelegationStatus::Active,
    };

    let mut request = MasterDelegationRequestBodyV1 {
        version: 1,
        master_anchor: anchor_bytes,
        master_level: MlDsaLevel::Level2 as u8,
        network_id,
        delegations: vec![header.clone()],
        created_at_unixtime: 1_730_000_000,
        request_id: [0u8; 32],
    };
    let request_id = calc_request_id(&request).expect("calc request id");
    request.request_id = request_id;

    let signed = wallet.sign_master_delegation_request(&wallet_secret, request.clone(), false).await.expect("sign request");
    let response: MasterDelegationResponseBodyV1 = serde_json::from_str(&signed.response_json).expect("decode signed response");
    assert_eq!(response, signed.response);
    let encoded = borsh::to_vec(&response).expect("encode signed response");
    assert_eq!(borsh::from_slice::<MasterDelegationResponseBodyV1>(&encoded).expect("decode Borsh response"), response);

    // An authorization from another independently signed request must never
    // authorize this request, even with the explicit network override.
    for mut other_request in [
        MasterDelegationRequestBodyV1 { network_id: NetworkId::with_suffix(NetworkType::Testnet, 18), ..request.clone() },
        MasterDelegationRequestBodyV1 { created_at_unixtime: request.created_at_unixtime + 1, ..request.clone() },
    ] {
        other_request.request_id = calc_request_id(&other_request).expect("other request id");
        let mut other_response = wallet
            .sign_master_delegation_request(&wallet_secret, other_request.clone(), true)
            .await
            .expect("sign other request")
            .response;
        other_response.authorization_signature.clone_from(&response.authorization_signature);
        let error = wallet
            .apply_master_delegation_response(&wallet_secret, other_request, other_response, true)
            .await
            .expect_err("wrong authorization");
        assert!(error.to_string().contains("invalid delegation authorization signature"));
    }

    for version in [1, 2, response.version] {
        let unsigned = MasterDelegationResponseBodyV1 { version, authorization_signature: Vec::new(), ..response.clone() };
        let error = wallet
            .apply_master_delegation_response(&wallet_secret, request.clone(), unsigned, true)
            .await
            .expect_err("response is missing authorization");
        let expected =
            if version == response.version { "invalid delegation authorization signature" } else { "sign the request again" };
        assert!(error.to_string().contains(expected));
    }
    assert!(wallet.delegation_store().latest_nonce(&anchor_bytes, &account_id).is_none());

    // Neither the offline signer nor the importing wallet may accept a record that
    // consumes the final revocation nonce, even with a valid checksum and signature.
    for status in [DelegationStatus::Active, DelegationStatus::Expired { expired_daa: 100 }] {
        let mut terminal_request = request.clone();
        terminal_request.delegations[0].nonce = u64::MAX;
        terminal_request.delegations[0].status = status;
        terminal_request.request_id = calc_request_id(&terminal_request).expect("terminal request checksum");
        let mut terminal_record = DelegationRecordV1::from(&terminal_request.delegations[0]);
        sign_with_master(&master_key, &mut terminal_record).expect("sign fixture");
        let terminal_response = MasterDelegationResponseBodyV1 {
            request_id: terminal_request.request_id,
            delegations: vec![terminal_record],
            ..response.clone()
        };

        let sign_result = wallet.sign_master_delegation_request(&wallet_secret, terminal_request.clone(), false).await;
        assert!(matches!(sign_result, Err(crate::error::Error::MasterDelegationFinalNonceReserved { .. })));
        let apply_result = wallet.apply_master_delegation_response(&wallet_secret, terminal_request, terminal_response, false).await;
        assert!(matches!(apply_result, Err(crate::error::Error::MasterDelegationFinalNonceReserved { .. })));
        assert!(wallet.delegation_store().by_anchor(&anchor_bytes).is_empty());
        assert_eq!(stealth.delegation_id(), None);
    }

    // Emulate partial apply: record exists in store, but account has no link to it.
    let record = response.delegations[0].clone();
    let existing_id = wallet.delegation_store().upsert(record, Some(request_id)).expect("upsert record");
    assert_eq!(stealth.master_anchor(), None);
    assert_eq!(stealth.delegation_id(), None);

    let location = wallet.store().location().expect("wallet location");
    let folder = location.data_root().expect("auxiliary storage");
    let StorageDescriptor::Internal(wallet_file) = location else { panic!("expected a file based wallet") };
    let wallet_file = PathBuf::from(wallet_file);
    let sidecar = PathBuf::from(&folder).join("delegations").join(network_id.to_string()).join("delegations.dlgt");
    wallet.delegation_store().save_to_storage(&folder, network_id, &wallet_secret).await.expect("save sidecar");
    let original = std::fs::read(&sidecar).expect("read sidecar");

    wallet
        .apply_master_delegation_response(&Secret::from("wrong password"), request.clone(), response.clone(), false)
        .await
        .expect_err("wrong password must fail");
    assert_eq!(stealth.master_anchor(), None);
    assert_eq!(stealth.delegation_id(), None);
    assert_eq!(std::fs::read(&sidecar).unwrap(), original);

    // Block replacement of only the main wallet file. The sidecar remains writable.
    let backup = wallet_file.with_extension("saved");
    std::fs::rename(&wallet_file, &backup).expect("move wallet file aside");
    std::fs::create_dir(&wallet_file).expect("block wallet file replacement");
    wallet
        .apply_master_delegation_response(&wallet_secret, request.clone(), response.clone(), false)
        .await
        .expect_err("wallet commit must fail");
    assert_eq!(std::fs::read(&sidecar).unwrap(), original);
    let reopened = DelegationStore::new();
    assert_eq!(reopened.load_from_storage(&folder, network_id, &wallet_secret).await.expect("reopen sidecar"), 1);
    assert!(reopened.by_id(existing_id).is_some());
    std::fs::remove_dir(&wallet_file).expect("unblock wallet file replacement");
    std::fs::rename(&backup, &wallet_file).expect("restore wallet file");
    let err = wallet
        .apply_master_delegation_response(&Secret::from("incorrect wallet password"), request.clone(), response.clone(), false)
        .await
        .expect_err("reject apply");
    assert!(matches!(err, Error::Chacha20poly1305(_)), "{err}");
    assert_eq!(stealth.master_anchor(), None);
    assert_eq!(stealth.delegation_id(), None);

    wallet.apply_master_delegation_response(&wallet_secret, request, response, false).await.expect("apply");

    assert_eq!(stealth.master_anchor(), Some(anchor_bytes));
    assert_eq!(stealth.delegation_id(), Some(existing_id));
}

/// A file based wallet with an active master and an active stealth account.
#[cfg(not(target_arch = "wasm32"))]
async fn delegation_wallet(
    folder: &std::path::Path,
    secret: &Secret,
    network_id: NetworkId,
) -> (Arc<Wallet>, Arc<StealthAccount>, [u8; 32]) {
    let store = Arc::new(crate::storage::local::interface::LocalStore::at_folder(folder.to_str().unwrap()));
    let wallet = Arc::new(Wallet::try_with_rpc(None, store, Some(network_id)).expect("wallet"));
    let args = WalletCreateArgs::new(Some("delegations".into()), None, EncryptionKind::XChaCha20Poly1305, None, true);
    wallet.clone().wallet_create(secret.clone(), args).await.expect("wallet create");

    let (seed_bytes, _, anchor) = make_seed_and_anchor(MlDsaLevel::Level2);
    let seed_cipher = encrypt_xchacha20poly1305(&seed_bytes, secret).expect("encrypt seed");
    let payload =
        MlDsaMasterPayload::new(MlDsaLevel::Level2, kaspa_wallet_keys::keypair_mldsa::MasterAnchor::new(anchor), seed_cipher);
    let master_key = PrvKeyData::try_new_mldsa_master(payload).expect("master key");
    let mnemonic = Mnemonic::random(WordCount::Words12, Language::English).expect("mnemonic");
    let stealth_key = PrvKeyData::try_new_from_mnemonic(mnemonic, None, EncryptionKind::XChaCha20Poly1305).expect("stealth key");
    let (master_key_id, stealth_key_id) = (master_key.id, stealth_key.id);
    for key in [master_key, stealth_key] {
        wallet.store().as_prv_key_data_store().unwrap().store(secret, key).await.expect("store key");
    }
    let master = wallet.create_account_mldsa_master(secret, master_key_id, MlDsaLevel::Level2, None).await.expect("master");
    let stealth = wallet.create_account_stealth(secret, stealth_key_id, None, None, Some(0)).await.expect("stealth");

    let guard = wallet.guard();
    let guard = guard.lock().await;
    wallet.activate_accounts(Some(&[*master.id(), *stealth.id()]), &guard).await.expect("activate accounts");
    let master = wallet.get_account_by_id(master.id(), &guard).await.unwrap().unwrap().downcast_arc::<MldsaMasterAccount>().unwrap();
    master.unlock_with_master_seed(&MasterSeed::from_slice(&seed_bytes).unwrap(), MlDsaLevel::Level2).await.expect("unlock master");
    let stealth = wallet.get_account_by_id(stealth.id(), &guard).await.unwrap().unwrap().downcast_arc::<StealthAccount>().unwrap();
    drop(guard);
    (wallet, stealth, anchor)
}

#[cfg(not(target_arch = "wasm32"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn failed_link_and_revocation_can_be_retried() {
    let dir = tempfile::tempdir().unwrap();
    let secret = Secret::from("delegation password");
    let network_id = NetworkId::with_suffix(NetworkType::Testnet, 17);
    let (wallet, stealth, anchor) = delegation_wallet(dir.path(), &secret, network_id).await;
    let crate::storage::interface::StorageDescriptor::Internal(file) = wallet.store().location().unwrap() else { panic!("file") };
    let (file, saved) = (std::path::PathBuf::from(&file), std::path::PathBuf::from(file + ".saved"));
    // A directory in place of the wallet file makes its replacement fail before anything is written.
    let block = || {
        std::fs::rename(&file, &saved).unwrap();
        std::fs::create_dir(&file).unwrap();
    };
    let unblock = || {
        std::fs::remove_dir(&file).unwrap();
        std::fs::rename(&saved, &file).unwrap();
    };

    block();
    wallet.link_stealth_to_master(&secret, *stealth.id(), anchor, 0, None).await.expect_err("blocked link");
    unblock();
    assert_eq!((stealth.master_anchor(), stealth.delegation_id()), (None, None));
    assert!(wallet.delegation_store().by_anchor(&anchor).is_empty());

    let id = wallet.link_stealth_to_master(&secret, *stealth.id(), anchor, 0, None).await.expect("link");
    block();
    wallet.revoke_delegation(&secret, id).await.expect_err("blocked revocation");
    unblock();
    assert_eq!((stealth.master_anchor(), stealth.delegation_id()), (Some(anchor), Some(id)));
    assert!(wallet.delegation_store().active_for_account(&anchor, stealth.id()).is_some());

    wallet.revoke_delegation(&secret, id).await.expect("a failed revocation can be repeated");
    assert_eq!(stealth.delegation_id(), None);
    assert!(wallet.delegation_store().active_for_account(&anchor, stealth.id()).is_none());
}

#[cfg(not(target_arch = "wasm32"))]
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn delegation_inventory_that_was_not_loaded_is_never_replaced() {
    use crate::storage::delegation_store::DelegationStore;

    let dir = tempfile::tempdir().unwrap();
    let secret = Secret::from("delegation password");
    let network_id = NetworkId::with_suffix(NetworkType::Testnet, 17);
    let (wallet, stealth, anchor) = delegation_wallet(dir.path(), &secret, network_id).await;
    let folder = wallet.store().location().unwrap().data_root().unwrap();
    let sidecar =
        |network: NetworkId| std::path::PathBuf::from(&folder).join("delegations").join(network.to_string()).join("delegations.dlgt");

    // Password changes used to leave the inventory encrypted with the previous password; opening ignores that error.
    DelegationStore::new().save_to_storage(&folder, network_id, &Secret::from("previous password")).await.unwrap();
    let bytes = std::fs::read(sidecar(network_id)).unwrap();
    wallet.link_stealth_to_master(&secret, *stealth.id(), anchor, 0, None).await.expect_err("unreadable inventory");
    assert_eq!(std::fs::read(sidecar(network_id)).unwrap(), bytes);
    std::fs::remove_file(sidecar(network_id)).unwrap();
    let id = wallet.link_stealth_to_master(&secret, *stealth.id(), anchor, 0, None).await.expect("link");
    // A different record that uses the nonce a new link would get.
    let mut record = wallet.delegation_store().by_id(id).unwrap();
    record.valid_until_daa = Some(7);
    record.signature[0] ^= 1;
    let stored = DelegationStore::new();
    stored.upsert(record, None).unwrap();
    stored.save_to_storage(&folder, network_id, &secret).await.unwrap();
    let bytes = std::fs::read(sidecar(network_id)).unwrap();

    // Another network was selected when the wallet was opened, so the inventory of this one is not in memory.
    wallet.delegation_store().clear();
    wallet.link_stealth_to_master(&secret, *stealth.id(), anchor, 0, None).await.expect_err("inventory of another network");
    assert_eq!(std::fs::read(sidecar(network_id)).unwrap(), bytes);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn link_delegation_requires_current_daa_when_valid_for_is_set() {
    let store = Wallet::resident_store().expect("resident store");
    let network_id = NetworkId::with_suffix(NetworkType::Testnet, 17);
    let wallet = Arc::new(Wallet::try_with_rpc(None, store, Some(network_id)).expect("wallet"));
    let wallet_secret = Secret::new(b"test-wallet-secret".to_vec());
    let args = WalletCreateArgs::new(Some("delegation-requires-daa".into()), None, EncryptionKind::XChaCha20Poly1305, None, true);
    wallet.clone().wallet_create(wallet_secret.clone(), args).await.expect("wallet create");

    // Create MLDSA master account (and activate it so it's discoverable by anchor)
    let (seed_bytes, _, anchor_bytes) = make_seed_and_anchor(MlDsaLevel::Level2);
    let seed_cipher = encrypt_xchacha20poly1305(&seed_bytes, &wallet_secret).expect("encrypt seed");
    let payload =
        MlDsaMasterPayload::new(MlDsaLevel::Level2, kaspa_wallet_keys::keypair_mldsa::MasterAnchor::new(anchor_bytes), seed_cipher);
    let prv_master = PrvKeyData::try_new_mldsa_master(payload).expect("prv master");
    let prv_master_id = prv_master.id;
    wallet.store().as_prv_key_data_store().expect("prv store").store(&wallet_secret, prv_master).await.expect("store master prv");
    let master = wallet
        .create_account_mldsa_master(&wallet_secret, prv_master_id, MlDsaLevel::Level2, Some("master".into()))
        .await
        .expect("create master");
    let master_id = *master.id();

    // Unlock the ACTIVE master account instance (link_stealth_to_master signs delegations)
    let guard = wallet.guard();
    let guard = guard.lock().await;
    wallet.activate_accounts(Some(&[master_id]), &guard).await.expect("activate master");
    let loaded = wallet.get_account_by_id(&master_id, &guard).await.expect("get master").expect("master missing");
    drop(guard);
    let master = loaded.downcast_arc::<MldsaMasterAccount>().expect("downcast master");
    let master_seed = MasterSeed::from_slice(&seed_bytes).expect("seed len");
    master.unlock_with_master_seed(&master_seed, MlDsaLevel::Level2).await.expect("unlock master");

    // Create stealth account (activated so store updates work)
    let mnemonic = Mnemonic::random(WordCount::Words12, Language::English).expect("mnemonic");
    let prv = PrvKeyData::try_new_from_mnemonic(mnemonic, None, EncryptionKind::XChaCha20Poly1305).expect("prv key data");
    let prv_id = prv.id;
    wallet.store().as_prv_key_data_store().expect("prv store").store(&wallet_secret, prv).await.expect("store prv");
    let stealth =
        wallet.create_account_stealth(&wallet_secret, prv_id, None, Some("stealth".into()), Some(0)).await.expect("create stealth");
    let stealth_id = *stealth.id();

    let guard = wallet.guard();
    let guard = guard.lock().await;
    wallet.activate_accounts(Some(&[stealth_id]), &guard).await.expect("activate stealth");
    drop(guard);

    // Sanity: without RPC connection we should not have a DAA score.
    assert!(wallet.current_daa_score().is_none(), "test requires disconnected wallet (no DAA score)");

    // Should fail deterministically: valid_for_daa needs current DAA score to compute absolute valid_until.
    let err =
        wallet.link_stealth_to_master(&wallet_secret, stealth_id, anchor_bytes, 0, Some(10_000)).await.expect_err("expected error");
    assert!(err.to_string().contains("valid_for_daa requires current DAA score"));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn link_delegation_requires_current_daa_when_window_is_set() {
    let store = Wallet::resident_store().expect("resident store");
    let network_id = NetworkId::with_suffix(NetworkType::Testnet, 17);
    let wallet = Arc::new(Wallet::try_with_rpc(None, store, Some(network_id)).expect("wallet"));
    let wallet_secret = Secret::new(b"test-wallet-secret".to_vec());
    let args =
        WalletCreateArgs::new(Some("delegation-window-requires-daa".into()), None, EncryptionKind::XChaCha20Poly1305, None, true);
    wallet.clone().wallet_create(wallet_secret.clone(), args).await.expect("wallet create");

    // Create MLDSA master account (and activate it so it's discoverable by anchor)
    let (seed_bytes, _, anchor_bytes) = make_seed_and_anchor(MlDsaLevel::Level2);
    let seed_cipher = encrypt_xchacha20poly1305(&seed_bytes, &wallet_secret).expect("encrypt seed");
    let payload =
        MlDsaMasterPayload::new(MlDsaLevel::Level2, kaspa_wallet_keys::keypair_mldsa::MasterAnchor::new(anchor_bytes), seed_cipher);
    let prv_master = PrvKeyData::try_new_mldsa_master(payload).expect("prv master");
    let prv_master_id = prv_master.id;
    wallet.store().as_prv_key_data_store().expect("prv store").store(&wallet_secret, prv_master).await.expect("store master prv");
    let master = wallet
        .create_account_mldsa_master(&wallet_secret, prv_master_id, MlDsaLevel::Level2, Some("master".into()))
        .await
        .expect("create master");
    let master_id = *master.id();

    // Unlock the ACTIVE master account instance (link_stealth_to_master signs delegations)
    let guard = wallet.guard();
    let guard = guard.lock().await;
    wallet.activate_accounts(Some(&[master_id]), &guard).await.expect("activate master");
    let loaded = wallet.get_account_by_id(&master_id, &guard).await.expect("get master").expect("master missing");
    drop(guard);
    let master = loaded.downcast_arc::<MldsaMasterAccount>().expect("downcast master");
    let master_seed = MasterSeed::from_slice(&seed_bytes).expect("seed len");
    master.unlock_with_master_seed(&master_seed, MlDsaLevel::Level2).await.expect("unlock master");

    // Create stealth account (activated so store updates work)
    let mnemonic = Mnemonic::random(WordCount::Words12, Language::English).expect("mnemonic");
    let prv = PrvKeyData::try_new_from_mnemonic(mnemonic, None, EncryptionKind::XChaCha20Poly1305).expect("prv key data");
    let prv_id = prv.id;
    wallet.store().as_prv_key_data_store().expect("prv store").store(&wallet_secret, prv).await.expect("store prv");
    let stealth =
        wallet.create_account_stealth(&wallet_secret, prv_id, None, Some("stealth".into()), Some(0)).await.expect("create stealth");
    let stealth_id = *stealth.id();

    let guard = wallet.guard();
    let guard = guard.lock().await;
    wallet.activate_accounts(Some(&[stealth_id]), &guard).await.expect("activate stealth");
    drop(guard);

    // Sanity: without RPC connection we should not have a DAA score.
    assert!(wallet.current_daa_score().is_none(), "test requires disconnected wallet (no DAA score)");

    // Should fail deterministically: window_daa needs current DAA score to compute absolute valid_from.
    let err = wallet.link_stealth_to_master(&wallet_secret, stealth_id, anchor_bytes, 10, None).await.expect_err("expected error");
    assert!(err.to_string().contains("window_daa requires current DAA score"));
}
