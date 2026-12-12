//! `qaspa-operator`: the one local operations layer shared by the Cockpit page and the console.
//!
//! It reads a fixed instance config, reports structured status and performs bounded
//! start/stop/restart actions on that one systemd unit under a host lock, retaining a
//! small record of recent operations. It never opens a wallet, prompts or signs.

mod observe;

use clap::{Parser, Subcommand, ValueEnum};
use observe::{boot_id, now_ms, timestamp};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::PermissionsExt;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const DEFAULT_CONFIG: &str = "/etc/qaspa/operator.json";
const CONFIG_SCHEMA: &str = "qaspa.operator.config.v1";
const STALE_AFTER_MS: u64 = 30_000;
const RETAINED_OPERATIONS: usize = 16;
const ACTION_TIMEOUT: Duration = Duration::from_secs(150);
const RPC_READY_WAIT: Duration = Duration::from_secs(60);

#[derive(Parser)]
#[command(name = "qaspa-operator", version, about = "Qaspa node status and bounded unit operations (no wallet access)")]
struct Cli {
    /// Instance configuration (JSON, schema qaspa.operator.config.v1)
    #[arg(long, default_value = DEFAULT_CONFIG)]
    config: PathBuf,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// One-shot structured status: target, service, chain, disk and latest operation
    Status,
    /// Start, stop or restart the configured unit under the operation lock
    Act {
        action: Action,
        /// Logical operation ID; repeating it returns the original result instead of acting again
        #[arg(long)]
        op_id: Option<String>,
        /// Run the action in a transient systemd unit so it survives a closed browser or console
        #[arg(long)]
        detach: bool,
    },
    /// Show a retained operation (default: the latest)
    Op {
        #[arg(long)]
        id: Option<String>,
    },
    /// Bounded journal tail of the configured unit
    Journal {
        #[arg(long, default_value_t = 50)]
        lines: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Action {
    Start,
    Stop,
    Restart,
}

impl Action {
    fn verb(self) -> &'static str {
        match self {
            Action::Start => "start",
            Action::Stop => "stop",
            Action::Restart => "restart",
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Config {
    schema: String,
    instance: String,
    unit: String,
    profile: String,
    rpc_url: String,
    appdir: PathBuf,
    state_dir: PathBuf,
}

fn plain_absolute(path: &Path) -> bool {
    path.is_absolute() && path.components().all(|c| matches!(c, Component::RootDir | Component::Normal(_)))
}

fn validate_config(c: &Config) -> Result<(), String> {
    let name_ok = |s: &str, extra: &str| s.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || extra.contains(ch));
    if c.schema != CONFIG_SCHEMA {
        return Err(format!("schema must be {CONFIG_SCHEMA}"));
    }
    if c.instance.is_empty() || c.instance.len() > 32 || !name_ok(&c.instance, "-") {
        return Err("instance must be 1-32 characters of [a-z0-9-]".into());
    }
    if !(c.unit.starts_with("qaspa-") && c.unit.ends_with(".service") && c.unit.len() <= 64 && name_ok(&c.unit, "-@._")) {
        return Err("unit must be a qaspa-*.service name".into());
    }
    if observe::expected_identity(&c.profile).is_none() {
        return Err(format!("unsupported profile {}", c.profile));
    }
    let port = ["grpc://127.0.0.1:", "grpc://localhost:", "grpc://[::1]:"].iter().find_map(|p| c.rpc_url.strip_prefix(p));
    if !port.is_some_and(|p| p.parse::<u16>().is_ok_and(|p| p != 0)) {
        return Err("rpc_url must be a loopback grpc:// endpoint with a port".into());
    }
    if !plain_absolute(&c.appdir) || !plain_absolute(&c.state_dir) {
        return Err("appdir and state_dir must be absolute paths without . or ..".into());
    }
    Ok(())
}

fn load_config(path: &Path) -> Result<Config, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let config: Config = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    validate_config(&config)?;
    Ok(config)
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Operation {
    id: String,
    action: Action,
    instance: String,
    unit: String,
    /// pending | final | uncertain
    state: String,
    /// succeeded | failed | refused, once final
    outcome: Option<String>,
    message: String,
    requested_at: String,
    updated_at: String,
    boot_id: String,
    before: Value,
    after: Value,
    rpc_ready_after_ms: Option<u64>,
}

#[derive(Default, Deserialize, Serialize)]
struct Store {
    schema: String,
    recent: Vec<Operation>,
}

struct Paths {
    store: PathBuf,
    lock: PathBuf,
}

impl Paths {
    fn new(c: &Config) -> Self {
        Paths { store: c.state_dir.join("operations.json"), lock: c.state_dir.join("lock") }
    }
}

fn load_store(paths: &Paths) -> Result<Store, String> {
    match fs::read_to_string(&paths.store) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{}: {e}", paths.store.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Store::default()),
        Err(e) => Err(format!("{}: {e}", paths.store.display())),
    }
}

fn save_store(paths: &Paths, store: &mut Store) -> Result<(), String> {
    store.schema = "qaspa.operator.operations.v1".into();
    store.recent.truncate(RETAINED_OPERATIONS);
    let tmp = paths.store.with_extension("json.tmp");
    let write = || -> std::io::Result<()> {
        let mut file = File::create(&tmp)?;
        file.write_all(serde_json::to_string_pretty(store).expect("serializable store").as_bytes())?;
        file.sync_all()?;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o644))?;
        fs::rename(&tmp, &paths.store)
    };
    write().map_err(|e| format!("cannot record operation result in {}: {e}", paths.store.display()))
}

/// Exclusive host lock for mutations. `None` means another Qaspa operation holds it.
fn try_lock(paths: &Paths) -> Result<Option<File>, String> {
    let file = OpenOptions::new().create(true).truncate(false).write(true).open(&paths.lock).map_err(|e| e.to_string())?;
    // SAFETY: flock on a descriptor we own.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 { Ok(Some(file)) } else { Ok(None) }
}

/// Whether an operation worker currently holds the lock, testable without write access.
fn worker_active(paths: &Paths) -> Option<bool> {
    let file = File::open(&paths.lock).ok()?;
    // SAFETY: flock on a descriptor we own; dropped (and released) at return.
    Some(unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) } != 0)
}

/// A pending record whose worker is gone (or from an earlier boot) is uncertain:
/// the unit's actual state, not the record, is then the authority.
fn reconcile(store: &mut Store, worker_active: Option<bool>, boot: &str) -> bool {
    let mut changed = false;
    for op in store.recent.iter_mut().filter(|op| op.state == "pending") {
        if worker_active == Some(false) || op.boot_id != boot {
            op.state = "uncertain".into();
            op.message = "the operation worker ended before recording a final result; re-observe the unit state".into();
            op.updated_at = timestamp(now_ms());
            changed = true;
        }
    }
    changed
}

fn valid_op_id(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn exit_for(op: &Operation) -> u8 {
    match (op.state.as_str(), op.outcome.as_deref()) {
        ("final", Some("succeeded")) | ("pending", _) => 0,
        ("final", Some("refused")) => 3,
        ("uncertain", _) => 5,
        _ => 1,
    }
}

fn response(kind: &str, message: impl Into<String>, extra: Value) -> Value {
    let mut value =
        json!({ "schema": "qaspa.operator.result.v1", "result": kind, "message": message.into(), "observed_at": timestamp(now_ms()) });
    if let (Some(map), Value::Object(extra)) = (value.as_object_mut(), extra) {
        map.extend(extra);
    }
    value
}

fn unit_snapshot(unit: &str) -> Value {
    observe::service_view(unit)
}

fn rpc_identity_ready(chain: &Value) -> bool {
    chain["status"] == "ok" && chain["identity"]["match"] == true
}

async fn wait_rpc(config: &Config) -> Option<u64> {
    let started = std::time::Instant::now();
    while started.elapsed() < RPC_READY_WAIT {
        if rpc_identity_ready(&observe::chain_view(&config.rpc_url, &config.profile).await) {
            return Some(started.elapsed().as_millis() as u64);
        }
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    None
}

enum ActionError {
    Failed(String),
    Uncertain(String),
}

async fn systemctl(action: Action, unit: &str) -> Result<(), ActionError> {
    let mut command = tokio::process::Command::new("systemctl");
    command.args(["--job-mode=fail", action.verb(), unit]).kill_on_drop(true);
    match tokio::time::timeout(ACTION_TIMEOUT, command.output()).await {
        Err(_) => Err(ActionError::Uncertain(format!(
            "systemctl {} did not finish within {}s; re-observe the unit and its pending job",
            action.verb(),
            ACTION_TIMEOUT.as_secs()
        ))),
        Ok(Err(e)) => Err(ActionError::Uncertain(e.to_string())),
        Ok(Ok(out)) if out.status.success() => Ok(()),
        Ok(Ok(out)) => Err(ActionError::Failed(String::from_utf8_lossy(&out.stderr).trim().to_owned())),
    }
}

/// A new operation may only act on an observed, settled unit. A timed-out
/// systemctl client can leave a manager job behind after the host lock is released.
fn settled_unit(view: &Value) -> bool {
    view["job_active"] == false && matches!(view["active_state"].as_str(), Some("active" | "inactive" | "failed"))
}

/// Precondition on the actual unit state. `systemctl restart` would start a stopped unit,
/// so restart is refused unless the unit is running.
fn precondition(action: Action, before: &Value) -> Option<(&'static str, &'static str)> {
    let state = before["state"].as_str().unwrap_or("unknown");
    match (action, state) {
        (_, "not_installed") => Some(("refused", "the unit is not installed")),
        _ if !settled_unit(before) => {
            Some(("refused", "unit state is unavailable or a systemd job is in progress; re-observe before acting"))
        }
        (Action::Restart, s) if s != "running" => {
            Some(("refused", "the unit is not running; restart would start it, use start explicitly"))
        }
        (Action::Start, "running") => Some(("succeeded", "already running; nothing changed")),
        (Action::Stop, "stopped") | (Action::Stop, "fault") => Some(("succeeded", "already stopped; nothing changed")),
        _ => None,
    }
}

fn verified(action: Action, before: &Value, after: &Value) -> bool {
    let active = after["active_state"] == "active";
    match action {
        Action::Start => active,
        Action::Restart => active && after["invocation_id"] != before["invocation_id"],
        Action::Stop => matches!(after["active_state"].as_str(), Some("inactive" | "failed")),
    }
}

async fn act(config: &Config, action: Action, op_id: Option<String>) -> (Value, u8) {
    let paths = Paths::new(config);
    if let Some(id) = &op_id
        && !valid_op_id(id)
    {
        return (response("invalid", "op-id must be 8-64 characters of [A-Za-z0-9-]", json!({})), 2);
    }
    if let Err(e) = fs::create_dir_all(&config.state_dir) {
        return (response("failed", format!("state directory: {e}"), json!({})), 1);
    }
    let _lock = match try_lock(&paths) {
        Ok(Some(lock)) => lock,
        Ok(None) => {
            let current = load_store(&paths).ok().and_then(|s| s.recent.into_iter().find(|op| op.state == "pending"));
            return (response("conflict", "another Qaspa operation is running", json!({ "active_operation": current })), 4);
        }
        Err(e) => return (response("failed", format!("operation lock: {e}"), json!({})), 1),
    };
    let mut store = match load_store(&paths) {
        Ok(store) => store,
        Err(e) => return (response("failed", e, json!({})), 1),
    };
    // We hold the lock, so any pending record has no live worker.
    reconcile(&mut store, Some(false), &boot_id());
    if let Some(id) = &op_id
        && let Some(existing) = store.recent.iter().find(|op| &op.id == id)
    {
        if existing.action == action {
            let code = exit_for(existing);
            return (response("existing", "operation already recorded; not executed again", json!({ "operation": existing })), code);
        }
        return (response("conflict", "operation id already used for a different action", json!({ "operation": existing })), 4);
    }
    let before = unit_snapshot(&config.unit);
    let now = timestamp(now_ms());
    let mut op = Operation {
        id: op_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
        action,
        instance: config.instance.clone(),
        unit: config.unit.clone(),
        state: "pending".into(),
        outcome: None,
        message: String::new(),
        requested_at: now.clone(),
        updated_at: now,
        boot_id: boot_id(),
        before: before.clone(),
        after: Value::Null,
        rpc_ready_after_ms: None,
    };
    if let Some((outcome, message)) = precondition(action, &before) {
        op.state = "final".into();
        op.outcome = Some(outcome.into());
        op.message = message.into();
        op.after = before;
    } else {
        store.recent.insert(0, op.clone());
        if let Err(e) = save_store(&paths, &mut store) {
            return (response("failed", e, json!({})), 1);
        }
        let result = systemctl(action, &config.unit).await;
        let after = unit_snapshot(&config.unit);
        op.state = "final".into();
        match result {
            Err(ActionError::Uncertain(e)) => {
                op.state = "uncertain".into();
                op.message = e;
            }
            Err(ActionError::Failed(e)) if !settled_unit(&after) => {
                op.state = "uncertain".into();
                op.message = format!("{e}; re-observe the unit and its pending job");
            }
            Err(ActionError::Failed(e)) => {
                op.outcome = Some("failed".into());
                op.message = e;
            }
            Ok(()) if !settled_unit(&after) => {
                op.state = "uncertain".into();
                op.message = "systemctl returned, but unit state is unavailable or a systemd job is in progress".into();
            }
            Ok(()) if !verified(action, &before, &after) => {
                op.outcome = Some("failed".into());
                op.message = format!("systemctl {} returned, but the unit is {}", action.verb(), after["state"]);
            }
            Ok(()) => {
                op.outcome = Some("succeeded".into());
                op.message = format!("unit {}", if action == Action::Stop { "stopped" } else { "running with a new invocation" });
                if action != Action::Stop {
                    op.rpc_ready_after_ms = wait_rpc(config).await;
                    if op.rpc_ready_after_ms.is_none() {
                        op.message.push_str("; expected node RPC identity was not verified within 60s (see status and journal)");
                    }
                }
            }
        }
        op.after = unit_snapshot(&config.unit);
        store.recent.retain(|o| o.id != op.id);
    }
    op.updated_at = timestamp(now_ms());
    store.recent.insert(0, op.clone());
    if let Err(e) = save_store(&paths, &mut store) {
        // The unit changed but the result could not be recorded: say so explicitly.
        return (response("uncertain", e, json!({ "operation": op })), 5);
    }
    let code = exit_for(&op);
    (response("recorded", op.message.clone(), json!({ "operation": op })), code)
}

/// Submit the same `act` as a transient systemd unit and return the first recorded state.
async fn detach(cli: &Cli, config: &Config, action: Action, op_id: Option<String>) -> (Value, u8) {
    let paths = Paths::new(config);
    let id = op_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    if !valid_op_id(&id) {
        return (response("invalid", "op-id must be 8-64 characters of [A-Za-z0-9-]", json!({})), 2);
    }
    if let Ok(store) = load_store(&paths)
        && let Some(existing) = store.recent.into_iter().find(|op| op.id == id)
    {
        let (kind, code) = if existing.action == action { ("existing", exit_for(&existing)) } else { ("conflict", 4) };
        return (response(kind, "operation id already recorded; not executed again", json!({ "operation": existing })), code);
    }
    if worker_active(&paths) == Some(true) {
        return (response("conflict", "another Qaspa operation is running", json!({})), 4);
    }
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => return (response("failed", e.to_string(), json!({})), 1),
    };
    let status = tokio::process::Command::new("systemd-run")
        .arg(format!("--unit=qaspa-operator-op-{id}"))
        .args(["--collect", "--quiet", "--no-block", "--description=Qaspa operator action"])
        .arg(exe)
        .arg("--config")
        .arg(&cli.config)
        .args(["act", action.verb(), "--op-id", &id])
        .output()
        .await;
    match status {
        Ok(out) if out.status.success() => {}
        Ok(out) => return (response("failed", String::from_utf8_lossy(&out.stderr).trim().to_owned(), json!({})), 1),
        Err(e) => return (response("failed", e.to_string(), json!({})), 1),
    }
    for _ in 0..50 {
        if let Some(op) = load_store(&paths).ok().and_then(|s| s.recent.into_iter().find(|op| op.id == id)) {
            return (response("submitted", "operation recorded", json!({ "operation": op })), 0);
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    (response("submitted", "submitted; inspect with `op --id`", json!({ "operation_id": id })), 0)
}

fn view_store(config: &Config) -> Result<Store, String> {
    let paths = Paths::new(config);
    let mut store = load_store(&paths)?;
    reconcile(&mut store, worker_active(&paths), &boot_id());
    Ok(store)
}

fn operation_view(config: &Config, id: Option<&str>) -> (Value, u8) {
    let store = match view_store(config) {
        Ok(store) => store,
        Err(e) => return (response("unavailable", e, json!({})), 1),
    };
    match id {
        None => (response("latest", "", json!({ "operation": store.recent.first() })), 0),
        Some(id) => match store.recent.into_iter().find(|op| op.id == id) {
            Some(op) => {
                let code = exit_for(&op);
                (response("found", "", json!({ "operation": op })), code)
            }
            None => (
                response(
                    "unknown",
                    "not among the retained operations (not yet recorded, unknown or expired); this lookup executed no action",
                    json!({ "id": id }),
                ),
                6,
            ),
        },
    }
}

async fn status(config: &Config) -> Value {
    let (chain_id, genesis) = observe::expected_identity(&config.profile).expect("validated profile");
    let observed = now_ms();
    let latest = view_store(config).map(|s| json!(s.recent.first())).unwrap_or_else(observe::unavailable);
    json!({
        "schema": "qaspa.operator.status.v1",
        "helper_version": env!("CARGO_PKG_VERSION"),
        "observed_at": timestamp(observed),
        "observed_at_ms": observed,
        "stale_after_ms": STALE_AFTER_MS,
        "target": {
            "instance": config.instance,
            "unit": config.unit,
            "profile": config.profile,
            "rpc_url": config.rpc_url,
            "appdir": config.appdir,
            "expected_identity": { "network_id": "devnet", "pq_chain_id": chain_id.to_string(), "genesis_hash": genesis.to_string(), "pq_payment_version": 1 },
        },
        "service": observe::service_view(&config.unit),
        "chain": observe::chain_view(&config.rpc_url, &config.profile).await,
        "disk": observe::disk_view(&config.appdir),
        "operation": latest,
    })
}

fn is_root() -> bool {
    // SAFETY: geteuid has no preconditions.
    unsafe { libc::geteuid() == 0 }
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    let config = match load_config(&cli.config) {
        Ok(config) => config,
        Err(e) => {
            println!("{}", response("invalid_config", e, json!({})));
            return ExitCode::from(2);
        }
    };
    let (value, code) = match &cli.command {
        Cmd::Status => (status(&config).await, 0),
        Cmd::Journal { lines } => (observe::journal_view(&config.unit, *lines), 0),
        Cmd::Op { id } => operation_view(&config, id.as_deref()),
        Cmd::Act { .. } if !is_root() => {
            (response("refused", "administrative access is required (Cockpit administrative access or sudo)", json!({})), 3)
        }
        Cmd::Act { action, op_id, detach: true } => detach(&cli, &config, *action, op_id.clone()).await,
        Cmd::Act { action, op_id, detach: false } => act(&config, *action, op_id.clone()).await,
    };
    println!("{value}");
    ExitCode::from(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config() -> Config {
        Config {
            schema: CONFIG_SCHEMA.into(),
            instance: "node".into(),
            unit: "qaspa-node.service".into(),
            profile: "pq-devnet".into(),
            rpc_url: "grpc://127.0.0.1:16610".into(),
            appdir: "/var/lib/qaspa/node".into(),
            state_dir: "/var/lib/qaspa-operator".into(),
        }
    }

    #[test]
    fn config_validation_rejects_unsafe_values() {
        assert!(validate_config(&config()).is_ok());
        for mutate in [
            (|c: &mut Config| c.unit = "ssh.service".into()) as fn(&mut Config),
            |c| c.unit = "qaspa-x;rm.service".into(),
            |c| c.rpc_url = "grpc://10.0.0.1:16610".into(),
            |c| c.rpc_url = "grpc://127.0.0.1:".into(),
            |c| c.appdir = "relative".into(),
            |c| c.state_dir = "/var/lib/../etc".into(),
            |c| c.profile = "mainnet".into(),
            |c| c.schema = "v0".into(),
        ] {
            let mut c = config();
            mutate(&mut c);
            assert!(validate_config(&c).is_err(), "{c:?}");
        }
    }

    #[test]
    fn unknown_config_fields_are_rejected() {
        let mut value = serde_json::to_value(config()).unwrap();
        value["extra"] = json!(1);
        assert!(serde_json::from_value::<Config>(value).is_err());
    }

    #[test]
    fn restart_never_starts_a_stopped_unit() {
        let stopped = json!({ "state": "stopped", "active_state": "inactive", "job_active": false });
        assert_eq!(precondition(Action::Restart, &stopped).unwrap().0, "refused");
        assert_eq!(precondition(Action::Stop, &stopped).unwrap().0, "succeeded");
        assert!(precondition(Action::Start, &stopped).is_none());
        let running = json!({ "state": "running", "active_state": "active", "job_active": false });
        assert!(precondition(Action::Restart, &running).is_none());
        assert_eq!(precondition(Action::Start, &running).unwrap().0, "succeeded");
    }

    #[test]
    fn rpc_readiness_requires_verified_identity() {
        assert!(!rpc_identity_ready(&json!({ "status": "ok", "identity": { "match": false } })));
        assert!(!rpc_identity_ready(&json!({ "status": "ok" })));
        assert!(!rpc_identity_ready(&json!({ "status": "unavailable", "identity": { "match": true } })));
        assert!(rpc_identity_ready(&json!({ "status": "ok", "state": "syncing", "identity": { "match": true } })));
    }

    #[test]
    fn conflicting_manager_job_or_unknown_state_refuses_new_action() {
        for snapshot in [
            json!({ "state": "running", "active_state": "active", "job_active": true }),
            json!({ "state": "starting", "active_state": "activating", "job_active": false }),
            json!({ "state": "stopping", "active_state": "deactivating", "job_active": false }),
            json!({ "state": "running", "active_state": "active" }),
            json!({ "status": "unavailable" }),
        ] {
            for action in [Action::Start, Action::Stop, Action::Restart] {
                assert_eq!(precondition(action, &snapshot).unwrap().0, "refused", "{snapshot}");
            }
        }
    }

    #[test]
    fn restart_requires_a_new_invocation() {
        let before = json!({ "active_state": "active", "invocation_id": "a" });
        assert!(!verified(Action::Restart, &before, &json!({ "active_state": "active", "invocation_id": "a" })));
        assert!(verified(Action::Restart, &before, &json!({ "active_state": "active", "invocation_id": "b" })));
        assert!(verified(Action::Stop, &before, &json!({ "active_state": "inactive" })));
    }

    #[test]
    fn orphaned_pending_becomes_uncertain() {
        let op = Operation {
            id: "op-00000001".into(),
            action: Action::Restart,
            instance: "node".into(),
            unit: "qaspa-node.service".into(),
            state: "pending".into(),
            outcome: None,
            message: String::new(),
            requested_at: String::new(),
            updated_at: String::new(),
            boot_id: "boot-a".into(),
            before: Value::Null,
            after: Value::Null,
            rpc_ready_after_ms: None,
        };
        let mut store = Store { schema: String::new(), recent: vec![op.clone()] };
        assert!(!reconcile(&mut store, Some(true), "boot-a"));
        assert_eq!(store.recent[0].state, "pending");
        assert!(reconcile(&mut store, Some(true), "boot-b"));
        assert_eq!(store.recent[0].state, "uncertain");
        let mut store = Store { schema: String::new(), recent: vec![op] };
        assert!(reconcile(&mut store, Some(false), "boot-a"));
        assert_eq!(exit_for(&store.recent[0]), 5);
    }

    #[test]
    fn op_ids_are_bounded() {
        assert!(valid_op_id("0b9f3c1e-1d2a-4c55-9a51-2f3c1b2a9d10"));
        assert!(!valid_op_id("short"));
        assert!(!valid_op_id("../../etc/passwd-0000"));
    }
}
