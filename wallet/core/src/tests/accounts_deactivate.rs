//! `AccountsDeactivate` holds the wallet guard while it stops accounts and releases it afterwards (#113).
//!
//! `Wallet::deactivate_accounts` used to lock the guard its caller already held. The mutex is not reentrant, so every
//! request waited on its own lock forever and every later guarded operation on the wallet waited behind it.

use crate::api::traits::WalletApi;
use crate::encryption::EncryptionKind;
use crate::imports::*;
use crate::storage::keydata::PrvKeyData;
use crate::wallet::Wallet;
use crate::wallet::args::WalletCreateArgs;
use kaspa_bip32::{Language, Mnemonic, WordCount};
use kaspa_consensus_core::network::{NetworkId, NetworkType};
use kaspa_wallet_keys::secret::Secret;
use std::time::Duration;

/// Far above the time a resident wallet needs to stop two accounts; reaching it means the call is stuck.
const LIMIT: Duration = Duration::from_secs(30);

fn secret() -> Secret {
    Secret::new(b"deactivate-test-secret".to_vec())
}

/// A resident wallet with two stealth accounts, both active.
async fn wallet_with_two_active_accounts() -> (Arc<Wallet>, AccountId, AccountId) {
    let store = Wallet::resident_store().unwrap();
    let wallet = Arc::new(Wallet::try_with_rpc(None, store, Some(NetworkId::with_suffix(NetworkType::Testnet, 17))).expect("wallet"));
    let args =
        WalletCreateArgs::new(Some("deactivate".into()), Some("deactivate".into()), EncryptionKind::XChaCha20Poly1305, None, true);
    wallet.clone().wallet_create(secret(), args).await.expect("wallet create");

    let mut ids = Vec::new();
    for name in ["first", "second"] {
        let mnemonic = Mnemonic::random(WordCount::Words12, Language::English).expect("mnemonic");
        let prv = PrvKeyData::try_new_from_mnemonic(mnemonic, None, EncryptionKind::XChaCha20Poly1305).expect("prv key data");
        let prv_id = prv.id;
        wallet.store().as_prv_key_data_store().expect("prv store").store(&secret(), prv).await.expect("store prv");
        let account = wallet.create_account_stealth(&secret(), prv_id, None, Some(name.into()), Some(0)).await.expect("stealth");
        ids.push(*account.id());
    }
    tokio::time::timeout(LIMIT, wallet.clone().accounts_activate(Some(ids.clone())))
        .await
        .expect("activate in time")
        .expect("activate");
    assert!(ids.iter().all(|id| wallet.active_accounts().get(id).is_some()), "both accounts are active");
    (wallet, ids[0], ids[1])
}

async fn guard_is_free(wallet: &Arc<Wallet>) {
    let guard = wallet.guard();
    let _held = tokio::time::timeout(LIMIT, guard.lock()).await.expect("the wallet guard is released after deactivation");
}

/// A request with ids stops exactly those accounts, returns, and leaves the guard free for the next guarded operation.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn deactivating_listed_accounts_returns_and_releases_the_guard() {
    let (wallet, first, second) = wallet_with_two_active_accounts().await;

    tokio::time::timeout(LIMIT, wallet.clone().accounts_deactivate(Some(vec![first])))
        .await
        .expect("AccountsDeactivate returns instead of waiting on the guard its caller holds")
        .expect("deactivate");
    assert!(wallet.active_accounts().get(&first).is_none(), "the listed account is deactivated");
    assert!(wallet.active_accounts().get(&second).is_some(), "an account that was not listed stays active");

    guard_is_free(&wallet).await;
    // the next guarded operation runs: the account is activated again through the same API
    tokio::time::timeout(LIMIT, wallet.clone().accounts_activate(Some(vec![first])))
        .await
        .expect("activate in time")
        .expect("activate");
    assert!(wallet.active_accounts().get(&first).is_some(), "the account is active again");
}

/// A request without ids stops every active account and also releases the guard.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn deactivating_all_accounts_returns_and_releases_the_guard() {
    let (wallet, first, second) = wallet_with_two_active_accounts().await;

    tokio::time::timeout(LIMIT, wallet.clone().accounts_deactivate(None))
        .await
        .expect("AccountsDeactivate returns")
        .expect("deactivate");
    assert!(wallet.active_accounts().get(&first).is_none() && wallet.active_accounts().get(&second).is_none(), "nothing is active");

    guard_is_free(&wallet).await;
}

/// An id that is not active is refused with `AccountNotFound`; the refusal also releases the guard.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_refused_deactivation_releases_the_guard() {
    let (wallet, first, _) = wallet_with_two_active_accounts().await;
    tokio::time::timeout(LIMIT, wallet.clone().accounts_deactivate(Some(vec![first]))).await.expect("returns").expect("deactivate");

    let err = tokio::time::timeout(LIMIT, wallet.clone().accounts_deactivate(Some(vec![first])))
        .await
        .expect("returns")
        .expect_err("an inactive account is refused");
    assert!(matches!(err, Error::AccountNotFound(id) if id == first), "{err}");

    guard_is_free(&wallet).await;
}
