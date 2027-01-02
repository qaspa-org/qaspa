//!
//! `pq`: the supported Stage B wallet path (P1-07) for compact PQ payments on an explicitly selected known PQ profile. Every command goes through
//! the wallet backend in `kaspa_wallet_core::wallet::payments`; amounts are integer sompi.
//!

use crate::imports::*;
use kaspa_wallet_core::storage::local::WalletStorage;
use kaspa_wallet_core::storage::payment_keys::{KeyState, OperationState, PaymentKeyInventory, PaymentOperation};
use kaspa_wallet_core::wallet::payments::PqPaymentStatus;
use std::path::PathBuf;

#[derive(Default, Handler)]
#[help("Compact PQ payments: keys, backup, receive, balance, send, status, restore (devnet, testnet-2 or testnet-3)")]
pub struct Pq;

const USAGE: &str = "\
pq create <name>                      create an empty wallet (asks the password twice)
pq open <name>                        open a wallet
pq restore <backup-file>              import a verified backup into this wallet folder, then open it
pq root create                        a 24-word root for an EMPTY devnet or testnet-2 wallet only
pq root show                          the words again, only while the root awaits confirmation
pq root restore                       recover a root into this EMPTY wallet from its 24 words (hidden): every
                                      supported slot is retained and watched; no fresh address is issued
pq root confirm <statement...>        re-enter the 24 words (hidden) and state where they are kept; then
                                      receive, change and payout addresses are derived from the root
pq keys generate <receive> <change> <payout>
pq keys list                          capacity, supported formats, batches and retained addresses
pq backup export <file>               write the wallet export (never overwrites)
pq backup verify <batch> <file>       restore the file in isolation and record it as the batch's backup
pq backup custody <batch> <sha256> <statement...>
pq receive <operation>                a covered receive address for this operation
pq payout                             the configured covered payout address
pq balance                            the node's current view of every owned destination
pq watch <seconds>                    follow the node's notifications for every owned destination
pq send <address> <amount-sompi> <max-fee-sompi> [separate] [from=<txid:index>,...]
                                      a new payment; prints its operation id. Refused while an unresolved
                                      payment has the same destination and amount, unless `separate`
pq send-from <source> <address> <amount-sompi> <max-fee-sompi>
                                      a new payment from one bounded source page
pq status-chain <operation>           reconcile without scanning address UTXOs
pq resume-chain <operation> [restored] retry signed bytes without scanning address UTXOs
pq send-all <address> <max-fee-sompi> [separate]
                                      every mature unreserved output within the profile limit, no change;
                                      the recipient's output pays the fee
pq status [<operation>]               saved operations (with an id: reconciled with the node)
pq resume <operation> [restored]      the only retry: resubmits the original signed bytes (never re-signs);
                                      `restored` confirms resubmitting a signed operation restored from a backup
pq cancel <operation>                 cancel an operation that was never submitted";

impl Pq {
    async fn main(self: Arc<Self>, ctx: &Arc<dyn Context>, mut argv: Vec<String>, _cmd: &str) -> Result<()> {
        let ctx = ctx.clone().downcast_arc::<KaspaCli>()?;
        if argv.is_empty() {
            tprintln!(ctx, "{USAGE}");
            return Ok(());
        }
        let op = argv.remove(0);
        let wallet = ctx.wallet();
        let arg = |i: usize| argv.get(i).cloned().ok_or_else(|| Error::custom(format!("missing argument\n{USAGE}")));
        let batch_id = |i: usize| -> Result<u32> { arg(i)?.parse::<u32>().map_err(|e| Error::custom(format!("batch: {e}"))) };
        let int = |i: usize| -> Result<u64> { arg(i)?.parse::<u64>().map_err(|e| Error::custom(format!("argument {}: {e}", i + 1))) };
        let profile = wallet.pq_profile()?;
        if op == "root" {
            // Refuse unsupported modes before asking for passwords or recovery words.
            kaspa_wallet_core::wallet::payments::pq_root_context(profile)?;
            tprintln!(
                ctx,
                "root profile: {} chain={} suite={}",
                profile.name(),
                faster_hex::hex_string(&profile.chain_id()),
                profile.payment_suite().suite_byte()
            );
        }
        if op == "status" || (op == "keys" && argv.first().is_some_and(|arg| arg == "list")) {
            let format = WalletStorage::format();
            let suite = profile.payment_suite();
            let root = if suite.suite_byte() == format.root_payment_suite {
                format!("v{} slots=0..{}", format.root_derivation_version, format.root_slot_count - 1)
            } else {
                "unsupported".to_string()
            };
            tprintln!(
                ctx,
                "payment profile: {} suite={} standard_inputs={} root={root}",
                profile.name(),
                suite.suite_byte(),
                kaspa_consensus_core::mass::pq_standard_max_inputs(suite)
            );
        }
        match op.as_str() {
            "create" => {
                let name = arg(0)?;
                let secret = ctx.term().ask(true, "Enter wallet password: ").await?;
                if secret.is_empty() || secret != ctx.term().ask(true, "Re-enter wallet password: ").await? {
                    return Err(Error::custom("passwords are empty or do not match"));
                }
                let args = WalletCreateArgs::new(Some(name.clone()), Some(name), EncryptionKind::XChaCha20Poly1305, None, false);
                let (descriptor, location) = wallet.create_wallet(&Secret::from(secret), args).await?;
                tprintln!(ctx, "created wallet {} at {location}", descriptor.filename);
            }
            "open" => {
                let secret = self.secret(&ctx).await?;
                let guard = wallet.guard();
                let guard = guard.lock().await;
                wallet.open(&secret, Some(arg(0)?), WalletOpenArgs::default_with_legacy_accounts(), &guard).await?;
                tprintln!(ctx, "opened {}", arg(0)?);
            }
            "restore" => {
                let path = PathBuf::from(arg(0)?);
                let artifact = std::fs::read(&path)?;
                let secret = self.secret(&ctx).await?;
                wallet.pq_check_backup_profile(&secret, &artifact)?;
                // Import uses a new, non-overwriting file. A refusal must leave the live session usable.
                let descriptor = wallet.store().wallet_import(&secret, &artifact).await?;
                wallet.close().await?;
                let guard = wallet.guard();
                let guard = guard.lock().await;
                wallet
                    .open(&secret, Some(descriptor.filename.clone()), WalletOpenArgs::default_with_legacy_accounts(), &guard)
                    .await?;
                let inventory = wallet.pq_inventory(&secret).await?;
                tprintln!(
                    ctx,
                    "restored {} from {}: {} keys in {} batches",
                    descriptor.filename,
                    path.display(),
                    inventory.keys().len(),
                    inventory.batches().len()
                );
                tprintln!(ctx, "keys handed out after this backup cannot be known: unallocated keys are retired, not reused");
                tprintln!(ctx, "the backup holds keys and the operations saved when it was made; later sends are not in it");
            }
            "root" => match arg(0)?.as_str() {
                "create" | "show" => {
                    let secret = self.secret(&ctx).await?;
                    let words = if arg(0)? == "create" {
                        wallet.pq_create_root(&secret).await?
                    } else {
                        wallet.pq_pending_root_words(&secret).await?
                    };
                    tprintln!(ctx, "Testnet root (derivation v1): use only on test networks, never for real funds");
                    tprintln!(
                        ctx,
                        "write these 24 words down and keep them offline; anyone with them controls every address of this root:"
                    );
                    for (i, word) in words.split(' ').enumerate() {
                        tprintln!(ctx, "  {:>2}. {word}", i + 1);
                    }
                    tprintln!(ctx, "no address exists yet: run `pq root confirm <where you keep them>` and re-enter the words");
                }
                "restore" => {
                    let secret = self.secret(&ctx).await?;
                    let profile = wallet.pq_profile()?;
                    tprintln!(
                        ctx,
                        "recovering a Testnet root (derivation v1) on {} (chain {}): the same words on another chain derive another wallet",
                        profile.name(),
                        faster_hex::hex_string(&profile.params().pq_chain_id.unwrap_or_default())
                    );
                    let words = zeroize::Zeroizing::new(ctx.term().ask(true, "Enter the 24 recovery words: ").await?);
                    let retained = wallet.pq_restore_root(&secret, &words).await?;
                    tprintln!(ctx, "root recovered in recovery mode: {retained} slots retained and watched; run `pq balance`");
                    tprintln!(ctx, "words alone cannot restore earlier payments, labels or which addresses were handed out");
                }
                "confirm" => {
                    let statement = argv[1..].join(" ");
                    let secret = self.secret(&ctx).await?;
                    let inventory = wallet.pq_inventory(&secret).await?;
                    if let Some(root) = inventory.root().filter(|root| root.confirmation_acknowledges_reuse()) {
                        if root.is_exhausted() {
                            tprintln!(
                                ctx,
                                "every ordinary slot of this root has been issued: confirming moves it to recovery mode for good"
                            );
                        } else {
                            tprintln!(ctx, "this root is in recovery mode");
                        }
                        tprintln!(ctx, "confirming acknowledges that new receives, change and payouts");
                        tprintln!(
                            ctx,
                            "REUSE its three recovery addresses (slots 0, 1, 2), visible to anyone who sees them on chain;"
                        );
                        tprintln!(
                            ctx,
                            "no fresh address is ever derived again. For fresh addresses, create a new root and pay yourself."
                        );
                    }
                    let words = zeroize::Zeroizing::new(ctx.term().ask(true, "Enter the 24 recovery words: ").await?);
                    let mode = wallet.pq_confirm_root(&secret, &words, &statement).await?;
                    if mode == kaspa_wallet_core::storage::payment_root::RootMode::Recovery {
                        tprintln!(ctx, "recovery confirmed: receive, change and payout reuse the recovery addresses");
                    } else {
                        tprintln!(ctx, "root confirmed: receive, change and payout addresses are now derived from it");
                    }
                }
                _ => tprintln!(ctx, "{USAGE}"),
            },
            "keys" => match arg(0)?.as_str() {
                "generate" => {
                    let secret = self.secret(&ctx).await?;
                    let batch = wallet.pq_generate_keys(&secret, int(1)? as usize, int(2)? as usize, int(3)? as usize).await?;
                    tprintln!(
                        ctx,
                        "batch {batch} generated and saved, NOT covered: export, verify and acknowledge custody before use"
                    );
                }
                "list" => {
                    let secret = self.secret(&ctx).await?;
                    let inventory = wallet.pq_inventory(&secret).await?;
                    self.print_capacity(&ctx, &inventory);
                    let format = WalletStorage::format();
                    tprintln!(
                        ctx,
                        "supported formats: container read=0..{} write={}; payload read=0..{} write={}; PQ payload={}..{} (older payloads have no PQ keys)",
                        format.container_read_max,
                        format.container_write,
                        format.payload_read_max,
                        format.payload_write,
                        format.pq_payload_read_min,
                        format.payload_read_max
                    );
                    tprintln!(
                        ctx,
                        "payment key material: kind={} version={} suite={} seed_bytes={}",
                        format.payment_material_kind,
                        format.payment_material_version,
                        format.write_suite_by_profile[profile.name()],
                        format.payment_seed_bytes
                    );
                    if let Some(root) = inventory.root() {
                        let state = match (root.mode(), root.coverage()) {
                            (kaspa_wallet_core::storage::payment_root::RootMode::Recovery, _) => "recovery mode (no fresh slots)",
                            (_, None) => "awaiting confirmation (no addresses)",
                            (_, Some(_)) => "confirmed",
                        };
                        let first = kaspa_wallet_keys::pq_payment_derivation::PQ_ROOT_FIRST_FRESH_SLOT;
                        let end = kaspa_wallet_keys::pq_payment_derivation::PQ_ROOT_SLOT_COUNT;
                        tprintln!(
                            ctx,
                            "root (derivation v{}): {state}; ordinary slots issued {} of {}, derived keys retained {}",
                            root.derivation_version,
                            root.next_slot() - first,
                            end - first,
                            root.slots().len()
                        );
                    }
                    for batch in inventory.batches() {
                        let coverage = match batch.coverage() {
                            Some(c) if c.custody.is_some() => format!("covered by {}", c.artifact_sha256.as_slice().to_hex()),
                            Some(c) => format!("verified {} (no custody acknowledgement)", c.artifact_sha256.as_slice().to_hex()),
                            None => "uncovered".to_string(),
                        };
                        tprintln!(ctx, "batch {} {}: {coverage}", batch.id, batch.digest().as_slice().to_hex());
                    }
                    for key in inventory.keys() {
                        let address = inventory.listed_destination(key)?;
                        let state = match key.state() {
                            KeyState::Fresh => "fresh".to_string(),
                            KeyState::Allocated(op) => format!("allocated to {op}"),
                            KeyState::Retired => "retired".to_string(),
                        };
                        // a root key also names its slot (root wallet plan A9: early, middle and final slots are checked)
                        let slot = inventory
                            .root()
                            .and_then(|root| root.slots().iter().find(|a| a.commitment == key.commitment))
                            .map(|a| format!(" slot {}", a.slot))
                            .unwrap_or_default();
                        tprintln!(ctx, "  batch {} {:?}{slot} {address} {state}", key.batch, key.role);
                    }
                }
                _ => tprintln!(ctx, "{USAGE}"),
            },
            "backup" => match arg(0)?.as_str() {
                "export" => {
                    let secret = self.secret(&ctx).await?;
                    let sha = wallet.pq_export_backup(&secret, &PathBuf::from(arg(1)?)).await?;
                    tprintln!(ctx, "backup written: sha256 {}", sha.as_slice().to_hex());
                    tprintln!(ctx, "it opens with the CURRENT wallet password only; keep a copy outside this device");
                }
                "verify" => {
                    let secret = self.secret(&ctx).await?;
                    let sha = wallet.pq_verify_backup(&secret, batch_id(1)?, &PathBuf::from(arg(2)?)).await?;
                    tprintln!(ctx, "batch {} restores exactly from {}: sha256 {}", arg(1)?, arg(2)?, sha.as_slice().to_hex());
                }
                "custody" => {
                    let mut sha = [0u8; 32];
                    faster_hex::hex_decode(arg(2)?.as_bytes(), &mut sha).map_err(|_| Error::custom("sha256: 64 hex digits"))?;
                    let statement = argv[3..].join(" ");
                    let secret = self.secret(&ctx).await?;
                    wallet.pq_acknowledge_custody(&secret, batch_id(1)?, sha, &statement).await?;
                    tprintln!(ctx, "batch {} covered", arg(1)?);
                }
                _ => tprintln!(ctx, "{USAGE}"),
            },
            "receive" => {
                let secret = self.secret(&ctx).await?;
                tprintln!(ctx, "{}", wallet.pq_receive_address(&secret, &arg(0)?).await?);
            }
            "payout" => {
                let secret = self.secret(&ctx).await?;
                tprintln!(ctx, "{}", wallet.pq_payout_address(&secret).await?);
            }
            "balance" => {
                let secret = self.secret(&ctx).await?;
                let balance = wallet.pq_balance(&secret).await?;
                let immature: u64 = balance.utxos.iter().filter(|u| !u.mature).map(|u| u.amount).sum();
                let reserved: u64 = balance.utxos.iter().filter(|u| u.reserved).map(|u| u.amount).sum();
                tprintln!(ctx, "balance flags: immature={immature} reserved={reserved} sompi");
                for u in &balance.utxos {
                    let flags = [(!u.mature).then_some("immature"), u.reserved.then_some("reserved")]
                        .into_iter()
                        .flatten()
                        .collect::<Vec<_>>();
                    tprintln!(
                        ctx,
                        "utxo {}:{} {} {} daa={} {}",
                        u.transaction_id,
                        u.index,
                        u.amount,
                        u.address,
                        u.block_daa_score,
                        flags.join(",")
                    );
                }
                tprintln!(
                    ctx,
                    "balance total={} spendable={} utxos={} destinations={} virtual_daa={} (the connected node's current view)",
                    balance.total(),
                    balance.spendable(),
                    balance.utxos.len(),
                    balance.destinations,
                    balance.virtual_daa_score
                );
            }
            "watch" => {
                let seconds = int(0)?;
                let secret = self.secret(&ctx).await?;
                let report = wallet.pq_watch(&secret, seconds, |change| tprintln!(ctx, "watch: {change}")).await?;
                tprintln!(
                    ctx,
                    "watch done: subscriptions={} reconnects={} initial={} notifications={} notifications_last_subscription={} added={} removed={} duplicates={} resnapshots={} final_differences={} converged={}",
                    report.subscriptions,
                    report.reconnects,
                    report.initial,
                    report.notifications,
                    report.notifications_last_subscription,
                    report.added,
                    report.removed,
                    report.duplicates,
                    report.resnapshots,
                    report.final_differences,
                    report.converged
                );
                if let Some(balance) = report.balance {
                    tprintln!(
                        ctx,
                        "balance total={} spendable={} utxos={}",
                        balance.total(),
                        balance.spendable(),
                        balance.utxos.len()
                    );
                }
            }
            "send-from" => {
                let source = Address::try_from(arg(0)?.as_str())?;
                let destination = Address::try_from(arg(1)?.as_str())?;
                let secret = self.secret(&ctx).await?;
                let status = wallet.pq_send_from_address(&secret, &source, &destination, int(2)?, int(3)?).await?;
                self.print(&ctx, &status.operation, status.accepted_now);
            }
            "resume-chain" => {
                let secret = self.secret(&ctx).await?;
                let restored = argv.get(1).is_some_and(|arg| arg == "restored");
                let status = wallet.pq_resume_from_chain(&secret, &arg(0)?, restored).await?;
                self.print(&ctx, &status.operation, status.accepted_now);
            }
            "status-chain" => {
                let secret = self.secret(&ctx).await?;
                let status = wallet.pq_status_from_chain(&secret, &arg(0)?).await?;
                self.print(&ctx, &status.operation, status.accepted_now);
            }
            "send" => {
                let (address, amount, max_fee) = (Address::try_from(arg(0)?.as_str())?, int(1)?, int(2)?);
                if let Some(unknown) = argv.iter().skip(3).find(|a| *a != "separate" && !a.starts_with("from=")) {
                    return Err(Error::custom(format!("unknown argument {unknown}\n{USAGE}")));
                }
                if argv.iter().skip(3).filter(|a| a.starts_with("from=")).count() > 1 {
                    return Err(Error::custom("give one from= list"));
                }
                let separate = argv.iter().skip(3).any(|a| a == "separate");
                // coin control: spend only these outputs (they must be mature and unreserved)
                let from = match argv.iter().skip(3).find_map(|a| a.strip_prefix("from=")) {
                    Some(list) => Some(
                        list.split(',')
                            .map(|op| -> Result<(TransactionId, u32)> {
                                let (txid, index) =
                                    op.rsplit_once(':').ok_or_else(|| Error::custom(format!("from: {op} is not txid:index")))?;
                                let txid = txid.parse::<TransactionId>().map_err(|e| Error::custom(e.to_string()))?;
                                Ok((txid, index.parse::<u32>().map_err(|e| Error::custom(e.to_string()))?))
                            })
                            .collect::<Result<Vec<_>>>()?,
                    ),
                    None => None,
                };
                tprintln!(
                    ctx,
                    "pay {amount} sompi to {address}, fee at most {max_fee} sompi{}",
                    if separate { " (a separate payment)" } else { "" }
                );
                let secret = self.secret(&ctx).await?;
                match wallet.pq_send_with_status(&secret, &address, amount, max_fee, separate, from.as_deref()).await {
                    Ok(status) => self.print(&ctx, &status.operation, status.accepted_now),
                    Err(err) => {
                        tprintln!(ctx, "send: {err}");
                        // the operation may exist even though its handle was not returned
                        for op in wallet.pq_inventory(&secret).await?.operations().iter().filter(|o| {
                            o.destination == address.to_string() && o.amount == amount && o.state != OperationState::Accepted
                        }) {
                            self.print(&ctx, op, false);
                        }
                    }
                }
            }
            "send-all" => {
                let (address, max_fee) = (Address::try_from(arg(0)?.as_str())?, int(1)?);
                if argv.len() > 3 || argv.get(2).is_some_and(|arg| arg != "separate") {
                    return Err(Error::custom("send-all accepts no coin control; use pq send for selected outputs"));
                }
                let separate = argv.len() == 3;
                tprintln!(ctx, "send everything spendable to {address}, fee at most {max_fee} sompi");
                let secret = self.secret(&ctx).await?;
                match wallet.pq_send_all_with_status(&secret, &address, max_fee, separate).await {
                    Ok(status) => self.print(&ctx, &status.operation, status.accepted_now),
                    Err(err) => tprintln!(ctx, "send-all: {err}"),
                }
            }
            "resume" => {
                let secret = self.secret(&ctx).await?;
                let restored = argv.get(1).map(|a| a == "restored").unwrap_or(false);
                let result = wallet.pq_resume_with_status(&secret, &arg(0)?, restored).await;
                self.report(&ctx, &wallet, &secret, &arg(0)?, result).await?;
            }
            "cancel" => {
                let secret = self.secret(&ctx).await?;
                let op = wallet.pq_cancel(&secret, &arg(0)?).await?;
                self.print(&ctx, &op, false);
            }
            "status" => {
                let secret = self.secret(&ctx).await?;
                match argv.first() {
                    Some(id) => {
                        let status = wallet.pq_status(&secret, id).await?;
                        self.print(&ctx, &status.operation, status.accepted_now);
                    }
                    None => {
                        let inventory = wallet.pq_inventory(&secret).await?;
                        self.print_capacity(&ctx, &inventory);
                        for op in inventory.operations() {
                            self.print(&ctx, op, false);
                        }
                    }
                }
            }
            _ => tprintln!(ctx, "{USAGE}"),
        }
        Ok(())
    }

    async fn secret(&self, ctx: &Arc<KaspaCli>) -> Result<Secret> {
        Ok(ctx.ask_wallet_secret(None).await?.0)
    }

    fn print_capacity(&self, ctx: &Arc<KaspaCli>, inventory: &PaymentKeyInventory) {
        let capacity = inventory.capacity();
        tprintln!(
            ctx,
            "capacity keys={}/{} payments={}/{} remaining_keys={} remaining_payments={} unresolved={} restored={}",
            capacity.keys,
            capacity.key_limit,
            capacity.payments,
            capacity.payment_limit,
            capacity.remaining_keys(),
            capacity.remaining_payments(),
            capacity.unresolved_payments,
            capacity.restored_payments
        );
        tprintln!(
            ctx,
            "covered fresh keys receive={} change={} payout={}; exposed and retired keys remain retained",
            capacity.covered_fresh_receive,
            capacity.covered_fresh_change,
            capacity.covered_fresh_payout
        );
        if capacity.remaining_payments() == 0 {
            tprintln!(
                ctx,
                "new payments are stopped at this finite capacity, including spending late funds; original retries and backup export remain available"
            );
        }
    }

    fn print(&self, ctx: &Arc<KaspaCli>, op: &PaymentOperation, accepted_now: bool) {
        let txid = op.txid().map(|id| id.to_string()).unwrap_or_else(|| "-".into());
        let full_hash = op.full_hash().map(|h| h.to_string()).unwrap_or_else(|| "-".into());
        let witness = op.witness_sha256().map(|h| h.as_slice().to_hex()).unwrap_or_else(|| "-".into());
        let state = operation_state_label(&op.state, accepted_now);
        let change = op.change.map(|(_, amount)| amount).unwrap_or(0);
        tprintln!(
            ctx,
            "operation {} {state}{}: txid={txid} to={} amount={}{} fee={} change={} inputs={} attempts={} full_hash={full_hash} witness_sha256={witness}",
            op.id,
            if op.restored { " [restored]" } else { "" },
            op.destination,
            op.amount,
            if op.sweep { " (send-all: inputs total; recipient gets amount - fee)" } else { "" },
            op.fee,
            change,
            op.inputs.iter().map(|i| format!("{}:{}", i.transaction_id.as_slice().to_hex(), i.index)).collect::<Vec<_>>().join(","),
            op.attempts
        );
    }

    async fn report(
        &self,
        ctx: &Arc<KaspaCli>,
        wallet: &Arc<kaspa_wallet_core::wallet::Wallet>,
        secret: &Secret,
        operation: &str,
        result: std::result::Result<PqPaymentStatus, kaspa_wallet_core::error::Error>,
    ) -> Result<()> {
        match result {
            Ok(status) => self.print(ctx, &status.operation, status.accepted_now),
            Err(err) => {
                tprintln!(ctx, "operation {operation}: {err}");
                if let Ok(op) = wallet.pq_operation(secret, operation).await {
                    self.print(ctx, &op, false);
                }
            }
        }
        Ok(())
    }
}

fn operation_state_label(state: &OperationState, accepted_now: bool) -> String {
    match state {
        OperationState::Submitting => "possibly submitted (unknown result; resume resends the same bytes)".to_string(),
        OperationState::Accepted if accepted_now => "accepted (in the node's current view)".to_string(),
        OperationState::Accepted => "unverified (last known accepted)".to_string(),
        state => format!("{state:?}").to_lowercase(),
    }
}

#[test]
fn only_current_evidence_prints_the_live_acceptance_label() {
    assert_eq!(operation_state_label(&OperationState::Accepted, false), "unverified (last known accepted)");
    assert_eq!(operation_state_label(&OperationState::Accepted, true), "accepted (in the node's current view)");
    assert_eq!(operation_state_label(&OperationState::Submitted, false), "submitted");
}
