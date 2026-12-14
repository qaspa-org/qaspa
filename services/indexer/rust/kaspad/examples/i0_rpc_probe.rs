//! Qaspa I0.4 read-only RPC probe (gate I0 evidence only; not part of the indexer binary).
//!
//! Exercises the local typed gRPC and wRPC/Borsh clients against one controlled node and prints one line per check:
//! identity, getBlocks, V1 vs V2 selected-chain/accepted-transaction delta, compact PQ bytes, errors, quiet tip.
//!
//!     cargo run --locked --example i0_rpc_probe -- full  <grpc host:port> <borsh host:port> <expected genesis hex>
//!     cargo run --locked --example i0_rpc_probe -- quiet <grpc host:port> <borsh host:port> <expected genesis hex>
//!     cargo run --locked --example i0_rpc_probe -- ibd   <grpc host:port> <expected genesis hex>
use kaspa_consensus_core::config::params::pq_devnet_params;
use kaspa_grpc_client::GrpcClient;
use kaspa_rpc_core::api::rpc::RpcApi;
use kaspa_rpc_core::{RpcDataVerbosityLevel, RpcHash};
use kaspa_txscript::extract_script_pub_key_address;
use kaspa_wrpc_client::client::ConnectOptions;
use kaspa_wrpc_client::prelude::ConnectStrategy;
use kaspa_wrpc_client::{KaspaRpcClient, WrpcEncoding};
use std::collections::BTreeSet;
use std::str::FromStr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

type Api = Arc<dyn RpcApi>;

static PASSED: AtomicUsize = AtomicUsize::new(0);
static FAILED: AtomicUsize = AtomicUsize::new(0);

/// Prints one CHECK line and counts it; `main` exits nonzero if any check failed or none ran.
fn check(name: &str, ok: bool, detail: impl std::fmt::Display) {
    (if ok { &PASSED } else { &FAILED }).fetch_add(1, Ordering::SeqCst);
    println!("CHECK {name} {} {detail}", if ok { "PASS" } else { "FAIL" });
}

async fn grpc(host: &str) -> Api {
    Arc::new(GrpcClient::connect(format!("grpc://{host}")).await.expect("gRPC connect"))
}

async fn borsh(host: &str) -> Api {
    let client = KaspaRpcClient::new_with_args(WrpcEncoding::Borsh, Some(&format!("ws://{host}")), None, None, None).unwrap();
    let options = ConnectOptions {
        block_async_connect: true,
        strategy: ConnectStrategy::Fallback,
        connect_timeout: Some(Duration::from_secs(5)),
        ..Default::default()
    };
    client.connect(Some(options)).await.expect("wRPC connect");
    Arc::new(client)
}

/// Identity from the trusted local profile, never learned from the response.
async fn identity(t: &str, api: &Api, genesis: RpcHash) -> serde_json::Value {
    let params = pq_devnet_params();
    let chain = RpcHash::from_bytes(params.pq_chain_id.unwrap());
    let info = api.get_server_info().await.unwrap();
    println!("INFO {t} server_info {}", serde_json::to_string(&info).unwrap());
    check(&format!("{t}.profile_genesis_matches_expected"), params.genesis.hash == genesis, params.genesis.hash);
    check(&format!("{t}.verify_pq_identity"), info.verify_pq_identity(chain, genesis).is_ok(), format!("chain {chain}"));
    let dag = api.get_block_dag_info().await.unwrap();
    println!(
        "INFO {t} dag network={} blocks={} headers={} sink={} pruning_point={} virtual_daa={}",
        dag.network, dag.block_count, dag.header_count, dag.sink, dag.pruning_point_hash, dag.virtual_daa_score
    );
    // getBlockDagInfo names only the generic network ("devnet"): never an identity proof on its own.
    println!("INFO {t} dag_network={} pq_profile_network_name={}", dag.network, params.network_name());
    let g = api.get_block(genesis, true).await.unwrap();
    check(&format!("{t}.genesis_served_parentless"), g.header.hash == genesis && g.header.direct_parents().is_empty(), g.header.hash);
    serde_json::to_value(&info).unwrap()
}

async fn all_blocks(api: &Api, genesis: RpcHash) -> Vec<kaspa_rpc_core::RpcBlock> {
    let (mut low, mut seen, mut out) = (genesis, BTreeSet::new(), Vec::new());
    loop {
        let resp = api.get_blocks(Some(low), true, true).await.unwrap();
        let fresh: Vec<_> = resp.blocks.into_iter().filter(|b| seen.insert(b.header.hash)).collect();
        if fresh.is_empty() {
            return out;
        }
        low = fresh.iter().max_by_key(|b| (b.header.blue_work, b.header.hash)).unwrap().header.hash;
        out.extend(fresh);
    }
}

async fn full(grpc_host: &str, borsh_host: &str, genesis: RpcHash) {
    let (g, w) = (grpc(grpc_host).await, borsh(borsh_host).await);
    let gi = identity("grpc", &g, genesis).await;
    let wi = identity("borsh", &w, genesis).await;
    check("same_server_info_both_transports", gi["networkId"] == wi["networkId"] && gi["pqChainId"] == wi["pqChainId"], "");

    let prefix = pq_devnet_params().prefix();
    let blocks = all_blocks(&g, genesis).await;
    let blocks_w = all_blocks(&w, genesis).await;
    let (txs, outs, ins) = blocks.iter().fold((0, 0, 0), |a, b| {
        (
            a.0 + b.transactions.len(),
            a.1 + b.transactions.iter().map(|t| t.outputs.len()).sum::<usize>(),
            a.2 + b.transactions.iter().map(|t| t.inputs.len()).sum::<usize>(),
        )
    });
    println!("INFO getBlocks blocks={} txs={txs} outputs={outs} inputs={ins}", blocks.len());
    check(
        "getBlocks_identical_json_both_transports",
        serde_json::to_string(&blocks).unwrap() == serde_json::to_string(&blocks_w).unwrap(),
        blocks_w.len(),
    );
    let mut appearances = std::collections::BTreeMap::<RpcHash, usize>::new();
    let (mut pq_outputs, mut addr_ok, mut versions, mut classes) = (0, true, BTreeSet::new(), BTreeSet::new());
    let mut body_ids_ok = true;
    for b in &blocks {
        let vd = b.verbose_data.as_ref().expect("block verbose data");
        body_ids_ok &= vd.transaction_ids.len() == b.transactions.len()
            && vd
                .transaction_ids
                .iter()
                .zip(&b.transactions)
                .all(|(id, t)| t.verbose_data.as_ref().map(|v| v.transaction_id) == Some(*id));
        for t in &b.transactions {
            let tv = t.verbose_data.as_ref().expect("tx verbose data");
            *appearances.entry(tv.transaction_id).or_default() += 1;
            if tv.block_hash != b.header.hash {
                check("tx.block_hash_is_containing_block", false, tv.transaction_id);
            }
            for o in &t.outputs {
                let ov = o.verbose_data.as_ref().expect("output verbose data");
                versions.insert(o.script_public_key.version());
                classes.insert(format!(
                    "{:?}/v{}/{}B",
                    ov.script_public_key_type,
                    o.script_public_key.version(),
                    o.script_public_key.script().len()
                ));
                pq_outputs += 1;
                let local = extract_script_pub_key_address(&o.script_public_key, prefix);
                addr_ok &= local.as_ref().ok() == Some(&ov.script_public_key_address);
            }
        }
    }
    check("block_verbose_transaction_ids_match_body", body_ids_ok, blocks.len());
    let first = blocks.iter().flat_map(|b| &b.transactions).find(|t| !t.outputs.is_empty()).unwrap();
    println!("INFO first_tx {}", serde_json::to_string(first).unwrap());
    let a = &first.outputs[0].verbose_data.as_ref().unwrap().script_public_key_address;
    println!("INFO address to_string={a} payload_to_string={} (upstream mapper uses payload_to_string)", a.payload_to_string());
    println!("INFO output_classes {classes:?} script_versions {versions:?} outputs={pq_outputs}");
    check("verbose_address_equals_local_extract_script_pub_key_address", addr_ok, prefix);
    println!("INFO tx_ids_in_more_than_one_block {}", appearances.values().filter(|n| **n > 1).count());

    // V1 (proven Python path) vs V2 (upstream path), paged from genesis like the indexer: each next request starts at
    // the last added chain block of the previous response. Both versions are asked from the same start each page.
    let sink = g.get_sink().await.unwrap().sink;
    let (mut start, mut pages, mut chain, mut same_added, mut same_removed, mut same_sets) = (genesis, 0, 0, true, true, true);
    let (mut missing, mut prevouts, mut inputs, mut first_spend) = (BTreeSet::new(), 0, 0, None);
    loop {
        let v1 = g.get_virtual_chain_from_block(start, true, None).await.unwrap();
        let v2 = g.get_virtual_chain_from_block_v2(start, Some(RpcDataVerbosityLevel::Full), None).await.unwrap();
        if v1.added_chain_block_hashes.is_empty() && v2.added_chain_block_hashes.is_empty() {
            break;
        }
        pages += 1;
        chain += v1.added_chain_block_hashes.len();
        println!(
            "INFO page {pages} start={start} v1 added={} v2 added={} chain_blocks={}",
            v1.added_chain_block_hashes.len(),
            v2.added_chain_block_hashes.len(),
            v2.chain_block_accepted_transactions.len()
        );
        same_added &= v1.added_chain_block_hashes == *v2.added_chain_block_hashes;
        same_removed &= v1.removed_chain_block_hashes == *v2.removed_chain_block_hashes;
        let v1_sets: Vec<(RpcHash, BTreeSet<RpcHash>)> = v1
            .accepted_transaction_ids
            .iter()
            .map(|a| (a.accepting_block_hash, a.accepted_transaction_ids.iter().copied().collect()))
            .collect();
        let v2_sets: Vec<(RpcHash, BTreeSet<RpcHash>)> = v2
            .chain_block_accepted_transactions
            .iter()
            .map(|c| {
                let ids = c.accepted_transactions.iter().map(|t| t.verbose_data.as_ref().unwrap().transaction_id.unwrap()).collect();
                (c.chain_block_header.hash.unwrap(), ids)
            })
            .collect();
        same_sets &= v1_sets == v2_sets;
        for c in v2.chain_block_accepted_transactions.iter() {
            for t in &c.accepted_transactions {
                let v = t.verbose_data.as_ref().unwrap();
                for (name, present) in [
                    ("hash", v.hash.is_some()),
                    ("compute_mass", v.compute_mass.is_some()),
                    ("block_hash", v.block_hash.is_some()),
                    ("block_time", v.block_time.is_some()),
                    ("lock_time", t.lock_time.is_some()),
                    ("subnetwork_id", t.subnetwork_id.is_some()),
                    ("gas", t.gas.is_some()),
                    ("payload", t.payload.is_some()),
                ] {
                    if !present {
                        missing.insert(name);
                    }
                }
                for i in &t.inputs {
                    inputs += 1;
                    prevouts += i.verbose_data.as_ref().and_then(|v| v.utxo_entry.as_ref()).and_then(|u| u.amount).is_some() as usize;
                    if i.sequence.is_none() {
                        missing.insert("input.sequence");
                    }
                }
                if !t.inputs.is_empty() && first_spend.is_none() {
                    first_spend = Some(serde_json::to_string(t).unwrap());
                }
            }
        }
        start = *v1.added_chain_block_hashes.last().unwrap();
    }
    let sink_after = g.get_sink().await.unwrap().sink;
    println!("INFO paged pages={pages} chain_blocks={chain} last_start={start} sink={sink} sink_stable={}", sink == sink_after);
    check("v1_v2_same_added_chain_all_pages", same_added, chain);
    check("v1_v2_same_removed_chain_all_pages", same_removed, "");
    check("v1_v2_same_accepted_tx_sets_per_chain_block_all_pages", same_sets, "");
    check("paged_delta_reaches_sink", start == sink, start);
    println!("INFO v2_full_missing_fields {missing:?} v2_inputs={inputs} with_resolved_prevout_amount={prevouts}");
    if let Some(t) = first_spend {
        println!("INFO v2_first_spending_tx {t}");
    }
    if let Some(spend) = blocks.iter().flat_map(|b| &b.transactions).find(|t| !t.inputs.is_empty()) {
        let i = &spend.inputs[0];
        println!(
            "INFO getBlocks_spend inputs={} sig_script_bytes={} sequence={} sig_op_count={} outputs={:?}",
            spend.inputs.len(),
            i.signature_script.len(),
            i.sequence,
            i.sig_op_count,
            spend
                .outputs
                .iter()
                .map(|o| (o.value, o.script_public_key.version(), o.script_public_key.script().len()))
                .collect::<Vec<_>>()
        );
    }
    let v2 = g.get_virtual_chain_from_block_v2(genesis, Some(RpcDataVerbosityLevel::Full), None).await.unwrap();
    let v2w = w.get_virtual_chain_from_block_v2(genesis, Some(RpcDataVerbosityLevel::Full), None).await.unwrap();
    check("v2_identical_json_both_transports", serde_json::to_string(&v2).unwrap() == serde_json::to_string(&v2w).unwrap(), "");
    let v2d = g.get_virtual_chain_from_block_v2(genesis, Some(RpcDataVerbosityLevel::Full), Some(10)).await.unwrap();
    println!(
        "INFO v2 min_confirmation_count=10 (upstream default tip distance) added={} vs {}",
        v2d.added_chain_block_hashes.len(),
        v2.added_chain_block_hashes.len()
    );

    // Explicit errors: an unknown hash must be an error, never an empty success.
    let unknown = RpcHash::from_str(&"ab".repeat(32)).unwrap();
    for (t, api) in [("grpc", &g), ("borsh", &w)] {
        let b = api.get_block(unknown, false).await;
        let c1 = api.get_virtual_chain_from_block(unknown, true, None).await;
        let c2 = api.get_virtual_chain_from_block_v2(unknown, None, None).await;
        let bl = api.get_blocks(Some(unknown), true, true).await;
        for (name, err) in [("getBlock", b.err()), ("v1", c1.err()), ("v2", c2.err()), ("getBlocks", bl.err())] {
            check(&format!("{t}.unknown_hash_{name}_is_error"), err.is_some(), format!("{err:?}"));
        }
    }
}

async fn quiet(grpc_host: &str, borsh_host: &str, genesis: RpcHash) {
    let (g, w) = (grpc(grpc_host).await, borsh(borsh_host).await);
    identity("grpc", &g, genesis).await;
    for (t, api) in [("grpc", &g), ("borsh", &w)] {
        let sink = api.get_sink().await.unwrap().sink;
        let v1 = api.get_virtual_chain_from_block(sink, true, None).await.unwrap();
        let v2 = api.get_virtual_chain_from_block_v2(sink, Some(RpcDataVerbosityLevel::Full), None).await.unwrap();
        tokio::time::sleep(Duration::from_secs(3)).await;
        let again = api.get_sink().await.unwrap().sink;
        println!(
            "INFO {t} quiet sink={sink} v1={}/{}/{} v2={}/{}/{}",
            v1.removed_chain_block_hashes.len(),
            v1.added_chain_block_hashes.len(),
            v1.accepted_transaction_ids.len(),
            v2.removed_chain_block_hashes.len(),
            v2.added_chain_block_hashes.len(),
            v2.chain_block_accepted_transactions.len()
        );
        check(
            &format!("{t}.quiet_tip_v1_empty_success"),
            v1.added_chain_block_hashes.is_empty() && v1.removed_chain_block_hashes.is_empty() && sink == again,
            "",
        );
        check(
            &format!("{t}.quiet_tip_v2_empty_success"),
            v2.added_chain_block_hashes.is_empty() && v2.removed_chain_block_hashes.is_empty(),
            "",
        );
    }
}

/// Polls a node that is still syncing from a peer: is_synced, V1 and V2 outcomes until it reports synced.
async fn ibd(grpc_host: &str, genesis: RpcHash) {
    let g = grpc(grpc_host).await;
    for i in 0..600 {
        let info = g.get_server_info().await.unwrap();
        let dag = g.get_block_dag_info().await.unwrap();
        let v1 = g.get_virtual_chain_from_block(genesis, true, None).await.map(|r| r.added_chain_block_hashes.len());
        let v2 = g.get_virtual_chain_from_block_v2(genesis, None, None).await.map(|r| r.added_chain_block_hashes.len());
        println!(
            "INFO ibd t={i} synced={} blocks={} headers={} v1={v1:?} v2={v2:?}",
            info.is_synced, dag.block_count, dag.header_count
        );
        if info.is_synced && i > 0 {
            check("ibd.observed_unsynced_then_synced", true, format!("polls {i}"));
            return;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    check("ibd.observed_unsynced_then_synced", false, "not synced within 600 polls");
}

#[tokio::main]
async fn main() {
    let a: Vec<String> = std::env::args().collect();
    let genesis = |i: usize| a.get(i).and_then(|h| RpcHash::from_str(h).ok());
    match (a.get(1).map(String::as_str), a.len()) {
        (Some("full"), 5) if genesis(4).is_some() => full(&a[2], &a[3], genesis(4).unwrap()).await,
        (Some("quiet"), 5) if genesis(4).is_some() => quiet(&a[2], &a[3], genesis(4).unwrap()).await,
        (Some("ibd"), 4) if genesis(3).is_some() => ibd(&a[2], genesis(3).unwrap()).await,
        _ => {
            eprintln!("usage: i0_rpc_probe full|quiet <grpc> <borsh> <genesis hex> | ibd <grpc> <genesis hex>");
            std::process::exit(2);
        }
    }
    let (passed, failed) = (PASSED.load(Ordering::SeqCst), FAILED.load(Ordering::SeqCst));
    println!("SUMMARY passed={passed} failed={failed}");
    if failed > 0 || passed == 0 {
        eprintln!("i0_rpc_probe: {}", if failed > 0 { "one or more checks failed" } else { "no check ran" });
        std::process::exit(1);
    }
}
