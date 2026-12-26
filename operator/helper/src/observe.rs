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
// Observations only read metadata, DAG summaries and peer lists. Allow headroom for
// tips and peers without using the general client's budget for full blocks.
const RPC_MAX_RESPONSE_SIZE: usize = 1024 * 1024;
/// `systemctl show` answers in milliseconds; past this the manager is stuck and the answer is unknown (#127).
pub const SYSTEMCTL_TIMEOUT: Duration = Duration::from_secs(5);
const UNIT_PROPERTIES: &str = "LoadState,ActiveState,SubState,UnitFileState,Result,MainPID,InvocationID,NRestarts,ExecMainStatus,ActiveEnterTimestamp,ActiveEnterTimestampMonotonic,Job,FragmentPath";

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

/// Test-only: units with this name prefix are reported absent without asking systemd, so unit tests give the same
/// answer on hosts with and without systemd.
#[cfg(test)]
pub const TEST_ABSENT_UNIT: &str = "qaspa-operator-test-absent";

/// Test-only: held by tests that spawn processes and by tests that check `flock` state. A child between fork and exec
/// still holds a copy of every descriptor, so a lock released by the test can look held for that moment.
#[cfg(test)]
pub static PROCESS_TESTS: std::sync::Mutex<()> = std::sync::Mutex::new(());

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

/// Raw systemd properties of the unit, read without privilege. An error, a timeout or an answer without `LoadState` is
/// an `Err`: none of them says anything about the unit (#127).
pub fn unit_properties(unit: &str) -> Result<BTreeMap<String, String>, String> {
    #[cfg(test)]
    if unit.starts_with(TEST_ABSENT_UNIT) {
        return unit_answer(unit, "LoadState=not-found\n");
    }
    let mut command = Command::new("systemctl");
    command.args(["show", unit, "--all", "--property", UNIT_PROPERTIES]);
    let stdout = run_bounded(command, SYSTEMCTL_TIMEOUT).map_err(|e| format!("systemctl show {unit}: {e}"))?;
    unit_answer(unit, &stdout)
}

fn unit_answer(unit: &str, stdout: &str) -> Result<BTreeMap<String, String>, String> {
    let props = parse_unit_show(stdout);
    if !props.contains_key("LoadState") {
        return Err(format!("systemctl show {unit}: no LoadState in the answer"));
    }
    Ok(props)
}

/// Runs a short read-only command and returns its stdout. A failed start, a non-zero exit and a run longer than `limit`
/// are errors; on timeout the child is killed and reaped.
pub fn run_bounded(mut command: Command, limit: Duration) -> Result<String, String> {
    use std::io::Read;
    use std::os::unix::process::CommandExt;
    use std::process::Stdio;
    // Its own process group, so a timeout kills whatever the command started too.
    let mut child = command
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run: {e}"))?;
    let kill_group = |child: &mut std::process::Child| {
        // SAFETY: signals the group this child leads; it was created above and is not reaped yet.
        unsafe { libc::killpg(child.id() as libc::pid_t, libc::SIGKILL) };
        let _ = child.wait();
    };
    // Read both pipes on their own threads so a full pipe never blocks the child past the deadline.
    let pipe = |mut r: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut buf = Vec::new();
            let _ = r.read_to_end(&mut buf);
            String::from_utf8_lossy(&buf).into_owned()
        })
    };
    let out = pipe(Box::new(child.stdout.take().expect("piped stdout")));
    let err = pipe(Box::new(child.stderr.take().expect("piped stderr")));
    let deadline = Instant::now() + limit;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => {
                kill_group(&mut child);
                return Err(format!("timed out after {} ms", limit.as_millis()));
            }
            Err(e) => {
                kill_group(&mut child);
                return Err(format!("cannot wait: {e}"));
            }
        }
    };
    let stdout = out.join().unwrap_or_default();
    let stderr = err.join().unwrap_or_default();
    if status.success() { Ok(stdout) } else { Err(format!("{status}: {}", stderr.trim())) }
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
    service_view_from(unit, &unit_properties(unit))
}

/// `service_view` on properties already read, so `collect` reads the unit once for the view and for `doctor`.
pub fn service_view_from(unit: &str, props: &Result<BTreeMap<String, String>, String>) -> Value {
    let observed = now_ms();
    let props = match props {
        Ok(props) => props,
        Err(reason) => return unavailable(reason.clone()),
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
        "state": service_state(props),
        "load_state": text("LoadState"),
        "active_state": text("ActiveState"),
        "sub_state": text("SubState"),
        "result": text("Result"),
        "boot_enablement": text("UnitFileState"),
        "main_pid": main_pid,
        "invocation_id": text("InvocationID"),
        "restarts": number("NRestarts"),
        "job_active": job_active(props),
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
        let client =
            GrpcClient::connect_with_response_limit(rpc_url.to_owned(), RPC_MAX_RESPONSE_SIZE).await.map_err(|e| e.to_string())?;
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

    fn sh(script: &str) -> Command {
        let mut command = Command::new("sh");
        command.args(["-c", script]);
        command
    }

    /// #127: the bounded runner returns stdout, an error for a failed start or exit, and a timeout for a stuck child,
    /// which it kills.
    #[test]
    fn bounded_commands_report_errors_timeouts_and_empty_output() {
        let _serial = PROCESS_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(run_bounded(sh("echo LoadState=loaded"), Duration::from_secs(5)), Ok("LoadState=loaded\n".into()));
        assert_eq!(run_bounded(sh("true"), Duration::from_secs(5)), Ok(String::new()));
        let failed = run_bounded(sh("echo nope >&2; exit 3"), Duration::from_secs(5)).unwrap_err();
        assert!(failed.contains("nope"), "{failed}");
        let missing = run_bounded(Command::new("/nonexistent/qaspa-systemctl"), Duration::from_secs(5)).unwrap_err();
        assert!(missing.starts_with("cannot run"), "{missing}");
        let started = Instant::now();
        let stuck = run_bounded(sh("exec sleep 30"), Duration::from_millis(200)).unwrap_err();
        assert!(stuck.contains("timed out"), "{stuck}");
        assert!(started.elapsed() < Duration::from_secs(5), "the stuck child is killed, not waited for");
        // a child that fills its pipe beyond the kernel buffer still finishes
        assert_eq!(run_bounded(sh("head -c 1000000 /dev/zero"), Duration::from_secs(5)).map(|o| o.len()), Ok(1_000_000));
    }

    /// #127: an answer without LoadState says nothing about the unit and is an error, not "not installed".
    #[test]
    fn an_empty_unit_answer_is_an_error() {
        assert!(unit_answer("x.service", "").unwrap_err().contains("no LoadState"));
        assert!(unit_answer("x.service", "ActiveState=active\n").is_err());
        assert_eq!(unit_answer("x.service", "LoadState=not-found\n").map(|p| service_state(&p)), Ok("not_installed"));
    }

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
