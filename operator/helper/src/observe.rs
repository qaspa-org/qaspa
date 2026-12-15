//! Read-only observations. Every section carries its own source and time, and an
//! unknown value is reported as `{"status": "unavailable", "reason": ...}`, never as zero.

use kaspa_consensus_core::config::params::pq_devnet_params;
use kaspa_grpc_client::GrpcClient;
use kaspa_hashes::Hash;
use kaspa_rpc_core::api::rpc::RpcApi;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const RPC_TIMEOUT: Duration = Duration::from_secs(5);
const UNIT_PROPERTIES: &str = "LoadState,ActiveState,SubState,UnitFileState,Result,MainPID,InvocationID,NRestarts,ExecMainStatus,ActiveEnterTimestamp,Job,FragmentPath";

pub fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or_default()
}

pub fn timestamp(ms: u64) -> String {
    chrono::DateTime::from_timestamp_millis(ms as i64)
        .map(|t| t.to_rfc3339_opts(chrono::SecondsFormat::Millis, true))
        .unwrap_or_else(|| "unavailable".into())
}

pub fn unavailable(reason: impl Into<String>) -> Value {
    json!({ "status": "unavailable", "reason": reason.into() })
}

#[cfg(test)]
thread_local! {
    /// Test-only: the boot ID a unit test observes instead of the host's (which a non-Linux test host does not have).
    pub static BOOT_ID: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

pub fn boot_id() -> String {
    #[cfg(test)]
    if let Some(boot) = BOOT_ID.with(|b| b.borrow().clone()) {
        return boot;
    }
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id").map(|s| s.trim().to_owned()).unwrap_or_default()
}

/// The trusted expected identity comes from the selected profile, never from the observed node.
pub fn expected_identity(profile: &str) -> Option<(Hash, Hash)> {
    match profile {
        "pq-devnet" => {
            let params = pq_devnet_params();
            Some((Hash::from_bytes(params.pq_chain_id?), params.genesis.hash))
        }
        _ => None,
    }
}

pub fn parse_unit_show(text: &str) -> BTreeMap<String, String> {
    text.lines().filter_map(|line| line.split_once('=')).map(|(k, v)| (k.to_owned(), v.to_owned())).collect()
}

/// Raw systemd properties of the unit, read without privilege.
pub fn unit_properties(unit: &str) -> Result<BTreeMap<String, String>, String> {
    let output = Command::new("systemctl")
        .args(["show", unit, "--all", "--property", UNIT_PROPERTIES])
        .output()
        .map_err(|e| format!("systemctl unavailable: {e}"))?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned());
    }
    Ok(parse_unit_show(&String::from_utf8_lossy(&output.stdout)))
}

/// Service state is the unit's lifecycle only. A running process is not chain readiness.
pub fn service_state(props: &BTreeMap<String, String>) -> &'static str {
    let get = |k: &str| props.get(k).map(String::as_str).unwrap_or("");
    if get("LoadState") != "loaded" {
        return "not_installed";
    }
    match get("ActiveState") {
        "active" | "reloading" => "running",
        "activating" => "starting",
        "deactivating" => "stopping",
        "inactive" => "stopped",
        "failed" => "fault",
        _ => "unknown",
    }
}

/// systemctl show --all prints an empty Job value when no job is attached.
fn job_active(props: &BTreeMap<String, String>) -> Option<bool> {
    let value = props.get("Job")?;
    if value.is_empty() { Some(false) } else { value.parse::<u32>().ok().map(|id| id != 0) }
}

pub fn service_view(unit: &str) -> Value {
    let observed = now_ms();
    let props = match unit_properties(unit) {
        Ok(props) => props,
        Err(reason) => return unavailable(reason),
    };
    let text = |k: &str| match props.get(k).map(String::as_str) {
        None | Some("") => Value::Null,
        Some(v) => Value::String(v.to_owned()),
    };
    let number = |k: &str| props.get(k).and_then(|v| v.parse::<u64>().ok()).map(Value::from).unwrap_or(Value::Null);
    let main_pid = props.get("MainPID").and_then(|v| v.parse::<u64>().ok()).filter(|pid| *pid != 0);
    json!({
        "status": "ok",
        "source": "systemd",
        "observed_at": timestamp(observed),
        "observed_at_ms": observed,
        "unit": unit,
        "state": service_state(&props),
        "load_state": text("LoadState"),
        "active_state": text("ActiveState"),
        "sub_state": text("SubState"),
        "result": text("Result"),
        "boot_enablement": text("UnitFileState"),
        "main_pid": main_pid,
        "invocation_id": text("InvocationID"),
        "restarts": number("NRestarts"),
        "job_active": job_active(&props),
        "active_since": text("ActiveEnterTimestamp"),
    })
}

// statvfs field widths differ between Linux (u64) and other unix targets; the casts are needed there.
#[allow(clippy::unnecessary_cast)]
pub fn disk_view(path: &Path) -> Value {
    let observed = now_ms();
    let Ok(c_path) = CString::new(path.as_os_str().as_bytes()) else {
        return unavailable("invalid path");
    };
    // SAFETY: statvfs only writes into the zeroed struct we own; the path is NUL-terminated.
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(c_path.as_ptr(), &mut stat) } != 0 {
        return unavailable(format!("statvfs {}: {}", path.display(), std::io::Error::last_os_error()));
    }
    let fragment = stat.f_frsize as u64;
    let total = stat.f_blocks as u64 * fragment;
    let free = stat.f_bfree as u64 * fragment;
    json!({
        "status": "ok",
        "source": "statvfs",
        "observed_at": timestamp(observed),
        "observed_at_ms": observed,
        "path": path,
        "unit": "bytes",
        "total_bytes": total,
        "used_bytes": total.saturating_sub(free),
        "available_bytes": stat.f_bavail as u64 * fragment,
    })
}

/// A detail query bounded by the observation's deadline: its own error, or "rpc timeout" once the budget is spent.
async fn within<T, E: std::fmt::Display>(
    deadline: tokio::time::Instant,
    query: impl std::future::Future<Output = Result<T, E>>,
) -> Result<T, String> {
    match tokio::time::timeout_at(deadline, query).await {
        Ok(result) => result.map_err(|e| e.to_string()),
        Err(_) => Err("rpc timeout".into()),
    }
}

/// Identity, sync and peers over the existing gRPC client and RPC types.
pub async fn chain_view(rpc_url: &str, profile: &str) -> Value {
    let started = Instant::now();
    let observed = now_ms();
    let Some((expected_chain, expected_genesis)) = expected_identity(profile) else {
        return unavailable(format!("no trusted identity for profile {profile}"));
    };
    // One budget for the whole observation; server info (identity) is kept once it arrived, and a detail query that
    // runs out of the budget is unavailable on its own (review 4907401994), as a detail query error already is.
    let deadline = tokio::time::Instant::now() + RPC_TIMEOUT;
    let result = tokio::time::timeout_at(deadline, async {
        let client = GrpcClient::connect(rpc_url.to_owned()).await.map_err(|e| e.to_string())?;
        match client.get_server_info().await {
            Ok(info) => Ok((client, info)),
            Err(e) => {
                let _ = client.disconnect().await;
                Err(e.to_string())
            }
        }
    })
    .await;
    let (client, info) = match result {
        Err(_) => return chain_unavailable(rpc_url, observed, "rpc timeout"),
        Ok(Err(reason)) => return chain_unavailable(rpc_url, observed, &reason),
        Ok(Ok(parts)) => parts,
    };
    let dag = within(deadline, client.get_block_dag_info()).await;
    let peers = within(deadline, client.get_connected_peer_info()).await;
    let _ = tokio::time::timeout_at(deadline, client.disconnect()).await;
    let identity_error = info.verify_pq_identity(expected_chain, expected_genesis).err().map(|e| e.to_string());
    let state = match (&identity_error, info.is_synced) {
        (Some(_), _) => "identity_mismatch",
        (None, true) => "synced",
        (None, false) => "syncing",
    };
    let dag = match dag {
        Ok(d) => json!({
            "status": "ok",
            "block_count": d.block_count,
            "header_count": d.header_count,
            "virtual_daa_score": d.virtual_daa_score,
            "tip_count": d.tip_hashes.len(),
            "sink": d.sink.to_string(),
            "past_median_time_ms": d.past_median_time,
        }),
        Err(e) => unavailable(e.to_string()),
    };
    let peers = match peers {
        Ok(p) => json!({
            "status": "ok",
            "connected": p.peer_info.len(),
            "outbound": p.peer_info.iter().filter(|peer| peer.is_outbound).count(),
        }),
        Err(e) => unavailable(e.to_string()),
    };
    json!({
        "status": "ok",
        "source": "grpc",
        "endpoint": rpc_url,
        "observed_at": timestamp(observed),
        "observed_at_ms": observed,
        "latency_ms": started.elapsed().as_millis() as u64,
        "state": state,
        "identity": {
            "match": identity_error.is_none(),
            "error": identity_error,
            "network_id": info.network_id.to_string(),
            "pq_chain_id": info.pq_chain_id.map(|h| h.to_string()),
            "genesis_hash": info.genesis_hash.map(|h| h.to_string()),
            "pq_payment_version": info.pq_payment_version,
            "server_version": info.server_version,
        },
        "is_synced": info.is_synced,
        "has_utxo_index": info.has_utxo_index,
        "virtual_daa_score": info.virtual_daa_score,
        "dag": dag,
        "peers": peers,
    })
}

fn chain_unavailable(endpoint: &str, observed: u64, reason: &str) -> Value {
    json!({
        "status": "unavailable",
        "source": "grpc",
        "endpoint": endpoint,
        "observed_at": timestamp(observed),
        "observed_at_ms": observed,
        "state": "unavailable",
        "reason": reason,
    })
}

/// Bounded journal tail. Without journal access the section is unavailable, not empty.
pub fn journal_view(unit: &str, lines: u32) -> Value {
    let observed = now_ms();
    let lines = lines.clamp(1, 500);
    let output = match Command::new("journalctl")
        .args(["--unit", unit, "--lines", &lines.to_string(), "--output", "short-iso", "--no-pager"])
        .output()
    {
        Ok(output) => output,
        Err(e) => return unavailable(format!("journalctl unavailable: {e}")),
    };
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() || stderr.contains("insufficient permissions") {
        return unavailable(format!("journal not readable: {}", stderr.trim()));
    }
    let entries: Vec<String> =
        String::from_utf8_lossy(&output.stdout).lines().filter(|l| !l.starts_with("-- ")).map(str::to_owned).collect();
    json!({
        "schema": "qaspa.operator.journal.v1",
        "status": "ok",
        "source": "journalctl",
        "unit": unit,
        "observed_at": timestamp(observed),
        "requested_lines": lines,
        "lines": entries,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Review 4907401994: a detail query that outlives the observation budget is unavailable on its own, with its own
    /// error otherwise; it never takes the server info obtained before it with it.
    #[tokio::test]
    async fn a_detail_query_is_bounded_by_the_observation_deadline() {
        let deadline = tokio::time::Instant::now() + std::time::Duration::from_millis(200);
        let stalled = within(deadline, std::future::pending::<Result<u8, String>>()).await;
        assert_eq!(stalled, Err("rpc timeout".into()));
        assert!(tokio::time::Instant::now() < deadline + std::time::Duration::from_secs(2));
        let later = tokio::time::Instant::now() + std::time::Duration::from_secs(5);
        assert_eq!(within(later, async { Err::<u8, _>("peer query failed") }).await, Err("peer query failed".into()));
        assert_eq!(within(later, async { Ok::<u8, String>(7) }).await, Ok(7));
    }

    #[test]
    fn service_state_separates_lifecycle_states() {
        let props = |load: &str, active: &str| parse_unit_show(&format!("LoadState={load}\nActiveState={active}\n"));
        assert_eq!(service_state(&props("loaded", "active")), "running");
        assert_eq!(service_state(&props("loaded", "activating")), "starting");
        assert_eq!(service_state(&props("loaded", "inactive")), "stopped");
        assert_eq!(service_state(&props("loaded", "failed")), "fault");
        assert_eq!(service_state(&props("not-found", "inactive")), "not_installed");
    }

    #[test]
    fn unit_job_distinguishes_idle_pending_and_unknown() {
        assert_eq!(job_active(&parse_unit_show("Job=\n")), Some(false));
        assert_eq!(job_active(&parse_unit_show("Job=0\n")), Some(false));
        assert_eq!(job_active(&parse_unit_show("Job=42\n")), Some(true));
        assert_eq!(job_active(&parse_unit_show("Job=invalid\n")), None);
        assert_eq!(job_active(&parse_unit_show("ActiveState=active\n")), None);
    }

    #[test]
    fn unit_show_keeps_values_with_equals_signs() {
        let props = parse_unit_show("MainPID=0\nActiveEnterTimestamp=Thu 2026-12-10 a=b\n");
        assert_eq!(props["MainPID"], "0");
        assert_eq!(props["ActiveEnterTimestamp"], "Thu 2026-12-10 a=b");
    }

    #[test]
    fn only_known_profiles_have_a_trusted_identity() {
        assert!(expected_identity("pq-devnet").is_some());
        assert!(expected_identity("mainnet").is_none());
    }

    #[test]
    fn missing_disk_path_is_unavailable_not_zero() {
        let view = disk_view(Path::new("/nonexistent/qaspa-operator-test"));
        assert_eq!(view["status"], "unavailable");
        assert!(view.get("total_bytes").is_none());
    }
}
