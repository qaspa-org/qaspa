//! SPIKE ONLY. Minimal JSON facade over the existing `kaspa_wallet_core::Wallet` pq_* methods for Electron main.
//! Secret handling: read from env/file INSIDE Rust (spike shortcut); production design = handle + OS keystore, see report.
use kaspa_addresses::Address;
use kaspa_consensus_core::tx::TransactionId;
use kaspa_wallet_core::error::Error as WErr;
use kaspa_wallet_core::prelude::*;
type WResult<T> = std::result::Result<T, WErr>;
use kaspa_wallet_core::storage::payment_keys::{OperationState, PaymentOperation};
use kaspa_wrpc_client::prelude::*;
use napi_derive::napi;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::{Arc, Mutex};
use tokio::runtime::Runtime;

struct Core {
    rt: Arc<Runtime>,
    wallet: Arc<Wallet>,
    secret: Secret,
}

// Explicit lifecycle: one owned tokio runtime, created by `start`, destroyed by `stop`; `start` again = reopen.
static CORE: Mutex<Option<Arc<Core>>> = Mutex::new(None);

fn err(e: impl std::fmt::Display) -> napi::Error {
    napi::Error::from_reason(e.to_string())
}

fn core() -> napi::Result<Arc<Core>> {
    CORE.lock().unwrap().clone().ok_or_else(|| err("core not started"))
}

fn read_secret() -> napi::Result<Secret> {
    // spike: env var or file (QASPA_SPIKE_SECRET_FILE); never crosses the JS boundary
    let s = match std::env::var("QASPA_SPIKE_SECRET_FILE") {
        Ok(p) => std::fs::read_to_string(p).map_err(err)?.trim().to_string(),
        Err(_) => std::env::var("QASPA_SPIKE_SECRET").map_err(|_| err("no secret source"))?,
    };
    Ok(Secret::from(s))
}

/// Run a future on the OWNED runtime (not napi's), so stop() really stops everything the wallet spawned.
async fn on_rt<T: Send + 'static>(c: &Arc<Core>, f: impl std::future::Future<Output = WResult<T>> + Send + 'static) -> napi::Result<T> {
    c.rt.spawn(f).await.map_err(err)?.map_err(err)
}

fn op_json(op: &PaymentOperation) -> Value {
    json!({
        "id": op.id, "state": serde_json::to_value(&op.state).unwrap(), "destination": op.destination,
        "amount": op.amount.to_string(), "fee": op.fee.to_string(), "max_fee": op.max_fee.to_string(),
        "attempts": op.attempts, "restored": op.restored,
        "txid": op.txid().map(|t| t.to_string()),
        "full_hash": op.full_hash().map(|h| h.to_string()),
        "inputs": op.inputs.iter().map(|i| json!({"outpoint": format!("{}:{}", TransactionId::from_bytes(i.transaction_id), i.index), "amount": i.amount.to_string()})).collect::<Vec<_>>(),
        "change": op.change.as_ref().map(|(_, a)| a.to_string()),
    })
}

/// Creates the runtime and the Wallet (local file store under $HOME), starts wallet tasks, connects to `url`.
#[napi]
pub async fn start(url: String, network: String) -> napi::Result<String> {
    if CORE.lock().unwrap().is_some() {
        return Err(err("already started"));
    }
    let store = std::env::var("QASPA_SPIKE_STORE").map_err(|_| err("missing isolated spike storage path"))?;
    unsafe { kaspa_wallet_core::storage::local::set_default_storage_folder(store).map_err(err)?; }
    let rt = Arc::new(tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().thread_name("qaspa-core").build().map_err(err)?);
    let secret = read_secret()?;
    let network_id = NetworkId::from_str(&network).map_err(err)?;
    let wallet = rt
        .spawn(async move {
            let wallet = Arc::new(Wallet::try_new(Wallet::local_store()?, None, Some(network_id))?);
            wallet.start().await?;
            let client = wallet.try_wrpc_client().ok_or_else(|| WErr::custom("no wRPC client"))?;
            let url = client.parse_url_with_network_type(url, network_id.into())?;
            let options = ConnectOptions { block_async_connect: true, strategy: ConnectStrategy::Fallback, url: Some(url), ..Default::default() };
            client.connect(Some(options)).await?;
            WResult::Ok(wallet)
        })
        .await
        .map_err(err)?
        .map_err(err)?;
    *CORE.lock().unwrap() = Some(Arc::new(Core { rt, wallet, secret }));
    Ok(json!({"started": true}).to_string())
}

/// Stops wallet tasks, drops the wallet and shuts the runtime down (bounded wait).
#[napi]
pub async fn stop() -> napi::Result<String> {
    let c = CORE.lock().unwrap().take().ok_or_else(|| err("not started"))?;
    let w = c.wallet.clone();
    let order = std::env::var("QASPA_SPIKE_STOP_ORDER").unwrap_or_else(|_| "disconnect_first".into());
    let timeouts = c.rt.spawn(async move {
        use std::time::Duration;
        let t = std::time::Instant::now();
        let dbg = std::env::var("QASPA_SPIKE_DEBUG").is_ok();
        let mut timed_out: Vec<&'static str> = vec![];
        let _ = w.close().await;
        macro_rules! step { ($name:expr, $fut:expr) => {
            if tokio::time::timeout(Duration::from_secs(5), $fut).await.is_err() { timed_out.push($name); }
            if dbg { eprintln!("stop: {} {:?}", $name, t.elapsed()); }
        } }
        if order == "stop_first" {
            step!("wallet.stop", w.stop());
            if let Some(cl) = w.try_wrpc_client() { step!("disconnect", cl.disconnect()); }
        } else {
            if let Some(cl) = w.try_wrpc_client() { step!("disconnect", cl.disconnect()); }
            step!("wallet.stop", w.stop());
        }
        timed_out
    }).await.map_err(err)?;
    if std::env::var("QASPA_SPIKE_DEBUG").is_ok() { eprintln!("stop: spawn done"); }
    let Core { rt, wallet, secret } = Arc::try_unwrap(c).map_err(|_| err("core still referenced by in-flight calls"))?;
    drop((wallet, secret));
    // Runtime must not be dropped inside an async context: hand it to a plain thread
    let rt = Arc::try_unwrap(rt).map_err(|_| err("runtime still referenced"))?;
    std::thread::spawn(move || rt.shutdown_timeout(std::time::Duration::from_secs(5))).join().map_err(|_| err("runtime shutdown panicked"))?;
    Ok(json!({"stopped": true, "timed_out_steps": timeouts}).to_string())
}

/// SPIKE SETUP ONLY: create a wallet file under $HOME/.kaspa and 1 receive + 1 change + 1 payout key, backed up and custody-acknowledged.
#[napi]
pub async fn create_wallet_with_keys(name: String, backup_path: String) -> napi::Result<String> {
    let c = core()?;
    let (w, s) = (c.wallet.clone(), c.secret.clone());
    let out = on_rt(&c, async move {
        let args = WalletCreateArgs::new(Some(name.clone()), Some(name.clone()), EncryptionKind::XChaCha20Poly1305, None, false);
        w.create_wallet(&s, args).await?;
        let guard = w.guard();
        let guard = guard.lock().await;
        w.open(&s, Some(name), WalletOpenArgs::default_with_legacy_accounts(), &guard).await?;
        drop(guard);
        let batch = w.pq_generate_keys(&s, 4, 4, 1).await?;
        let path = PathBuf::from(backup_path);
        let sha = w.pq_export_backup(&s, &path).await?;
        let sha2 = w.pq_verify_backup(&s, batch, &path).await?;
        w.pq_acknowledge_custody(&s, batch, sha2, "spike: disposable devnet test wallet").await?;
        Ok(json!({"batch": batch, "backup_sha256": hex::encode(sha)}))
    })
    .await?;
    Ok(out.to_string())
}

#[napi]
pub async fn open_wallet(name: String) -> napi::Result<String> {
    let c = core()?;
    let (w, s) = (c.wallet.clone(), c.secret.clone());
    on_rt(&c, async move {
        let guard = w.guard();
        let guard = guard.lock().await;
        w.open(&s, Some(name), WalletOpenArgs::default_with_legacy_accounts(), &guard).await?;
        Ok(())
    })
    .await?;
    Ok(json!({"opened": true}).to_string())
}

#[napi]
pub async fn balance() -> napi::Result<String> {
    let c = core()?;
    let (w, s) = (c.wallet.clone(), c.secret.clone());
    let b = on_rt(&c, async move { w.pq_balance(&s).await }).await?;
    Ok(json!({
        "total": b.total().to_string(), "spendable": b.spendable().to_string(), "daa": b.virtual_daa_score,
        "utxos": b.utxos.iter().map(|u| json!({"outpoint": format!("{}:{}", u.transaction_id, u.index), "amount": u.amount.to_string(), "mature": u.mature, "coinbase": u.is_coinbase, "reserved": u.reserved})).collect::<Vec<_>>(),
    })
    .to_string())
}

#[napi]
pub async fn new_address(operation: String) -> napi::Result<String> {
    let c = core()?;
    let (w, s) = (c.wallet.clone(), c.secret.clone());
    let a = on_rt(&c, async move { w.pq_receive_address(&s, &operation).await }).await?;
    Ok(json!({"address": a.to_string()}).to_string())
}

#[napi]
pub async fn payout_address() -> napi::Result<String> {
    let c = core()?;
    let (w, s) = (c.wallet.clone(), c.secret.clone());
    let a = on_rt(&c, async move { w.pq_payout_address(&s).await }).await?;
    Ok(json!({"address": a.to_string()}).to_string())
}

/// NOT SEPARABLE today: pq_send = intent -> Preparing -> select/sign -> Signed -> Submitting -> Submitted in ONE call.
/// So `send` is prepare+sign+submit; there is no unsigned PaymentPlan to show to the user.
#[napi]
pub async fn send(destination: String, amount: String, max_fee: String) -> napi::Result<String> {
    let c = core()?;
    let (w, s) = (c.wallet.clone(), c.secret.clone());
    let op = on_rt(&c, async move {
        let dest = Address::try_from(destination.as_str())?;
        let amount: u64 = amount.parse().map_err(|e: std::num::ParseIntError| WErr::custom(e.to_string()))?;
        let max_fee: u64 = max_fee.parse().map_err(|e: std::num::ParseIntError| WErr::custom(e.to_string()))?;
        w.pq_send(&s, &dest, amount, max_fee, false, None).await
    })
    .await?;
    Ok(op_json(&op).to_string())
}

#[napi]
pub async fn list_operations() -> napi::Result<String> {
    let c = core()?;
    let (w, s) = (c.wallet.clone(), c.secret.clone());
    let inv = on_rt(&c, async move { w.pq_inventory(&s).await }).await?;
    Ok(Value::Array(inv.operations().iter().map(op_json).collect()).to_string())
}

/// Reads the operation and reconciles it with the node (read-only on the chain).
#[napi]
pub async fn operation(id: String, reconcile: bool) -> napi::Result<String> {
    let c = core()?;
    let (w, s) = (c.wallet.clone(), c.secret.clone());
    let op = on_rt(&c, async move { if reconcile { w.pq_reconcile(&s, &id).await } else { w.pq_operation(&s, &id).await } }).await?;
    Ok(op_json(&op).to_string())
}

#[napi]
pub async fn resume(id: String) -> napi::Result<String> {
    let c = core()?;
    let (w, s) = (c.wallet.clone(), c.secret.clone());
    let op = on_rt(&c, async move { w.pq_resume(&s, &id, false).await }).await?;
    Ok(op_json(&op).to_string())
}

#[napi]
pub async fn cancel(id: String) -> napi::Result<String> {
    let c = core()?;
    let (w, s) = (c.wallet.clone(), c.secret.clone());
    let op = on_rt(&c, async move { w.pq_cancel(&s, &id).await }).await?;
    Ok(op_json(&op).to_string())
}

#[allow(dead_code)]
fn _state_is_terminal(s: &OperationState) -> bool {
    matches!(s, OperationState::Accepted | OperationState::Cancelled | OperationState::Abandoned)
}

/// SPIKE SETUP ONLY: another covered batch (change keys are single-use: one per payment operation).
#[napi]
pub async fn extend_keys(backup_path: String) -> napi::Result<String> {
    let c = core()?;
    let (w, s) = (c.wallet.clone(), c.secret.clone());
    let out = on_rt(&c, async move {
        let batch = w.pq_generate_keys(&s, 2, 16, 1).await?;
        let path = PathBuf::from(backup_path);
        let sha = w.pq_export_backup(&s, &path).await?;
        let sha2 = w.pq_verify_backup(&s, batch, &path).await?;
        w.pq_acknowledge_custody(&s, batch, sha2, "spike: disposable devnet test wallet").await?;
        Ok(json!({"batch": batch, "backup_sha256": hex::encode(sha)}))
    })
    .await?;
    Ok(out.to_string())
}

/// The exact signed transaction the journal holds for an operation: txid, full hash (covers witnesses) and the
/// serialized bytes (serde JSON of the consensus Transaction, hex). Used to prove a resubmission is byte-identical.
#[napi]
pub async fn signed_tx(id: String) -> napi::Result<String> {
    let c = core()?;
    let (w, s) = (c.wallet.clone(), c.secret.clone());
    let op = on_rt(&c, async move { w.pq_operation(&s, &id).await }).await?;
    let tx = op.transaction.as_ref().ok_or_else(|| err("operation has no signed transaction"))?;
    let bytes = serde_json::to_vec(tx).map_err(err)?;
    Ok(json!({"txid": op.txid().map(|t| t.to_string()), "full_hash": op.full_hash().map(|h| h.to_string()), "len": bytes.len(), "tx_hex": hex::encode(bytes)}).to_string())
}

/// RESEARCH ONLY: read-only approximation, not an authorized payment plan.
/// No key reconstruction, no signature, no operation reservation or submission.
#[napi]
pub async fn preview_payment(destination: String, amount: String) -> napi::Result<String> {
    use kaspa_rpc_core::{RpcTransactionOutpoint, RpcUtxoEntry, RpcUtxosByAddressesEntry};
    use kaspa_wallet_core::tx::{Fees, Generator, GeneratorSettings, PaymentDestination, PaymentOutput};
    use kaspa_wallet_core::utxo::UtxoEntryReference;
    use kaspa_wallet_core::wallet::payments::PQ_FEE_RATE;
    let c = core()?;
    let (w, s) = (c.wallet.clone(), c.secret.clone());
    let result = on_rt(&c, async move {
        let dest = Address::try_from(destination.as_str())?;
        let amount: u64 = amount.parse().map_err(|e: std::num::ParseIntError| WErr::custom(e.to_string()))?;
        let network = w.network_id()?;
        w.pq_verify_node().await?;
        let b = w.pq_balance(&s).await?;
        let daa = b.virtual_daa_score;
        let mut candidates: Vec<_> = b.utxos.into_iter().filter(|u| u.mature && !u.reserved).collect();
        candidates.sort_by_key(|u| std::cmp::Reverse(u.amount));
        let entries = candidates.into_iter().map(|u| {
            let script = kaspa_txscript::pay_to_address_script(&u.address).map_err(|e| WErr::custom(e.to_string()))?;
            Ok(RpcUtxosByAddressesEntry {
                address: Some(u.address),
                outpoint: RpcTransactionOutpoint { transaction_id: u.transaction_id, index: u.index },
                utxo_entry: RpcUtxoEntry::new(u.amount, script, u.block_daa_score, u.is_coinbase),
            })
        }).collect::<WResult<Vec<_>>>()?;
        let settings = GeneratorSettings::try_new_with_iterator(
            network, Box::new(entries.into_iter().map(UtxoEntryReference::from)), None,
            dest.clone(), 1, 1, PaymentDestination::from(PaymentOutput::new(dest.clone(), amount)),
            Some(PQ_FEE_RATE), Fees::SenderPays(0), None, None, None,
        )?.with_include_delegation_id(false);
        let generator = Generator::try_new(settings, None, None)?;
        let pending = generator.generate_transaction()?.ok_or_else(|| WErr::custom("no transaction"))?;
        if !pending.is_final() || generator.generate_transaction()?.is_some() { return Err(WErr::custom("multiple transactions unsupported")); }
        let fee = pending.fees();
        let debit = amount.checked_add(fee).ok_or_else(|| WErr::custom("debit overflow"))?;
        let tx = pending.transaction();
        let output_sum = tx.outputs.iter().try_fold(0u64, |sum, o| sum.checked_add(o.value)).ok_or_else(|| WErr::custom("output overflow"))?;
        let actual_fee = pending.aggregate_input_value().checked_sub(output_sum).ok_or_else(|| WErr::custom("outputs exceed inputs"))?;
        if actual_fee != fee { return Err(WErr::custom(format!("generator fee mismatch: metadata={fee} outputs={actual_fee}"))); }
        let change = match pending.change_output_index() {
            Some(index) => tx.outputs.get(index).ok_or_else(|| WErr::custom("invalid change index"))?.value,
            None => 0,
        };
        Ok(json!({"network":network.to_string(), "destination":dest.to_string(), "amount":amount.to_string(),
                  "fee":fee.to_string(), "debit":debit.to_string(), "change":change.to_string(),
                  "change_metadata":pending.change_value().to_string(), "input_total":pending.aggregate_input_value().to_string(),
                  "inputs":tx.inputs.len(), "outputs":tx.outputs.len(), "daa":daa, "signed":false, "reserved":false}))
    }).await?;
    Ok(result.to_string())
}

/// Research-only selected-chain observation; does not modify chain state.
#[napi]
pub async fn chain_info() -> napi::Result<String> {
    use kaspa_rpc_core::api::rpc::RpcApi;
    let c = core()?; let w = c.wallet.clone();
    let info = on_rt(&c, async move { Ok(w.rpc_api().get_block_dag_info().await?) }).await?;
    Ok(json!({"sink":info.sink.to_string(),"daa":info.virtual_daa_score,"blocks":info.block_count}).to_string())
}

/// Compare a previous selected sink with the node current selected chain.
#[napi]
pub async fn chain_delta(start_hash: String) -> napi::Result<String> {
    use kaspa_rpc_core::api::rpc::RpcApi;
    let c = core()?; let w = c.wallet.clone();
    let result = on_rt(&c, async move {
        let start = start_hash.parse().map_err(|e| WErr::custom(format!("invalid hash: {e}")))?;
        let d = w.rpc_api().get_virtual_chain_from_block(start, true, None).await?;
        Ok(json!({"removed":d.removed_chain_block_hashes.iter().map(ToString::to_string).collect::<Vec<_>>(),
                  "added":d.added_chain_block_hashes.iter().map(ToString::to_string).collect::<Vec<_>>() }))
    }).await?;
    Ok(result.to_string())
}
