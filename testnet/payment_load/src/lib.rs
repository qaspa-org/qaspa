//! A bounded payment load for a private PQ test network.
//!
//! Every payment is signed and checked before the first one is sent, so the timed part only submits. Payments leave
//! on a fixed schedule; a slot that was missed is counted and never made up by a burst. The virtual chain of every
//! node then decides what was paid, and the coins themselves are compared at the end.

pub mod key;
pub mod ledger;

use crate::ledger::{Ledger, Payment, Submission, percentile};
use anyhow::{Context, bail, ensure};
use kaspa_addresses::Address;
use kaspa_consensus_core::{
    config::params::{Params, PqProfile},
    mass::MassCalculator as NodeMassCalculator,
    subnets::SUBNETWORK_ID_NATIVE,
    tx::{PopulatedTransaction, SignableTransaction, Transaction, TransactionInput, TransactionOutpoint, TransactionOutput},
};
use kaspa_grpc_client::{GrpcClient, REQUEST_TIMEOUT_DURATION};
use kaspa_hashes::Hash;
use kaspa_mldsa::PaymentKey;
use kaspa_rpc_core::{RpcUtxosByAddressesEntry, api::rpc::RpcApi, notify::mode::NotificationMode};
use kaspa_txscript::pay_to_address_script;
use kaspa_wallet_core::tx::{MassCalculator, PqPaymentSigner, SignerT};
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::{
    collections::{HashMap, HashSet},
    net::IpAddr,
    sync::Arc,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tokio::{sync::watch, task::JoinSet, time::sleep};

pub const MAX_PAYMENTS: usize = 36_000;
pub const MAX_RATE: u32 = 50;
/// The fee of every payment, in the smallest unit. Each payment is checked against the relay minimum before the start.
const FEE: u64 = 100_000;
/// Smaller coins would make the storage mass of two outputs too large.
const MIN_INPUT: u64 = 100_000_000;
/// Change of an earlier run is used only when it is this deep.
const CHANGE_DEPTH: u64 = 100;
const POLL: Duration = Duration::from_millis(500);
/// How long the rest of the chain may take to read after the last payment.
const CATCH_UP: Duration = Duration::from_secs(60);
/// How long an answer may take. All coins of an address come in one answer: after an hour of payments that is more than
/// 100,000 coins, which can need longer than the client's default over an SSH tunnel.
const ANSWER: Duration = Duration::from_millis(REQUEST_TIMEOUT_DURATION);
const COINS_ANSWER: Duration = Duration::from_secs(120);
const FAILURES_IN_A_ROW: usize = 5;

pub struct Settings {
    pub profile: PqProfile,
    /// Payments are submitted to the first node and must be accepted on all of them.
    pub nodes: Vec<String>,
    pub recipient: Address,
    pub payments: usize,
    pub rate: u32,
    /// Stop sending when this many payments wait for acceptance.
    pub max_pending: usize,
    pub drain: Duration,
}

pub struct Outcome {
    pub report: Value,
    /// One line per payment, with a header.
    pub payments_csv: String,
    pub passed: bool,
}

struct Prepared {
    transaction: Transaction,
    spent: Vec<TransactionOutpoint>,
    amount: u64,
    change: u64,
}

/// A load must stay on a private network: only loopback and private addresses, never a name that DNS can move.
pub fn check_private(url: &str) -> anyhow::Result<()> {
    let authority = url.strip_prefix("grpc://").with_context(|| format!("{url}: expected grpc://ADDRESS:PORT"))?;
    let socket: std::net::SocketAddr =
        authority.trim_end_matches('/').parse().with_context(|| format!("{url}: expected an IP address and a port"))?;
    let private = match socket.ip() {
        IpAddr::V4(ip) => ip.is_loopback() || ip.is_private(),
        IpAddr::V6(ip) => ip.is_loopback() || (ip.segments()[0] & 0xfe00) == 0xfc00,
    };
    ensure!(private, "{url}: the load runs only against a loopback or private address (use an SSH tunnel)");
    Ok(())
}

/// Connect without transparent reconnects, so that every connection proves the network again.
async fn connect(url: &str, profile: PqProfile, answer: Duration) -> anyhow::Result<GrpcClient> {
    let timeout = Some(answer.as_millis() as u64);
    let client =
        GrpcClient::connect_with_args(NotificationMode::Direct, url.to_owned(), None, false, None, false, timeout, Default::default())
            .await
            .with_context(|| format!("cannot connect to {url}"))?;
    let check = async {
        let info = client.get_server_info().await?;
        let params = profile.params();
        let chain = params.pq_chain_id.context("the profile has no Chain ID")?;
        info.verify_pq_identity(Hash::from_bytes(chain), params.genesis.hash)?;
        ensure!(info.has_utxo_index, "{url}: the node runs without --utxoindex");
        ensure!(info.is_synced, "{url}: the node is not synced");
        anyhow::Ok(())
    };
    if let Err(error) = check.await {
        let _ = client.disconnect().await;
        return Err(error);
    }
    Ok(client)
}

/// Coins that can be spent now, oldest first: mature rewards and deep change, without coins the mempool already spends.
async fn spendable(client: &GrpcClient, payer: &Address, params: &Params) -> anyhow::Result<Vec<RpcUtxosByAddressesEntry>> {
    let daa = client.get_server_info().await?.virtual_daa_score;
    let in_mempool = client
        .get_mempool_entries_by_addresses(vec![payer.clone()], true, false)
        .await?
        .into_iter()
        .flat_map(|entry| entry.sending)
        .flat_map(|entry| entry.transaction.inputs)
        .map(|input| TransactionOutpoint::from(input.previous_outpoint))
        .collect::<HashSet<_>>();
    let mut coins = client.get_utxos_by_addresses(vec![payer.clone()]).await?;
    coins.retain(|coin| {
        let depth = if coin.utxo_entry.is_coinbase { params.coinbase_maturity() } else { CHANGE_DEPTH };
        coin.utxo_entry.amount >= MIN_INPUT
            && coin.utxo_entry.block_daa_score + depth <= daa
            && !in_mempool.contains(&coin.outpoint.into())
    });
    coins.sort_unstable_by_key(|coin| (coin.utxo_entry.block_daa_score, coin.outpoint.transaction_id, coin.outpoint.index));
    Ok(coins)
}

/// The number of inputs of a payment: every fifth one spends two coins, as in the Devnet qualification workload.
fn inputs_of(sequence: usize) -> usize {
    if sequence % 5 == 4 { 2 } else { 1 }
}

pub fn coins_needed(payments: usize) -> usize {
    (0..payments).map(inputs_of).sum()
}

fn prepare(
    settings: &Settings,
    params: &Params,
    key: PaymentKey,
    payer: &Address,
    coins: &[RpcUtxosByAddressesEntry],
) -> anyhow::Result<Vec<Prepared>> {
    let signer = PqPaymentSigner::new(params.pq_chain_id.context("the profile has no Chain ID")?, vec![key])?;
    let node_mass = NodeMassCalculator::new_with_consensus_params(params);
    let relay_mass = MassCalculator::new(params);
    let [to_recipient, to_payer] = [pay_to_address_script(&settings.recipient)?, pay_to_address_script(payer)?];
    let mut rest = coins;
    (0..settings.payments)
        .map(|sequence| {
            let (coins, tail) = rest.split_at(inputs_of(sequence));
            rest = tail;
            let total = coins.iter().map(|coin| coin.utxo_entry.amount).sum::<u64>();
            let amount = total / 2;
            let change = total - amount - FEE;
            let entries = coins.iter().map(|coin| coin.utxo_entry.clone().into()).collect::<Vec<_>>();
            let unsigned = Transaction::new(
                0,
                coins.iter().map(|coin| TransactionInput::new(coin.outpoint.into(), vec![], 0, 1)).collect(),
                vec![TransactionOutput::new(amount, to_recipient.clone()), TransactionOutput::new(change, to_payer.clone())],
                0,
                SUBNETWORK_ID_NATIVE,
                0,
                vec![],
            );
            let storage = node_mass
                .calc_contextual_masses(&PopulatedTransaction::new(&unsigned, entries.clone()))
                .context("the storage mass of a payment cannot be computed")?;
            unsigned.set_mass(storage.storage_mass);
            let signed = signer.try_sign(SignableTransaction::with_entries(unsigned, entries), &[])?;
            let assessment = relay_mass.assess_pq_transaction(&signed.as_verifiable())?;
            ensure!(
                assessment.fee == FEE && assessment.minimum_relay_fee <= FEE,
                "payment {sequence}: the fee {FEE} is below the relay minimum {}",
                assessment.minimum_relay_fee
            );
            Ok(Prepared { spent: coins.iter().map(|coin| coin.outpoint.into()).collect(), transaction: signed.tx, amount, change })
        })
        .collect()
}

#[derive(Clone, Copy)]
struct Observed {
    errors: usize,
    /// Whether the chain was read up to the block that was the sink when the observer was told to stop.
    complete: bool,
}

/// Whether a page brings the reader to `target`. An empty page means that the cursor is the current sink; the target was
/// then reorganised away or passed.
fn reaches(target: Hash, cursor: Hash, added: &[Hash]) -> bool {
    added.is_empty() || cursor == target || added.contains(&target)
}

/// Follow the virtual chain of one node from `cursor`. A lost connection is opened again and the chain is read on from
/// the same block, so nothing is skipped. After the stop the rest is read up to the sink of that moment, page by page and
/// with retries, for at most `catch_up`.
async fn observe(
    url: String,
    profile: PqProfile,
    node: usize,
    mut cursor: Hash,
    ledger: Arc<Mutex<Ledger>>,
    mut stop: watch::Receiver<bool>,
    catch_up: Duration,
) -> Observed {
    let mut client = None;
    let mut observed = Observed { errors: 0, complete: false };
    let mut target = None;
    let mut deadline = None;
    loop {
        let stopping = *stop.borrow();
        if stopping {
            deadline.get_or_insert_with(|| Instant::now() + catch_up);
        }
        let page = async {
            if client.is_none() {
                client = Some(connect(&url, profile, ANSWER).await?);
            }
            let client = client.as_ref().expect("connected above");
            if stopping && target.is_none() {
                target = Some(client.get_block_dag_info().await?.sink);
            }
            anyhow::Ok(client.get_virtual_chain_from_block(cursor, true, None).await?)
        };
        let limit = deadline.map_or(catch_up, |deadline| deadline.saturating_duration_since(Instant::now()));
        let page = tokio::time::timeout(limit, page).await.unwrap_or_else(|_| Err(anyhow::anyhow!("no answer in time")));
        let failed = page.is_err();
        match page {
            Ok(page) => {
                observed.complete = target.is_some_and(|target| reaches(target, cursor, &page.added_chain_block_hashes));
                let accepted = page
                    .accepted_transaction_ids
                    .into_iter()
                    .map(|entry| (entry.accepting_block_hash, entry.accepted_transaction_ids))
                    .collect::<Vec<_>>();
                ledger.lock().chain_changed(node, &page.removed_chain_block_hashes, &accepted, Instant::now());
                if let Some(tip) = page.added_chain_block_hashes.last() {
                    cursor = *tip;
                }
            }
            Err(error) => {
                observed.errors += 1;
                eprintln!("{url}: {error:#}");
                if let Some(client) = client.take() {
                    let _ = client.disconnect().await;
                }
            }
        }
        if observed.complete || deadline.is_some_and(|deadline| Instant::now() >= deadline) {
            if let Some(client) = client {
                let _ = client.disconnect().await;
            }
            return observed;
        }
        if stopping {
            // The next page at once, but no busy loop against a node that is down.
            if failed {
                sleep(POLL).await;
            }
        } else {
            tokio::select! { _ = sleep(POLL) => {}, _ = stop.changed() => {} }
        }
    }
}

/// Whether the coins of one node fit a payment: accepted means that every input is gone and every output is there, not
/// accepted that every input is still there and no output is.
fn coins_agree(id: Hash, payment: &Payment, accepted: bool, coins: &HashMap<TransactionOutpoint, u64>) -> bool {
    let mut outputs =
        [(0, payment.amount), (1, payment.change)].into_iter().map(|(index, value)| (TransactionOutpoint::new(id, index), value));
    if accepted {
        outputs.all(|(outpoint, value)| coins.get(&outpoint) == Some(&value))
            && payment.spent.iter().all(|coin| !coins.contains_key(coin))
    } else {
        outputs.all(|(outpoint, _)| !coins.contains_key(&outpoint)) && payment.spent.iter().all(|coin| coins.contains_key(coin))
    }
}

/// Compare the coins of both addresses on one node with the accepted payments. Returns the number of differences.
async fn compare_coins(client: &GrpcClient, node: usize, addresses: Vec<Address>, ledger: &Mutex<Ledger>) -> anyhow::Result<usize> {
    let coins = client
        .get_utxos_by_addresses(addresses)
        .await?
        .into_iter()
        .map(|coin| (TransactionOutpoint::from(coin.outpoint), coin.utxo_entry.amount))
        .collect::<HashMap<_, _>>();
    let ledger = ledger.lock();
    Ok(ledger.payments.iter().filter(|(id, payment)| !coins_agree(**id, payment, payment.accepted_by[node].is_some(), &coins)).count())
}

fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_millis() as u64)
}

fn summary(mut samples: Vec<u128>) -> Value {
    samples.sort_unstable();
    json!({
        "samples": samples.len(), "p50": percentile(&samples, 50).map(|v| v as u64), "p95": percentile(&samples, 95).map(|v| v as u64),
        "p99": percentile(&samples, 99).map(|v| v as u64), "max": samples.last().map(|v| *v as u64),
    })
}

/// Run the load. `stop` ends the sending early; the payments already sent are still followed and reported.
pub async fn run(settings: Settings, key: PaymentKey, stop: watch::Receiver<bool>) -> anyhow::Result<Outcome> {
    ensure!((1..=MAX_PAYMENTS).contains(&settings.payments), "the number of payments must be 1 to {MAX_PAYMENTS}");
    ensure!((1..=MAX_RATE).contains(&settings.rate), "the rate must be 1 to {MAX_RATE} payments per second");
    ensure!(!settings.nodes.is_empty(), "at least one node is needed");
    settings.nodes.iter().try_for_each(|url| check_private(url))?;
    let params = settings.profile.params();
    let payer = key::address(settings.profile, &key)?;
    ensure!(payer != settings.recipient, "the recipient must be another address than the payer");

    let mut clients = Vec::new();
    for url in &settings.nodes {
        clients.push(Arc::new(connect(url, settings.profile, ANSWER).await?));
    }
    let node = clients[0].clone();
    let mut coins = {
        let client = connect(&settings.nodes[0], settings.profile, COINS_ANSWER).await?;
        let coins = spendable(&client, &payer, &params).await;
        let _ = client.disconnect().await;
        coins?
    };
    let needed = coins_needed(settings.payments);
    if coins.len() < needed {
        bail!("{payer} has {} spendable coins, but {} payments need {needed}", coins.len(), settings.payments);
    }
    coins.truncate(needed);
    eprintln!("signing {} payments", settings.payments);
    let (settings, prepared) = {
        let (params, payer) = (params.clone(), payer.clone());
        tokio::task::spawn_blocking(move || {
            let prepared = prepare(&settings, &params, key, &payer, &coins);
            (settings, prepared)
        })
        .await?
    };
    let prepared = prepared?;
    ensure!(!*stop.borrow(), "stopped before the first payment");

    let ledger = Arc::new(Mutex::new(Ledger::new(settings.nodes.len())));
    let (finish, finished) = watch::channel(false);
    let mut observers = Vec::new();
    let mut start_daa = Vec::new();
    for (index, client) in clients.iter().enumerate() {
        let info = client.get_block_dag_info().await?;
        start_daa.push(info.virtual_daa_score);
        observers.push(tokio::spawn(observe(
            settings.nodes[index].clone(),
            settings.profile,
            index,
            info.sink,
            ledger.clone(),
            finished.clone(),
            CATCH_UP,
        )));
    }

    let started_unix_ms = unix_ms();
    let started = Instant::now();
    let sent = send(&settings, &node, prepared, ledger.clone(), stop, started).await;
    let sending_ms = started.elapsed().as_millis() as u64;

    let deadline = Instant::now() + settings.drain;
    let drain_started = Instant::now();
    while ledger.lock().pending() > 0 && Instant::now() < deadline {
        sleep(Duration::from_millis(100)).await;
    }
    let drain_ms = drain_started.elapsed().as_millis() as u64;
    let _ = finish.send(true);
    let mut observed = Vec::new();
    for observer in observers {
        observed.push(observer.await?);
    }
    let chains_complete = observed.iter().all(|observed| observed.complete);

    let mut nodes = Vec::new();
    let mut coins_match = true;
    for (index, url) in settings.nodes.iter().enumerate() {
        let compared = async {
            // The first connections may be long gone if a node was restarted.
            let client = connect(url, settings.profile, COINS_ANSWER).await?;
            let info = client.get_server_info().await?;
            let differences = compare_coins(&client, index, vec![payer.clone(), settings.recipient.clone()], &ledger).await?;
            let _ = client.disconnect().await;
            anyhow::Ok((info, differences))
        }
        .await;
        let acceptance = {
            let ledger = ledger.lock();
            summary(
                ledger
                    .payments
                    .values()
                    .filter_map(|payment| Some(payment.first_accepted_at[index]?.duration_since(payment.sent_at).as_millis()))
                    .collect(),
            )
        };
        let mut entry = json!({
            "url": url, "start_daa": start_daa[index], "chain_read_errors": observed[index].errors,
            "chain_read_complete": observed[index].complete,
            "acceptance_ms": acceptance, "acceptance_poll_ms": POLL.as_millis() as u64,
        });
        match compared {
            Ok((info, differences)) => {
                coins_match &= differences == 0;
                entry["version"] = json!(info.server_version);
                entry["end_daa"] = json!(info.virtual_daa_score);
                entry["coin_differences"] = json!(differences);
            }
            Err(error) => {
                coins_match = false;
                entry["comparison_error"] = json!(format!("{error:#}"));
            }
        }
        nodes.push(entry);
    }
    for client in clients {
        let _ = client.disconnect().await;
    }

    let ledger = ledger.lock();
    let accepted = ledger.payments.values().filter(|payment| payment.accepted()).count();
    let failed = ledger.payments.values().filter(|payment| payment.failed()).count();
    let unresolved = ledger.payments.len() - accepted - failed;
    let passed = accepted == settings.payments && sent.missed == 0 && ledger.duplicates == 0 && chains_complete && coins_match;
    let report = json!({
        "tool": concat!("payment-load ", env!("CARGO_PKG_VERSION")),
        "profile": settings.profile.name(), "genesis": params.genesis.hash.to_string(),
        "payer": payer.to_string(), "recipient": settings.recipient.to_string(),
        "requested": { "payments": settings.payments, "rate_per_second": settings.rate },
        "started_unix_ms": started_unix_ms, "sending_ms": sending_ms, "drain_ms": drain_ms,
        "stopped_early": sent.stopped,
        "payments": {
            "sent": ledger.payments.len(), "accepted_on_every_node": accepted, "failed": failed, "unresolved": unresolved,
            "missed_slots": sent.missed, "accepted_twice": ledger.duplicates, "reopened_by_reorg": ledger.reorged,
            "pending_peak": ledger.pending_peak,
        },
        "answer_ms": summary(
            ledger.payments.values().filter_map(|payment| Some(payment.answered_at?.duration_since(payment.sent_at).as_millis())).collect()
        ),
        "lateness_ms": summary(sent.lateness_ms),
        "nodes": nodes, "passed": passed,
    });
    Ok(Outcome { report, payments_csv: csv(&ledger), passed })
}

struct Sent {
    missed: usize,
    lateness_ms: Vec<u128>,
    stopped: Option<String>,
}

async fn send(
    settings: &Settings,
    node: &Arc<GrpcClient>,
    prepared: Vec<Prepared>,
    ledger: Arc<Mutex<Ledger>>,
    mut stop: watch::Receiver<bool>,
    started: Instant,
) -> Sent {
    let period = Duration::from_secs(1) / settings.rate;
    let mut sent = Sent { missed: 0, lateness_ms: Vec::with_capacity(prepared.len()), stopped: None };
    let mut answers = JoinSet::new();
    let mut failures = 0;
    for (sequence, payment) in prepared.into_iter().enumerate() {
        let slot = started + period * sequence as u32;
        tokio::select! {
            _ = tokio::time::sleep_until(slot.into()) => {}
            _ = stop.wait_for(|stop| *stop) => {}
        }
        while let Some(answer) = answers.try_join_next() {
            failures = if answer.unwrap_or(false) { 0 } else { failures + 1 };
        }
        sent.stopped = if *stop.borrow() {
            Some("stopped by the operator".into())
        } else if failures >= FAILURES_IN_A_ROW {
            Some(format!("{failures} submissions in a row failed"))
        } else if ledger.lock().pending() >= settings.max_pending {
            Some(format!("{} payments waited for acceptance", settings.max_pending))
        } else {
            None
        };
        if sent.stopped.is_some() {
            break;
        }
        let now = Instant::now();
        let lateness = now.duration_since(slot);
        if lateness >= period {
            sent.missed += 1;
            continue;
        }
        sent.lateness_ms.push(lateness.as_millis());
        let id = payment.transaction.id();
        ledger.lock().sent(id, sequence, payment.spent, payment.amount, payment.change, FEE, now);
        let (node, ledger) = (node.clone(), ledger.clone());
        answers.spawn(async move {
            // One attempt. A refusal is a result, not a reason to send again.
            let submission = match node.submit_transaction((&payment.transaction).into(), false).await {
                Ok(answer) if answer == id => Submission::Acknowledged,
                Ok(answer) => Submission::Failed(format!("the node answered with another id {answer}")),
                Err(error) => Submission::Failed(error.to_string()),
            };
            let acknowledged = submission == Submission::Acknowledged;
            ledger.lock().answered(id, submission, Instant::now());
            acknowledged
        });
    }
    while answers.join_next().await.is_some() {}
    sent
}

fn csv(ledger: &Ledger) -> String {
    let mut payments = ledger.payments.iter().collect::<Vec<_>>();
    payments.sort_unstable_by_key(|(_, payment)| payment.sequence);
    let mut text = String::from("sequence,transaction_id,inputs,amount,change,fee,answer,accepting_blocks\n");
    for (id, payment) in payments {
        let answer = match &payment.submission {
            Submission::InFlight => "none".to_owned(),
            Submission::Acknowledged => "accepted".to_owned(),
            Submission::Failed(error) => format!("\"{}\"", error.replace('"', "'").replace(['\r', '\n'], " ")),
        };
        let blocks = payment.accepted_by.iter().map(|block| block.map_or("-".into(), |block| block.to_string())).collect::<Vec<_>>();
        text += &format!(
            "{},{id},{},{},{},{},{answer},{}\n",
            payment.sequence,
            payment.spent.len(),
            payment.amount,
            payment.change,
            payment.fee,
            blocks.join(" ")
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coins_of_a_payment_are_all_moved_or_all_untouched() {
        let id = Hash::from_bytes([9; 32]);
        let spent = [1, 2].map(|value| TransactionOutpoint::new(Hash::from_bytes([value; 32]), 0));
        let outputs = [TransactionOutpoint::new(id, 0), TransactionOutpoint::new(id, 1)];
        let mut ledger = Ledger::new(1);
        ledger.sent(id, 0, spent.to_vec(), 70, 30, FEE, Instant::now());
        let payment = &ledger.payments[&id];
        // Bits: both inputs still there, both outputs there.
        for state in 0..16 {
            let mut coins = HashMap::new();
            for (bit, (outpoint, value)) in
                [(spent[0], 50), (spent[1], 51), (outputs[0], 70), (outputs[1], 30)].into_iter().enumerate()
            {
                if state & (1 << bit) != 0 {
                    coins.insert(outpoint, value);
                }
            }
            assert_eq!(coins_agree(id, payment, true, &coins), state == 0b1100, "accepted, state {state:04b}");
            assert_eq!(coins_agree(id, payment, false, &coins), state == 0b0011, "not accepted, state {state:04b}");
        }
        let wrong_amount = HashMap::from([(outputs[0], 71), (outputs[1], 30)]);
        assert!(!coins_agree(id, payment, true, &wrong_amount));
    }

    #[test]
    fn the_chain_is_complete_only_at_the_target() {
        let [cursor, target, other] = [1, 2, 3].map(|value| Hash::from_bytes([value; 32]));
        assert!(!reaches(target, cursor, &[other]), "a full page that ends before the target");
        assert!(reaches(target, cursor, &[other, target]));
        assert!(reaches(target, cursor, &[target, other]), "blocks added after the stop");
        assert!(reaches(target, target, &[other]));
        assert!(reaches(target, cursor, &[]), "the target was reorganised away and the cursor is the sink");
    }

    #[tokio::test]
    async fn a_node_that_does_not_answer_leaves_the_chain_incomplete() {
        // Bound and closed again, so nothing listens there.
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let (_finish, finished) = watch::channel(true);
        let ledger = Arc::new(Mutex::new(Ledger::new(1)));
        let limit = Duration::from_millis(1200);
        let started = Instant::now();
        let url = format!("grpc://127.0.0.1:{port}");
        let observed = observe(url, PqProfile::Devnet1, 0, Hash::default(), ledger, finished, limit).await;
        assert!(!observed.complete);
        assert!(observed.errors > 0);
        assert!(started.elapsed() < limit + Duration::from_secs(5));
    }

    #[test]
    fn only_private_addresses_are_targets() {
        for url in
            ["grpc://127.0.0.1:16210", "grpc://10.1.2.3:16210", "grpc://192.168.0.4:1", "grpc://[::1]:16210", "grpc://[fd00::1]:1"]
        {
            check_private(url).unwrap();
        }
        for url in
            ["grpc://8.8.8.8:16210", "grpc://node.example:16210", "http://127.0.0.1:16210", "grpc://127.0.0.1", "127.0.0.1:16210"]
        {
            assert!(check_private(url).is_err(), "{url}");
        }
    }

    #[test]
    fn every_fifth_payment_spends_two_coins() {
        assert_eq!([1, 4, 5, 10, MAX_PAYMENTS].map(coins_needed), [1, 4, 6, 12, 43_200]);
    }
}
