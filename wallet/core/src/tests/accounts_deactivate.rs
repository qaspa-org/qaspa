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
    let events = wallet.multiplexer().channel();

    tokio::time::timeout(LIMIT, wallet.clone().accounts_deactivate(None))
        .await
        .expect("AccountsDeactivate returns")
        .expect("deactivate");
    assert!(wallet.active_accounts().get(&first).is_none() && wallet.active_accounts().get(&second).is_none(), "nothing is active");
    let mut reported = deactivation_events(&events);
    assert_eq!(reported.len(), 1, "exactly one AccountDeactivation event: {reported:?}");
    reported[0].sort();
    let mut expected = vec![first, second];
    expected.sort();
    assert_eq!(reported[0], expected, "the event names both accounts");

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

/// Stands in for an active account whose `stop()` fails before it disconnects, so it stays in the active map.
struct FailsToStop {
    inner: Arc<crate::account::Inner>,
}

impl FailsToStop {
    /// Replaces the active account `id` with a double that shares its id.
    fn replace(wallet: &Arc<Wallet>, id: &AccountId) {
        let real = wallet.active_accounts().get(id).expect("active");
        let inner = Arc::new(crate::account::Inner::new(wallet, *id, *real.storage_key(), Default::default()));
        wallet.active_accounts().insert(Arc::new(FailsToStop { inner }));
    }
}

#[async_trait]
impl Account for FailsToStop {
    fn inner(&self) -> &Arc<crate::account::Inner> {
        &self.inner
    }

    fn account_kind(&self) -> AccountKind {
        "test-fails-to-stop".into()
    }

    fn as_dyn_arc(self: Arc<Self>) -> Arc<dyn Account> {
        self
    }

    fn sig_op_count(&self) -> u8 {
        unreachable!()
    }

    fn minimum_signatures(&self) -> u16 {
        unreachable!()
    }

    fn receive_address(&self) -> Result<Address> {
        Err(Error::NotImplemented)
    }

    fn change_address(&self) -> Result<Address> {
        Err(Error::NotImplemented)
    }

    fn to_storage(&self) -> Result<AccountStorage> {
        Err(Error::NotImplemented)
    }

    fn metadata(&self) -> Result<Option<AccountMetadata>> {
        Err(Error::NotImplemented)
    }

    fn descriptor(&self) -> Result<AccountDescriptor> {
        Err(Error::NotImplemented)
    }

    async fn stop(self: Arc<Self>) -> Result<()> {
        Err(Error::Custom("stop failed (test)".into()))
    }
}

/// The ids of every `AccountDeactivation` event already delivered to `events`.
fn deactivation_events(events: &workflow_core::channel::MultiplexerChannel<Box<Events>>) -> Vec<Vec<AccountId>> {
    let mut seen = Vec::new();
    while let Ok(event) = events.receiver.try_recv() {
        if let Events::AccountDeactivation { ids } = *event {
            seen.push(ids);
        }
    }
    seen
}

/// #128: one of two accounts fails to stop. The caller gets that error, the other account is stopped, and the
/// `AccountDeactivation` event names exactly the stopped one, both for an explicit list and for "every active account".
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_failed_stop_still_reports_the_accounts_that_stopped() {
    for explicit in [true, false] {
        let (wallet, first, second) = wallet_with_two_active_accounts().await;
        FailsToStop::replace(&wallet, &second);
        let events = wallet.multiplexer().channel();

        let ids = explicit.then(|| vec![first, second]);
        let err = tokio::time::timeout(LIMIT, wallet.clone().accounts_deactivate(ids))
            .await
            .expect("returns")
            .expect_err("the failed stop reaches the caller");
        assert!(err.to_string().contains("stop failed (test)"), "explicit={explicit}: {err}");
        assert!(wallet.active_accounts().get(&first).is_none(), "explicit={explicit}: the other account is stopped");
        assert!(wallet.active_accounts().get(&second).is_some(), "explicit={explicit}: the failed account is still active");
        assert_eq!(deactivation_events(&events), vec![vec![first]], "explicit={explicit}: one event naming the stopped account");

        guard_is_free(&wallet).await;
    }
}

/// When every stop fails nothing changed state, so no `AccountDeactivation` event is sent.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn no_event_when_no_account_stopped() {
    let (wallet, first, second) = wallet_with_two_active_accounts().await;
    FailsToStop::replace(&wallet, &first);
    FailsToStop::replace(&wallet, &second);
    let events = wallet.multiplexer().channel();

    tokio::time::timeout(LIMIT, wallet.clone().accounts_deactivate(None)).await.expect("returns").expect_err("both stops fail");
    assert!(wallet.active_accounts().get(&first).is_some() && wallet.active_accounts().get(&second).is_some(), "both stay active");
    assert!(deactivation_events(&events).is_empty(), "no account stopped, so no event");
}
