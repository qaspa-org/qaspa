//! `qaspa-operator`: the one local operations layer shared by the Cockpit page and the console.
//!
//! It reads a fixed instance config, reports structured status, applies the finite node settings
//! table, performs bounded start/stop/restart actions on that one systemd unit and installs the
//! verified node-role artifact, all under one host lock with a small retained record of recent
//! operations. It never opens a wallet, prompts or signs.

mod bridge;
mod collect;
mod doctor;
mod install;
mod observe;
mod settings;
mod update;

use clap::{Parser, Subcommand, ValueEnum};
use observe::{boot_id, now_ms, timestamp};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

const DEFAULT_CONFIG: &str = "/etc/qaspa/operator.json";
const CONFIG_SCHEMA: &str = "qaspa.operator.config.v1";
const STALE_AFTER_MS: u64 = 30_000;
const RETAINED_OPERATIONS: usize = 16;
const ACTION_TIMEOUT: Duration = Duration::from_secs(150);
const RPC_READY_WAIT: Duration = Duration::from_secs(60);
/// A dispatched worker waits this long for the lock its own reservation is queued behind.
const WORKER_LOCK_WAIT: Duration = Duration::from_secs(30);

#[derive(Parser)]
#[command(name = "qaspa-operator", version, about = "Qaspa node status, settings and bounded operations (no wallet access)")]
struct Cli {
    /// Instance configuration (JSON, schema qaspa.operator.config.v1)
    #[arg(long, default_value = DEFAULT_CONFIG)]
    config: PathBuf,
    #[command(subcommand)]
    command: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// One-shot structured status: target, service, chain, disk, settings, installation and latest operation
    Status,
    /// One verdict for this host's node: each check with its reason and next action. Read-only. Exit 0 ok, 10 warn,
    /// 11 fail, 12 incomplete (something could not be observed; sudo shows more), 2 invalid configuration
    Doctor {
        /// JSON (schema qaspa.doctor.v1) even on a terminal; without a terminal JSON is the default
        #[arg(long)]
        json: bool,
    },
    /// Start, stop or restart the configured unit under the operation lock
    Act {
        action: UnitAction,
        /// The owned unit: the node, or the Bridge set up with `bridge setup`
        #[arg(long, value_enum, default_value = "node")]
        service: Service,
        #[command(flatten)]
        op: OpArgs,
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
        #[arg(long, value_enum, default_value = "node")]
        service: Service,
    },
    /// The node+Bridge role: own the existing stratum-bridge as a second unit of this installation
    Bridge {
        #[command(subcommand)]
        command: BridgeCmd,
    },
    /// The finite node settings table: show saved and effective values, or apply a change
    Config {
        #[command(subcommand)]
        command: ConfigCmd,
    },
    /// Update the installed instance to another verified node-role artifact (data and settings kept)
    Update {
        #[command(flatten)]
        to: UpdateArgs,
        #[command(flatten)]
        op: OpArgs,
    },
    /// Internal: the node unit's ExecCondition. Read-only; exit 0 lets systemd start the unit, exit 3 skips the start
    #[command(hide = true)]
    ActivationCheck {
        /// The node-bin directory the starting unit runs
        #[arg(long)]
        node_bin: PathBuf,
    },
    /// Install the node role from a verified extraction of the sealed node-role artifact
    Install {
        /// Directory produced by verify-node-role.sh (read-only, verified)
        #[arg(long)]
        from: PathBuf,
        /// SHA-256 of the artifact's artifact-inputs.sha256, obtained out of band
        #[arg(long)]
        expect_seal: String,
        /// The qualified source commit, obtained out of band
        #[arg(long)]
        expect_commit: String,
        #[arg(long)]
        op_id: Option<String>,
    },
}

#[derive(clap::Args, Clone)]
struct UpdateArgs {
    /// The sealed node-role tar of B; verified by the installed artifact's own verifier before use
    #[arg(long)]
    artifact: PathBuf,
    /// SHA-256 of B's artifact-inputs.sha256, obtained out of band
    #[arg(long)]
    expect_seal: String,
    /// B's qualified source commit, obtained out of band
    #[arg(long)]
    expect_commit: String,
}

#[derive(clap::Args, Clone)]
struct OpArgs {
    /// Logical operation ID; repeating it returns the original result instead of acting again
    #[arg(long)]
    op_id: Option<String>,
    /// Reserve the operation, then run it in a transient systemd unit that survives a closed browser or console
    #[arg(long)]
    detach: bool,
    /// Internal: this process is the dispatched worker of a reserved operation
    #[arg(long, hide = true)]
    worker: bool,
}

#[derive(Subcommand)]
enum ConfigCmd {
    /// Saved (requested) and effective (running) values of every field, with the file revision
    Show {
        #[arg(long, value_enum, default_value = "node")]
        service: Service,
    },
    /// Validate and save editable settings; with --restart also restart a running unit to apply them
    Set {
        /// KEY=VALUE pairs of editable fields (see `config show`)
        #[arg(required = true)]
        values: Vec<String>,
        /// The revision the change was based on; a different current revision is a conflict
        #[arg(long)]
        base_revision: String,
        /// Restart the unit if it is running (a stopped unit is never started)
        #[arg(long)]
        restart: bool,
        #[arg(long, value_enum, default_value = "node")]
        service: Service,
        #[command(flatten)]
        op: OpArgs,
    },
}

#[derive(Subcommand)]
enum BridgeCmd {
    /// Render the owned Bridge unit from the installed artifact, write default settings if none, enable it at boot
    /// (never starts it; use `act start --service bridge`)
    Setup {
        #[command(flatten)]
        op: OpArgs,
    },
}

/// The owned unit an action, a settings view or a journal refers to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Service {
    Node,
    Bridge,
}

impl Service {
    fn unit(self, config: &Config) -> String {
        match self {
            Service::Node => config.unit.clone(),
            Service::Bridge => bridge::UNIT.into(),
        }
    }

    /// Operation parameters: node requests keep their v1 shape, Bridge requests name the service.
    fn params(self, mut params: Value) -> Value {
        if self == Service::Bridge {
            params["service"] = "bridge".into();
        }
        params
    }

    fn worker_args(self) -> Vec<String> {
        if self == Service::Bridge { vec!["--service".into(), "bridge".into()] } else { vec![] }
    }

    fn settings_path(self) -> PathBuf {
        match self {
            Service::Node => PathBuf::from(settings::NODE_ENV),
            Service::Bridge => PathBuf::from(bridge::SETTINGS_FILE),
        }
    }

    fn previous_path(self) -> PathBuf {
        let path = self.settings_path();
        match self {
            Service::Node => path.with_extension("env.prev"),
            Service::Bridge => path.with_extension("yaml.prev"),
        }
    }

    fn parse_changes(self, values: &[String]) -> Result<BTreeMap<&'static str, String>, (u8, &'static str, String)> {
        match self {
            Service::Node => settings::parse_changes(values),
            Service::Bridge => bridge::parse_changes(values),
        }
    }

    fn parse(self, config: &Config, text: &str) -> Result<settings::Saved, String> {
        match self {
            Service::Node => settings::parse(text),
            Service::Bridge => bridge::parse(text, &bridge::fixed(config)?),
        }
    }

    fn render(self, config: &Config, saved: &settings::Saved) -> Result<String, String> {
        match self {
            Service::Node => Ok(settings::render(saved)),
            Service::Bridge => Ok(bridge::render(saved, &bridge::fixed(config)?)),
        }
    }

    fn view(self, config: &Config, service: &Value) -> Value {
        match self {
            Service::Node => settings::view(&self.settings_path(), &config.profile, &config.appdir, &config.unit, service),
            Service::Bridge => bridge::view(config, service),
        }
    }

    /// What a start must observe besides the unit: the node's identity, or the Bridge's own stats endpoint (its web
    /// listener starts only after the Bridge connected to the node and verified the expected identity).
    fn readiness(self) -> &'static str {
        match self {
            Service::Node => "node RPC identity",
            Service::Bridge => "Bridge /api/stats (connected to the node with the expected identity)",
        }
    }

    /// Node actions and settings act only on this package's installation; Bridge ones only on the Bridge it set up.
    fn owned(self, config: &Config) -> Result<(), String> {
        match self {
            Service::Node => install::node_owned(config),
            Service::Bridge => bridge::owned(config),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum UnitAction {
    Start,
    Stop,
    Restart,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Action {
    Start,
    Stop,
    Restart,
    Config,
    Install,
    Update,
    #[serde(rename = "bridge_setup")]
    BridgeSetup,
}

impl Action {
    fn verb(self) -> &'static str {
        match self {
            Action::Start => "start",
            Action::Stop => "stop",
            Action::Restart => "restart",
            Action::Config => "config",
            Action::Install => "install",
            Action::Update => "update",
            Action::BridgeSetup => "bridge_setup",
        }
    }
}

impl From<UnitAction> for Action {
    fn from(a: UnitAction) -> Self {
        match a {
            UnitAction::Start => Action::Start,
            UnitAction::Stop => Action::Stop,
            UnitAction::Restart => Action::Restart,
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
    /// The validated request; reusing the ID with other parameters is a conflict
    #[serde(default)]
    params: Value,
    /// What the operation is bound to: instance, profile, unit, settings revision and installed artifact
    #[serde(default)]
    target: Value,
    instance: String,
    unit: String,
    /// pending | final | uncertain
    state: String,
    /// succeeded | failed | refused | conflict, once final
    outcome: Option<String>,
    message: String,
    requested_at: String,
    updated_at: String,
    boot_id: String,
    /// Reserved by `--detach` and not yet taken over by its worker unit
    #[serde(default)]
    submitted: bool,
    #[serde(default)]
    worker_unit: Option<String>,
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

/// The staging file `write_atomic` writes before its rename.
fn atomic_tmp(path: &Path) -> PathBuf {
    path.with_extension(format!("{}.tmp", path.extension().and_then(|e| e.to_str()).unwrap_or("new")))
}

/// Atomic replace with fsync: a reader sees the old or the new file, never a partial one.
fn write_atomic(path: &Path, bytes: &[u8], mode: u32) -> std::io::Result<()> {
    let tmp = atomic_tmp(path);
    let mut file = File::create(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    fs::set_permissions(&tmp, fs::Permissions::from_mode(mode))?;
    fs::rename(&tmp, path)?;
    if let Some(dir) = path.parent() {
        File::open(dir)?.sync_all()?;
    }
    Ok(())
}

fn save_store(paths: &Paths, store: &mut Store) -> Result<(), String> {
    store.schema = "qaspa.operator.operations.v1".into();
    store.recent.truncate(RETAINED_OPERATIONS);
    let bytes = serde_json::to_string_pretty(store).expect("serializable store");
    write_atomic(&paths.store, bytes.as_bytes(), 0o644)
        .map_err(|e| format!("cannot record operation result in {}: {e}", paths.store.display()))
}

/// The host lock's mode: root only. `flock` grants an exclusive lock on a read-only descriptor, so any account that can
/// open the file could hold the lock and refuse every root mutation (review of the readable host lock, CWE-732).
const LOCK_MODE: u32 = 0o600;

/// Exclusive host lock for mutations. `None` means another Qaspa operation holds it. The file is created root-only and
/// an existing one from an earlier helper is narrowed to that mode before the lock is taken. A descriptor another
/// account opened before the narrowing stays usable until it is closed (at the latest at the next boot).
fn try_lock(paths: &Paths) -> Result<Option<File>, String> {
    let file =
        OpenOptions::new().create(true).truncate(false).write(true).mode(LOCK_MODE).open(&paths.lock).map_err(|e| e.to_string())?;
    let mode = file.metadata().map_err(|e| e.to_string())?.permissions().mode() & 0o7777;
    if mode != LOCK_MODE {
        file.set_permissions(fs::Permissions::from_mode(LOCK_MODE)).map_err(|e| format!("{}: {e}", paths.lock.display()))?;
    }
    // SAFETY: flock on a descriptor we own.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 { Ok(Some(file)) } else { Ok(None) }
}

async fn lock_waiting(paths: &Paths, wait: Duration) -> Result<Option<File>, String> {
    let started = std::time::Instant::now();
    loop {
        match try_lock(paths)? {
            Some(lock) => return Ok(Some(lock)),
            None if started.elapsed() >= wait => return Ok(None),
            None => tokio::time::sleep(Duration::from_millis(200)).await,
        }
    }
}

/// Whether an operation worker currently holds the lock. `Some(false)` also when the lock file does not exist yet (no
/// operation ever took it); `None` when it cannot be observed, as for an account that cannot open the root-only file
/// (`LOCK_MODE`): that is no evidence either way.
fn worker_active(paths: &Paths) -> Option<bool> {
    let file = match File::open(&paths.lock) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Some(false),
        Err(_) => return None,
    };
    // SAFETY: flock on a descriptor we own; dropped (and released) at return.
    Some(unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_SH | libc::LOCK_NB) } != 0)
}

fn worker_unit_alive(unit: &str) -> bool {
    observed_alive(observe::unit_properties(unit))
}

/// A failed `systemctl show` is no evidence that a dispatched worker is gone (review 4911462596): the reservation is
/// kept, and keeps blocking other mutations, until an observation confirms the unit inactive with no queued job.
fn observed_alive(props: Result<BTreeMap<String, String>, String>) -> bool {
    props.map_or(true, |p| reservation_alive(&p))
}

/// A dispatched worker is alive while its unit runs or still has its start job queued (`systemd-run --no-block`
/// returns with the job queued and the unit possibly still inactive).
fn reservation_alive(p: &BTreeMap<String, String>) -> bool {
    let queued = p.get("Job").is_some_and(|j| !j.is_empty() && j != "0");
    queued || matches!(p.get("ActiveState").map(String::as_str), Some("active" | "activating" | "reloading"))
}

/// A pending record whose worker is gone (or from an earlier boot) is uncertain: the unit's actual
/// state, not the record, is then the authority. A submitted reservation stays pending while its worker unit lives,
/// and also while the host lock is held: between persisting the reservation and `systemd-run` returning, the
/// dispatcher holds the lock and the worker unit does not exist yet (review 4900754865). Only a free lock with no
/// live worker unit means the reservation was lost; a genuine dispatch failure is closed by the dispatcher itself. A
/// lock state that cannot be observed (`None`, an unprivileged view of the root-only lock) is no evidence of loss for a
/// reservation; an operation its dispatched worker has taken is then judged by that worker unit.
fn reconcile(store: &mut Store, worker_active: Option<bool>, boot: &str, unit_alive: impl Fn(&str) -> bool) -> bool {
    let mut changed = false;
    for op in store.recent.iter_mut().filter(|op| op.state == "pending") {
        let gone = if op.boot_id != boot {
            true
        } else if op.submitted {
            worker_active == Some(false) && !op.worker_unit.as_deref().is_some_and(&unit_alive)
        } else {
            match worker_active {
                Some(active) => !active,
                // An unprivileged view cannot see the root-only lock. A dispatched operation its worker has taken runs
                // inside that worker unit, which anyone can observe: the unit observed ended is the same evidence.
                None => op.worker_unit.as_deref().is_some_and(|unit| !unit_alive(unit)),
            }
        };
        if gone {
            op.state = "uncertain".into();
            op.message = if op.submitted {
                "the submitted worker ended or never started before taking the operation; re-observe the unit state".into()
            } else {
                "the operation worker ended before recording a final result; re-observe the unit state".into()
            };
            op.updated_at = timestamp(now_ms());
            changed = true;
        }
    }
    changed
}

/// Whether the store already holds this operation ID (read without the lock; `begin` decides under it).
fn op_retained(config: &Config, id: &str) -> bool {
    load_store(&Paths::new(config)).is_ok_and(|s| s.recent.iter().any(|o| o.id == id))
}

fn valid_op_id(id: &str) -> bool {
    (8..=64).contains(&id.len()) && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

fn exit_for(op: &Operation) -> u8 {
    match (op.state.as_str(), op.outcome.as_deref()) {
        ("final", Some("succeeded")) | ("pending", _) => 0,
        ("final", Some("refused")) => 3,
        ("final", Some("conflict")) => 4,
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

fn node_env(_config: &Config) -> PathBuf {
    PathBuf::from(settings::NODE_ENV)
}

fn current_revision(config: &Config) -> Value {
    settings::sha256_file(&node_env(config)).map(Value::from).unwrap_or(Value::Null)
}

fn target(config: &Config) -> Value {
    let artifact = install::read_record(&config.state_dir).ok().map(|r| r["artifact"]["commit"].clone()).unwrap_or(Value::Null);
    json!({
        "instance": config.instance,
        "profile": config.profile,
        "unit": config.unit,
        "appdir": config.appdir,
        "config_revision": current_revision(config),
        "bridge_config_revision": settings::sha256_file(Path::new(bridge::SETTINGS_FILE)).map(Value::from).unwrap_or(Value::Null),
        "artifact_commit": artifact,
    })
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

async fn wait_bridge() -> Option<u64> {
    let started = std::time::Instant::now();
    while started.elapsed() < RPC_READY_WAIT {
        if bridge::stats()["status"] == "ok" {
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

async fn systemctl(action: UnitAction, unit: &str) -> Result<(), ActionError> {
    let verb = Action::from(action).verb();
    // Restart uses try-restart, so systemd itself refuses to start an inactive unit: a stop by another client between
    // the precondition and this call leaves the unit stopped and the restart unverified, never started (review
    // 6323590102).
    let systemd_verb = if action == UnitAction::Restart { "try-restart" } else { verb };
    let mut command = tokio::process::Command::new("systemctl");
    command.args(["--job-mode=fail", systemd_verb, unit]).kill_on_drop(true);
    match tokio::time::timeout(ACTION_TIMEOUT, command.output()).await {
        Err(_) => Err(ActionError::Uncertain(format!(
            "systemctl {verb} did not finish within {}s; re-observe the unit and its pending job",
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
fn precondition(action: UnitAction, before: &Value) -> Option<(&'static str, &'static str)> {
    let state = before["state"].as_str().unwrap_or("unknown");
    match (action, state) {
        (_, "not_installed") => Some(("refused", "the unit is not installed")),
        _ if !settled_unit(before) => {
            Some(("refused", "unit state is unavailable or a systemd job is in progress; re-observe before acting"))
        }
        (UnitAction::Restart, s) if s != "running" => {
            Some(("refused", "the unit is not running; restart would start it, use start explicitly"))
        }
        (UnitAction::Start, "running") => Some(("succeeded", "already running; nothing changed")),
        (UnitAction::Stop, "stopped") | (UnitAction::Stop, "fault") => Some(("succeeded", "already stopped; nothing changed")),
        _ => None,
    }
}

fn verified(action: UnitAction, before: &Value, after: &Value) -> bool {
    let active = after["active_state"] == "active";
    match action {
        UnitAction::Start => active,
        UnitAction::Restart => active && after["invocation_id"] != before["invocation_id"],
        UnitAction::Stop => matches!(after["active_state"].as_str(), Some("inactive" | "failed")),
    }
}

/// Start and restart succeed only when the same new invocation is still active and settled after the readiness wait.
/// A unit that crashed or was replaced is failed; an unsettled unit is uncertain. RPC identity stays separate: when it
/// was not verified the lifecycle outcome is unchanged and the message and `rpc_ready_after_ms: null` say so.
fn started_outcome(
    after: &Value,
    later: &Value,
    rpc_ready_after_ms: Option<u64>,
    what: &str,
) -> (&'static str, Option<&'static str>, String) {
    if !settled_unit(later) {
        let message = format!(
            "the unit is not settled after the readiness wait: {} ({}), job {}; re-observe the unit and its journal",
            later["active_state"], later["sub_state"], later["job_active"]
        );
        return ("uncertain", None, message);
    }
    if later["active_state"] != "active" || later["invocation_id"] != after["invocation_id"] {
        let message = format!(
            "the unit did not stay running: now {} ({}), invocation {} -> {} (see status and journal)",
            later["active_state"], later["sub_state"], after["invocation_id"], later["invocation_id"]
        );
        return ("final", Some("failed"), message);
    }
    match rpc_ready_after_ms {
        // Lifecycle success is separate from RPC identity/sync (review 4899802632): an unverified identity is reported
        // in the message and in `rpc_ready_after_ms: null`, never turned into a lifecycle failure.
        None => (
            "final",
            Some("succeeded"),
            format!("unit running with a new invocation; expected {what} was not verified within 60s (see status and journal)"),
        ),
        Some(ms) => ("final", Some("succeeded"), format!("unit running with a new invocation; {what} verified after {ms} ms")),
    }
}

/// An operation that holds the host lock and is not yet final.
struct Running {
    _lock: File,
    paths: Paths,
    store: Store,
    op: Operation,
}

impl Running {
    /// Make the pending record durable before the first change to the host.
    fn persist(&mut self) -> Result<(), String> {
        self.op.state = "pending".into();
        self.op.updated_at = timestamp(now_ms());
        self.store.recent.retain(|o| o.id != self.op.id);
        self.store.recent.insert(0, self.op.clone());
        save_store(&self.paths, &mut self.store)
    }

    fn finish(mut self, state: &str, outcome: Option<&str>, message: impl Into<String>) -> (Value, u8) {
        self.op.state = state.into();
        self.op.outcome = outcome.map(str::to_owned);
        self.op.message = message.into();
        self.op.updated_at = timestamp(now_ms());
        self.op.submitted = false;
        self.store.recent.retain(|o| o.id != self.op.id);
        self.store.recent.insert(0, self.op.clone());
        if let Err(e) = save_store(&self.paths, &mut self.store) {
            // The host may have changed but the result could not be recorded: say so explicitly.
            return (response("uncertain", e, json!({ "operation": self.op })), 5);
        }
        let code = exit_for(&self.op);
        (response("recorded", self.op.message.clone(), json!({ "operation": self.op })), code)
    }
}

enum Begin {
    Run(Box<Running>),
    Done(Value, u8),
}

/// The unit a new operation records from the start, with its `before` snapshot (review 4911462610): the service the
/// request selects, so a detached Bridge reservation, a failed dispatch and a Bridge settings save without restart
/// never carry the node's unit and state.
fn op_unit(config: &Config, params: &Value) -> String {
    if params["service"] == "bridge" { bridge::UNIT.to_owned() } else { config.unit.clone() }
}

/// Take the host lock and resolve the logical operation ID: a retained ID returns its original
/// result (or a conflict for other parameters) and never acts again; a reservation is taken over
/// only by its own dispatched worker.
async fn begin(config: &Config, action: Action, params: Value, op: &OpArgs) -> Begin {
    if op.worker {
        // Test-only: a dispatched worker that has started but not yet taken its reservation (still `submitted`).
        install::fault("worker-started");
    }
    let paths = Paths::new(config);
    if let Some(id) = &op.op_id
        && !valid_op_id(id)
    {
        return Begin::Done(response("invalid", "op-id must be 8-64 characters of [A-Za-z0-9-]", json!({})), 2);
    }
    if let Err(e) = fs::create_dir_all(&config.state_dir) {
        return Begin::Done(response("failed", format!("state directory: {e}"), json!({})), 1);
    }
    let wait = if op.worker { WORKER_LOCK_WAIT } else { Duration::ZERO };
    let lock = match lock_waiting(&paths, wait).await {
        Ok(Some(lock)) => lock,
        Ok(None) => {
            let current = load_store(&paths).ok().and_then(|s| s.recent.into_iter().find(|op| op.state == "pending"));
            return Begin::Done(response("conflict", "another Qaspa operation is running", json!({ "active_operation": current })), 4);
        }
        Err(e) => return Begin::Done(response("failed", format!("operation lock: {e}"), json!({})), 1),
    };
    let mut store = match load_store(&paths) {
        Ok(store) => store,
        Err(e) => return Begin::Done(response("failed", e, json!({})), 1),
    };
    // We hold the lock, so a pending record that is not a live reservation has no worker.
    reconcile(&mut store, Some(false), &boot_id(), worker_unit_alive);
    let mut taken = None;
    if let Some(id) = &op.op_id
        && let Some(existing) = store.recent.iter().find(|o| &o.id == id)
    {
        if existing.action != action || existing.params != params {
            let message = "operation id already used for a different action or parameters";
            return Begin::Done(response("conflict", message, json!({ "operation": existing })), 4);
        }
        if !(op.worker && existing.submitted && existing.state == "pending") {
            let code = exit_for(existing);
            return Begin::Done(
                response("existing", "operation already recorded; not executed again", json!({ "operation": existing })),
                code,
            );
        }
        taken = Some(existing.clone());
    }
    if let Some(other) = store.recent.iter().find(|o| o.state == "pending" && Some(&o.id) != op.op_id.as_ref()) {
        let message = "another Qaspa operation was submitted and has not finished";
        return Begin::Done(response("conflict", message, json!({ "active_operation": other })), 4);
    }
    let now = timestamp(now_ms());
    let unit = op_unit(config, &params);
    let op = match taken {
        Some(mut reserved) => {
            reserved.submitted = false;
            reserved.message = "running".into();
            reserved.target = target(config);
            reserved
        }
        None => Operation {
            id: op.op_id.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            action,
            params,
            target: target(config),
            instance: config.instance.clone(),
            before: unit_snapshot(&unit),
            unit,
            state: "pending".into(),
            outcome: None,
            message: "running".into(),
            requested_at: now.clone(),
            updated_at: now,
            boot_id: boot_id(),
            submitted: false,
            worker_unit: None,
            after: Value::Null,
            rpc_ready_after_ms: None,
        },
    };
    Begin::Run(Box::new(Running { _lock: lock, paths, store, op }))
}

/// Run one unit transition on a locked operation and verify it against the observed unit.
/// Returns (state, outcome, message); the caller records it.
async fn transition(
    config: &Config,
    run: &mut Running,
    action: UnitAction,
    svc: Service,
) -> (&'static str, Option<&'static str>, String) {
    let unit = svc.unit(config);
    let before = unit_snapshot(&unit);
    run.op.before = before.clone();
    if let Some((outcome, message)) = precondition(action, &before) {
        run.op.after = before;
        return ("final", Some(outcome), message.into());
    }
    if let Err(e) = run.persist() {
        return ("final", Some("failed"), e);
    }
    // Test-only: the operation taken and recorded as running under the host lock, before its systemctl call.
    install::fault("op-running");
    let result = systemctl(action, &unit).await;
    let after = unit_snapshot(&unit);
    let verb = Action::from(action).verb();
    // The receipt's `after` is the snapshot the outcome was decided on (review 4911462617), never a later one.
    let mut decided = after.clone();
    let outcome = match result {
        Err(ActionError::Uncertain(e)) => ("uncertain", None, e),
        Err(ActionError::Failed(e)) if !settled_unit(&after) => {
            ("uncertain", None, format!("{e}; re-observe the unit and its pending job"))
        }
        Err(ActionError::Failed(e)) => ("final", Some("failed"), e),
        Ok(()) if !settled_unit(&after) => {
            ("uncertain", None, "systemctl returned, but unit state is unavailable or a systemd job is in progress".into())
        }
        Ok(()) if !verified(action, &before, &after) => {
            ("final", Some("failed"), format!("systemctl {verb} returned, but the unit is {}", after["state"]))
        }
        Ok(()) if action == UnitAction::Stop => ("final", Some("succeeded"), "unit stopped".into()),
        Ok(()) => {
            run.op.rpc_ready_after_ms = match svc {
                Service::Node => wait_rpc(config).await,
                Service::Bridge => wait_bridge().await,
            };
            decided = unit_snapshot(&unit);
            started_outcome(&after, &decided, run.op.rpc_ready_after_ms, svc.readiness())
        }
    };
    run.op.after = decided;
    outcome
}

async fn act(config: &Config, action: UnitAction, svc: Service, op: &OpArgs) -> (Value, u8) {
    let mut run = match begin(config, action.into(), svc.params(json!({})), op).await {
        Begin::Done(value, code) => return (value, code),
        Begin::Run(run) => run,
    };
    run.op.unit = svc.unit(config);
    // Reviews 4915053575, 4915559692: a start or restart never runs an artifact that a recorded install or update has
    // not verified (the record, before anything else), nor, on an owned installation, a unit whose next start disagrees
    // with the recorded artifact; a start that would only keep a running process also needs that process to be the
    // recorded artifact's. A stop stays available. All under the lock.
    let verb = Action::from(action).verb();
    let gated = svc == Service::Node && matches!(action, UnitAction::Start | UnitAction::Restart);
    let settled = if gated { install::node_transition_settled(config, verb) } else { Ok(()) };
    let checked = settled
        .and_then(|_| svc.owned(config))
        .and_then(|_| if gated { install::node_artifact_settled(config, verb, action == UnitAction::Start) } else { Ok(()) });
    if let Err(e) = checked {
        run.op.before = unit_snapshot(&run.op.unit);
        return run.finish("final", Some("refused"), e);
    }
    let (state, outcome, message) = transition(config, &mut run, action, svc).await;
    run.finish(state, outcome, message)
}

fn config_params(svc: Service, changes: &BTreeMap<&'static str, String>, base_revision: &str, restart: bool) -> Value {
    svc.params(json!({ "set": changes, "base_revision": base_revision, "restart": restart }))
}

async fn config_set(config: &Config, svc: Service, values: &[String], base_revision: &str, restart: bool, op: &OpArgs) -> (Value, u8) {
    let changes = match svc.parse_changes(values) {
        Ok(changes) => changes,
        Err((code, kind, message)) => return (response(kind, message, json!({})), code),
    };
    let params = config_params(svc, &changes, base_revision, restart);
    let mut run = match begin(config, Action::Config, params, op).await {
        Begin::Done(value, code) => return (value, code),
        Begin::Run(run) => run,
    };
    run.op.unit = svc.unit(config);
    // Reviews 4915053575, 4915559692: node settings are not saved (or applied by a restart) across an unresolved
    // artifact transition or for a unit whose next start is not the recorded artifact; `--restart` can answer without
    // replacing the process, so it also needs the running process to be the recorded artifact's.
    let what = if restart { "a settings change with --restart" } else { "a settings change" };
    let node = svc == Service::Node;
    let settled = if node { install::node_transition_settled(config, what) } else { Ok(()) };
    let checked = settled
        .and_then(|_| svc.owned(config))
        .and_then(|_| if node { install::node_artifact_settled(config, what, restart) } else { Ok(()) });
    if let Err(e) = checked {
        return run.finish("final", Some("refused"), e);
    }
    let path = svc.settings_path();
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) => return run.finish("final", Some("refused"), format!("{}: {e}", path.display())),
    };
    let current = settings::revision(&bytes);
    if current != base_revision {
        // Recorded as a conflict that changed nothing; apply again with a new ID and the current revision.
        let message =
            format!("stale config: the current revision is {current}, not the base revision {base_revision}; nothing changed");
        return run.finish("final", Some("conflict"), message);
    }
    let saved = match svc.parse(config, &String::from_utf8_lossy(&bytes)) {
        Ok(saved) => saved,
        Err(e) => return run.finish("final", Some("refused"), format!("the saved settings file is invalid ({e}); nothing changed")),
    };
    let mut next: BTreeMap<&'static str, String> = saved.clone();
    next.extend(changes);
    let unchanged = next == saved;
    if unchanged && !restart {
        return run.finish("final", Some("succeeded"), "no change; the saved settings already have these values");
    }
    let prev = svc.previous_path();
    // Values already saved skip the write, not the restart decision (review 6323590102): `--restart` still applies them
    // when the running unit does not use them yet, e.g. after an earlier save without restart or a failed restart.
    let revision = if unchanged {
        current.clone()
    } else {
        if let Err(e) = run.persist() {
            return run.finish("final", Some("failed"), e);
        }
        let text = match svc.render(config, &next) {
            Ok(text) => text,
            Err(e) => return run.finish("final", Some("refused"), format!("{e}; nothing changed")),
        };
        if let Err(e) = write_atomic(&prev, &bytes, 0o644).and_then(|_| write_atomic(&path, text.as_bytes(), 0o644)) {
            let still = settings::sha256_file(&path).ok();
            let message = format!("could not save settings: {e}; current revision {}", still.as_deref().unwrap_or("unavailable"));
            return if still.as_deref() == Some(current.as_str()) {
                run.finish("final", Some("failed"), message)
            } else {
                run.finish("uncertain", None, message)
            };
        }
        install::fault("settings-saved");
        settings::revision(text.as_bytes())
    };
    let key = if svc == Service::Bridge { "bridge_config_revision" } else { "config_revision" };
    run.op.target[key] = revision.clone().into();
    let unit_now = unit_snapshot(&svc.unit(config));
    let state = unit_now["state"].as_str().unwrap_or("unknown").to_owned();
    if !restart {
        return run.finish("final", Some("succeeded"), format!("saved revision {revision}; restart required to apply (unit {state})"));
    }
    let active = state == "running" && svc.view(config, &unit_now)["restart_required"] == false;
    if unchanged && (active || matches!(state.as_str(), "stopped" | "fault")) {
        return run.finish(
            "final",
            Some("succeeded"),
            format!("no change; revision {revision} is already saved and the unit is {state}"),
        );
    }
    match state.as_str() {
        "running" => {}
        // Only a positively observed stopped unit keeps the settings for its next start (review 6323590102).
        "stopped" | "fault" => {
            let message = format!("saved revision {revision}; the unit is {state} and keeps the new settings for its next start");
            return run.finish("final", Some("succeeded"), message);
        }
        _ => {
            let message = format!(
                "saved revision {revision}, but the unit state is {state} (unobserved or changing), so the requested restart \
                 was not attempted; re-observe the unit and restart it explicitly"
            );
            return run.finish("uncertain", None, message);
        }
    }
    let (state, outcome, message) = transition(config, &mut run, UnitAction::Restart, svc).await;
    if outcome != Some("succeeded") {
        let message =
            format!("saved revision {revision} but restart did not succeed: {message}; previous settings in {}", prev.display());
        return run.finish(state, outcome, message);
    }
    let view = svc.view(config, &unit_snapshot(&svc.unit(config)));
    if view["restart_required"] != false {
        let message = format!("saved revision {revision} and restarted, but the running settings differ ({})", view["effective"]);
        return run.finish("final", Some("failed"), message);
    }
    run.finish("final", Some("succeeded"), format!("saved revision {revision} and {message}"))
}

/// Detached settings change (review 4907258751): the operation ID is resolved under the lock first, exactly as the
/// direct `config set`, so a retry of a recorded ID with the same parameters returns its original receipt even after
/// that change moved the revision. A new operation's base revision is checked by its worker under the lock, where a
/// stale one is a recorded conflict that changes nothing.
async fn config_detach(
    cli: &Cli,
    config: &Config,
    svc: Service,
    values: &[String],
    base_revision: &str,
    restart: bool,
    op: &OpArgs,
) -> (Value, u8) {
    let changes = match svc.parse_changes(values) {
        Ok(changes) => changes,
        Err((code, kind, message)) => return (response(kind, message, json!({})), code),
    };
    let params = config_params(svc, &changes, base_revision, restart);
    let mut args = vec!["config".into(), "set".into()];
    args.extend(values.iter().cloned());
    args.extend(["--base-revision".into(), base_revision.to_owned()]);
    if restart {
        args.push("--restart".into());
    }
    args.extend(svc.worker_args());
    detach(cli, config, Action::Config, params, op, args).await
}

/// `systemd-run` flags for a dispatched worker. --same-dir: the worker resolves a relative --config or --artifact like
/// the caller did (review 6323590102). --expand-environment=no (systemd 254+, Ubuntu 24.04 has 255): the worker gets
/// its arguments verbatim, so a path or value containing `${...}` or `$VAR` still matches the reserved parameters
/// (review 4911462627).
const DISPATCH_FLAGS: [&str; 6] =
    ["--collect", "--quiet", "--no-block", "--same-dir", "--expand-environment=no", "--description=Qaspa operator action"];

/// Reserve the operation under the lock, then run the same request in a transient systemd unit.
/// The reservation makes the ID durable before dispatch: a lookup never reports it unknown.
async fn detach(cli: &Cli, config: &Config, action: Action, params: Value, op: &OpArgs, worker_args: Vec<String>) -> (Value, u8) {
    let paths = Paths::new(config);
    let id = op.op_id.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let worker_unit = format!("qaspa-operator-op-{id}.service");
    let reserve = OpArgs { op_id: Some(id.clone()), detach: false, worker: false };
    let mut run = match begin(config, action, params, &reserve).await {
        Begin::Done(value, code) => return (value, code),
        Begin::Run(run) => run,
    };
    run.op.submitted = true;
    run.op.message = "submitted".into();
    run.op.worker_unit = Some(worker_unit.clone());
    if let Err(e) = run.persist() {
        return (response("failed", e, json!({})), 1);
    }
    // The lock is held until systemd-run has returned: by then the worker unit exists with its start job queued, so
    // no other operation can find the reservation without a live worker and mark it uncertain in between.
    let Running { _lock, paths: _, store: _, op: reserved } = *run;
    let exe = std::env::current_exe().map_err(|e| e.to_string());
    let dispatched = match exe {
        Err(e) => Err(e),
        Ok(exe) => tokio::process::Command::new("systemd-run")
            .arg(format!("--unit={worker_unit}"))
            .args(DISPATCH_FLAGS)
            .args(worker_fault_env(std::env::var("QASPA_OPERATOR_FAULT").ok().as_deref()))
            .arg(exe)
            .arg("--config")
            .arg(&cli.config)
            .args(&worker_args)
            .args(["--op-id", &id, "--worker"])
            .output()
            .await
            .map_err(|e| e.to_string())
            .and_then(|out| if out.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&out.stderr).trim().to_owned()) }),
    };
    if let Err(e) = dispatched {
        // Nothing ran: close the reservation as failed; we still hold the lock.
        if let Ok(mut current) = load_store(&paths)
            && close_failed_dispatch(&mut current, &id, &e)
        {
            let _ = save_store(&paths, &mut current);
        }
        drop(_lock);
        return (response("failed", e, json!({ "operation_id": id })), 1);
    }
    drop(_lock);
    for _ in 0..50 {
        if let Some(op) = load_store(&paths).ok().and_then(|s| s.recent.into_iter().find(|o| o.id == id))
            && !op.submitted
        {
            return polled_receipt(op);
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    (response("submitted", "reserved and dispatched; inspect with `op --id`", json!({ "operation": reserved })), 0)
}

/// The receipt `--detach` found after its worker took the reservation, with the exit code that receipt has everywhere
/// else (review 4911462691): 0 while pending or succeeded, 4 for a conflict, and so on, as `op --id` returns it.
fn polled_receipt(op: Operation) -> (Value, u8) {
    let code = exit_for(&op);
    (response("submitted", "operation recorded", json!({ "operation": op })), code)
}

/// Test-only: the fault hook's variable reaches the dispatched worker (systemd-run starts it with the manager's
/// environment, not the caller's); nothing is passed when it is unset.
fn worker_fault_env(fault: Option<&str>) -> Vec<String> {
    fault.map(|v| vec![format!("--setenv=QASPA_OPERATOR_FAULT={v}")]).unwrap_or_default()
}

/// Closes a submitted reservation whose worker could not be dispatched: an explicit final failure, never `uncertain`.
fn close_failed_dispatch(store: &mut Store, id: &str, error: &str) -> bool {
    let Some(r) = store.recent.iter_mut().find(|o| o.id == id && o.submitted && o.state == "pending") else {
        return false;
    };
    r.state = "final".into();
    r.outcome = Some("failed".into());
    r.submitted = false;
    r.message = format!("the worker could not be dispatched ({error}); nothing was executed");
    r.updated_at = timestamp(now_ms());
    true
}

fn view_store(config: &Config) -> Result<Store, String> {
    let paths = Paths::new(config);
    let mut store = load_store(&paths)?;
    if reconcile(&mut store, worker_active(&paths), &boot_id(), worker_unit_alive)
        && let Ok(fresh) = load_store(&paths)
    {
        prefer_final(&mut store, &fresh);
    }
    Ok(store)
}

/// A worker can publish its final result and release the lock between this lookup's read and its lock probe; the
/// pending copy then looks abandoned. A record found final on a second read wins over that `uncertain` (review
/// 6323590102), and so does an `uncertain` the worker itself saved, with its recovery instructions (review
/// 4911462704); only a record still pending on the second read gets the synthesized `uncertain`.
fn prefer_final(store: &mut Store, fresh: &Store) {
    for op in store.recent.iter_mut().filter(|op| op.state == "uncertain") {
        if let Some(done) = fresh.recent.iter().find(|f| f.id == op.id && matches!(f.state.as_str(), "final" | "uncertain")) {
            *op = done.clone();
        }
    }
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

fn config_view(config: &Config, service: &Value) -> Value {
    Service::Node.view(config, service)
}

async fn status(config: &Config) -> Value {
    status_from(config, &collect::collect(config, tokio::time::Instant::now() + collect::DEADLINE).await)
}

/// `status.v1` from the bounded collector: the same sections as before, a source past the deadline is `unavailable`.
fn status_from(config: &Config, obs: &collect::Observation) -> Value {
    let (chain_id, genesis) = observe::expected_identity(&config.profile).expect("validated profile");
    let observed = obs.observed_ms;
    let service = collect::shown(&obs.service);
    let mut install = collect::shown(&obs.install);
    if install["status"] == "ok" {
        install["running"] = collect::shown(&obs.running);
    }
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
            "expected_identity": { "network_id": "devnet", "pq_chain_id": chain_id.to_string(), "genesis_hash": genesis.to_string(), "pq_payment_version": kaspa_consensus_core::constants::PQ_PAYMENT_CONTRACT_VERSION },
        },
        "config": collect::shown(&obs.config),
        "install": install,
        "service": service,
        "chain": collect::shown(&obs.chain),
        "disk": collect::shown(&obs.disk),
        "operation": collect::shown(&obs.operation),
        "bridge": collect::shown(&obs.bridge),
    })
}

fn is_root() -> bool {
    // SAFETY: geteuid has no preconditions.
    unsafe { libc::geteuid() == 0 }
}

fn refused_not_root() -> (Value, u8) {
    (response("refused", "administrative access is required (Cockpit administrative access or sudo)", json!({})), 3)
}

/// The node unit's `ExecCondition=` (reviews 6329495519, 4915559692, 4917516718; see `install::activation_allowed`):
/// runs as the service user, reads only the configuration and the installation record, and takes no lock. Exit 0 lets
/// the start proceed only when both are readable and valid and the record admits this node-bin. Everything else
/// refuses with exit 3, so systemd skips the start (no failure, no automatic restart): a record that does not admit
/// this node-bin, and also missing, unreadable or invalid activation metadata, because this unit is only ever rendered
/// by an installation whose record and configuration already exist (the install persists the record, then publishes
/// the configuration and the unit, then enables and starts it). Nothing is recreated, adopted or overwritten here.
fn activation_check(config_path: &Path, node_bin: &Path) -> (Value, u8) {
    let config = match load_config(config_path) {
        Ok(config) => config,
        Err(e) => return (response("refused", activation_metadata_unavailable("operator configuration", &e), json!({})), 3),
    };
    let record = match install::read_record(&config.state_dir) {
        Ok(record) if record.is_object() => record,
        Ok(_) => {
            let e = format!("{}: not a JSON object", install::record_path(&config.state_dir).display());
            return (response("refused", activation_metadata_unavailable("installation record", &e), json!({})), 3);
        }
        Err(e) => return (response("refused", activation_metadata_unavailable("installation record", &e), json!({})), 3),
    };
    match install::activation_allowed(&record, node_bin, &boot_id()).and_then(|_| install::activation_unit_agrees(&config, node_bin)) {
        Ok(()) => (response("allowed", "the recorded installation admits this node-bin", json!({})), 0),
        Err(e) => (response("refused", e, json!({})), 3),
    }
}

/// The activation check's refusal when WHAT (the configuration or the record) is missing, unreadable or invalid.
fn activation_metadata_unavailable(what: &str, e: &str) -> String {
    format!(
        "not started: the {what} cannot be read or is invalid ({e}); this owned unit starts only on a readable, valid \
         installation record and configuration, so the start is skipped (fail closed). Nothing was started, changed, \
         recreated or adopted. Repair: restore the exact file (root-owned, mode 0644, readable by the service user; \
         {DEFAULT_CONFIG} and the record in its state_dir, normally /var/lib/qaspa-operator/instance.json), e.g. its \
         permissions or its bytes from a backup; never recreate the record by hand. Then `sudo qaspa-operator status` \
         shows the recorded stage: resume an unfinished install or update as it says (the same artifact, a new operation \
         ID), or start the node with `sudo qaspa-operator act start`. systemctl stop and journalctl stay available"
    )
}

async fn run(cli: &Cli) -> (Value, u8) {
    if let Cmd::Install { from, expect_seal, expect_commit, op_id } = &cli.command {
        if !is_root() {
            return refused_not_root();
        }
        return install::install(from, expect_seal, expect_commit, op_id.clone()).await;
    }
    if let Cmd::ActivationCheck { node_bin } = &cli.command {
        return activation_check(&cli.config, node_bin);
    }
    let config = match load_config(&cli.config) {
        Ok(config) => config,
        Err(e) => return (response("invalid_config", e, json!({})), 2),
    };
    match &cli.command {
        Cmd::Install { .. } | Cmd::ActivationCheck { .. } | Cmd::Doctor { .. } => unreachable!("handled above"),
        Cmd::Status => (status(&config).await, 0),
        Cmd::Journal { lines, service } => (observe::journal_view(&service.unit(&config), *lines), 0),
        Cmd::Op { id } => operation_view(&config, id.as_deref()),
        Cmd::Config { command: ConfigCmd::Show { service } } => {
            (service.view(&config, &observe::service_view(&service.unit(&config))), 0)
        }
        Cmd::Act { .. } | Cmd::Config { .. } | Cmd::Update { .. } | Cmd::Bridge { .. } if !is_root() => refused_not_root(),
        Cmd::Bridge { command: BridgeCmd::Setup { op } } if op.detach => {
            detach(cli, &config, Action::BridgeSetup, json!({ "service": "bridge" }), op, vec!["bridge".into(), "setup".into()]).await
        }
        Cmd::Bridge { command: BridgeCmd::Setup { op } } => bridge::setup(&config, op).await,
        Cmd::Update { to, .. } if update::valid_inputs(&to.artifact, &to.expect_seal, &to.expect_commit).is_err() => {
            let e = update::valid_inputs(&to.artifact, &to.expect_seal, &to.expect_commit).unwrap_err();
            (response("invalid", e, json!({})), 2)
        }
        Cmd::Update { to, op } if op.detach => {
            let params = update::params(&to.artifact, &to.expect_seal, &to.expect_commit);
            let args = vec![
                "update".into(),
                "--artifact".into(),
                to.artifact.to_string_lossy().into_owned(),
                "--expect-seal".into(),
                to.expect_seal.clone(),
                "--expect-commit".into(),
                to.expect_commit.clone(),
            ];
            detach(cli, &config, Action::Update, params, op, args).await
        }
        Cmd::Update { to, op } => update::update(&config, &to.artifact, &to.expect_seal, &to.expect_commit, op).await,
        Cmd::Act { action, service, op } if op.detach => {
            let mut args = vec!["act".into(), Action::from(*action).verb().into()];
            args.extend(service.worker_args());
            detach(cli, &config, (*action).into(), service.params(json!({})), op, args).await
        }
        Cmd::Act { action, service, op } => act(&config, *action, *service, op).await,
        Cmd::Config { command: ConfigCmd::Set { values, base_revision, restart, service, op } } if op.detach => {
            config_detach(cli, &config, *service, values, base_revision, *restart, op).await
        }
        Cmd::Config { command: ConfigCmd::Set { values, base_revision, restart, service, op } } => {
            config_set(&config, *service, values, base_revision, *restart, op).await
        }
    }
}

/// Prints and exits at once: a source past the deadline may still hold a thread (a stuck read), and the runtime would wait
/// for it on return (doctor plan §2.4).
fn print_and_exit(text: &str, code: u8) -> ! {
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{text}");
    let _ = out.flush();
    std::process::exit(code.into())
}

async fn doctor_command(cli: &Cli, as_json: bool) -> ! {
    let config = match load_config(&cli.config) {
        Ok(config) => config,
        Err(e) => print_and_exit(&response("invalid_config", e, json!({})).to_string(), 2),
    };
    // SAFETY: isatty only inspects the descriptor.
    let terminal = unsafe { libc::isatty(libc::STDOUT_FILENO) } == 1;
    // A panic inside doctor is its own error (exit 1), never a verdict.
    match tokio::spawn(async move { doctor::doctor(&config, as_json || !terminal).await }).await {
        Ok((text, code)) => print_and_exit(&text, code),
        Err(e) => print_and_exit(&json!({ "schema": doctor::SCHEMA, "error": format!("doctor failed: {e}") }).to_string(), 1),
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    if let Cmd::Doctor { json } = cli.command {
        doctor_command(&cli, json).await;
    }
    let (value, code) = run(&cli).await;
    if matches!(cli.command, Cmd::Status) {
        print_and_exit(&value.to_string(), code);
    }
    println!("{value}");
    ExitCode::from(code)
}

#[cfg(test)]
/// Tests run in parallel in one process: a child spawned by another test (systemctl) briefly shares an open host-lock
/// descriptor until its exec, so a request can meet a momentary `conflict` that no operation holds. Retried here.
pub(crate) async fn unlocked<F: std::future::Future<Output = (Value, u8)>>(mut request: impl FnMut() -> F) -> (Value, u8) {
    for _ in 0..50 {
        let result = request().await;
        if result.0["result"] != "conflict" {
            return result;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    request().await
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

    fn op(id: &str, boot: &str) -> Operation {
        Operation {
            id: id.into(),
            action: Action::Restart,
            params: json!({}),
            target: Value::Null,
            instance: "node".into(),
            unit: "qaspa-node.service".into(),
            state: "pending".into(),
            outcome: None,
            message: String::new(),
            requested_at: String::new(),
            updated_at: String::new(),
            boot_id: boot.into(),
            submitted: false,
            worker_unit: None,
            before: Value::Null,
            after: Value::Null,
            rpc_ready_after_ms: None,
        }
    }

    #[test]
    fn shipped_config_is_valid() {
        let c: Config = serde_json::from_str(include_str!("../../config/operator.json")).unwrap();
        assert!(validate_config(&c).is_ok());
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
        assert_eq!(precondition(UnitAction::Restart, &stopped).unwrap().0, "refused");
        assert_eq!(precondition(UnitAction::Stop, &stopped).unwrap().0, "succeeded");
        assert!(precondition(UnitAction::Start, &stopped).is_none());
        let running = json!({ "state": "running", "active_state": "active", "job_active": false });
        assert!(precondition(UnitAction::Restart, &running).is_none());
        assert_eq!(precondition(UnitAction::Start, &running).unwrap().0, "succeeded");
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
            for action in [UnitAction::Start, UnitAction::Stop, UnitAction::Restart] {
                assert_eq!(precondition(action, &snapshot).unwrap().0, "refused", "{snapshot}");
            }
        }
    }

    #[test]
    fn restart_requires_a_new_invocation() {
        let before = json!({ "active_state": "active", "invocation_id": "a" });
        assert!(!verified(UnitAction::Restart, &before, &json!({ "active_state": "active", "invocation_id": "a" })));
        assert!(verified(UnitAction::Restart, &before, &json!({ "active_state": "active", "invocation_id": "b" })));
        assert!(verified(UnitAction::Stop, &before, &json!({ "active_state": "inactive" })));
    }

    /// Review 6323590102 (main.rs:1024): a lookup that read the pending record before its worker published the final
    /// result returns that final result, not `uncertain`; a record still pending on the second read stays uncertain.
    #[test]
    fn a_final_result_published_during_the_lookup_wins_over_uncertain() {
        let mut store = Store { schema: String::new(), recent: vec![op("op-00000003", "boot-a"), op("op-00000004", "boot-a")] };
        assert!(reconcile(&mut store, Some(false), "boot-a", |_| false));
        let mut done = op("op-00000003", "boot-a");
        done.state = "final".into();
        done.outcome = Some("succeeded".into());
        let fresh = Store { schema: String::new(), recent: vec![done, op("op-00000004", "boot-a")] };
        prefer_final(&mut store, &fresh);
        assert_eq!((store.recent[0].state.as_str(), store.recent[0].outcome.as_deref()), ("final", Some("succeeded")));
        assert_eq!(exit_for(&store.recent[0]), 0);
        assert_eq!(store.recent[1].state, "uncertain");
        // Review 4911462704: an `uncertain` the worker saved keeps its own message, not the synthesized one.
        let mut store = Store { schema: String::new(), recent: vec![op("op-00000005", "boot-a")] };
        assert!(reconcile(&mut store, Some(false), "boot-a", |_| false));
        let mut saved = op("op-00000005", "boot-a");
        saved.state = "uncertain".into();
        saved.message = "B may run; resume the switch with update to B".into();
        prefer_final(&mut store, &Store { schema: String::new(), recent: vec![saved] });
        assert_eq!(store.recent[0].message, "B may run; resume the switch with update to B");
        assert_eq!(exit_for(&store.recent[0]), 5);
    }

    #[test]
    fn orphaned_pending_becomes_uncertain() {
        let mut store = Store { schema: String::new(), recent: vec![op("op-00000001", "boot-a")] };
        assert!(!reconcile(&mut store, Some(true), "boot-a", |_| false));
        assert_eq!(store.recent[0].state, "pending");
        assert!(reconcile(&mut store, Some(true), "boot-b", |_| true));
        assert_eq!(store.recent[0].state, "uncertain");
        let mut store = Store { schema: String::new(), recent: vec![op("op-00000001", "boot-a")] };
        assert!(reconcile(&mut store, Some(false), "boot-a", |_| true));
        assert_eq!(exit_for(&store.recent[0]), 5);
    }

    #[test]
    fn reservation_stays_pending_only_while_its_worker_unit_lives() {
        let mut reserved = op("op-00000002", "boot-a");
        reserved.submitted = true;
        reserved.worker_unit = Some("qaspa-operator-op-op-00000002.service".into());
        let mut store = Store { schema: String::new(), recent: vec![reserved.clone()] };
        // The lock is free before the worker takes it: the live worker unit keeps the reservation.
        assert!(!reconcile(&mut store, Some(false), "boot-a", |_| true));
        assert_eq!(store.recent[0].state, "pending");
        assert!(reconcile(&mut store, Some(false), "boot-a", |_| false));
        assert_eq!(store.recent[0].state, "uncertain");
        assert!(store.recent[0].message.contains("submitted worker"));
    }

    /// Review 4900754865: a read-only observation between persisting the reservation and creating its worker unit
    /// (the dispatcher still holds the lock) keeps it pending; a genuine dispatch failure is an explicit final failure.
    #[test]
    fn reservation_is_pending_while_its_dispatcher_holds_the_lock() {
        let mut reserved = op("op-00000006", "boot-a");
        reserved.submitted = true;
        reserved.worker_unit = Some("qaspa-operator-op-op-00000006.service".into());
        let mut store = Store { schema: String::new(), recent: vec![reserved] };
        // Persisted, lock held by the dispatcher, worker unit not created yet.
        assert!(!reconcile(&mut store, Some(true), "boot-a", |_| false));
        assert_eq!(store.recent[0].state, "pending");
        assert_eq!(exit_for(&store.recent[0]), 0);
        // A lock state that cannot be observed (an unprivileged view of the root-only lock) is no evidence of loss.
        let mut unknown = Store { schema: String::new(), recent: store.recent.clone() };
        assert!(!reconcile(&mut unknown, None, "boot-a", |_| false));
        assert_eq!(unknown.recent[0].state, "pending");
        // No lock file at all: nobody holds it, so without a live worker unit the reservation is lost.
        let mut lost = Store { schema: String::new(), recent: store.recent.clone() };
        assert!(reconcile(&mut lost, Some(false), "boot-a", |_| false));
        assert_eq!(lost.recent[0].state, "uncertain");
        // The dispatcher's genuine dispatch failure closes it explicitly; a later observation leaves it alone.
        assert!(close_failed_dispatch(&mut store, "op-00000006", "systemd-run: exit 1"));
        assert_eq!((store.recent[0].state.as_str(), store.recent[0].outcome.as_deref()), ("final", Some("failed")));
        assert!(store.recent[0].message.contains("could not be dispatched"));
        assert_eq!(exit_for(&store.recent[0]), 1);
        assert!(!reconcile(&mut store, Some(false), "boot-a", |_| false));
        assert!(!close_failed_dispatch(&mut store, "op-00000006", "again"));
        // Once the dispatcher has released the lock with no live worker unit, the reservation is lost.
        let mut reserved = op("op-00000007", "boot-a");
        reserved.submitted = true;
        reserved.worker_unit = Some("qaspa-operator-op-op-00000007.service".into());
        let mut store = Store { schema: String::new(), recent: vec![reserved] };
        assert!(reconcile(&mut store, Some(false), "boot-a", |_| false));
        assert_eq!(store.recent[0].state, "uncertain");
    }

    /// Run 50551623479 (step 5): since the host lock is root-only, an unprivileged `op --id` cannot see it. A taken
    /// operation whose worker unit was killed must still become uncertain for that view, as it does for root; one whose
    /// worker unit lives, or cannot be observed, stays pending, and an operation without a worker unit (run in the
    /// caller's own process) gives no evidence without the lock.
    #[test]
    fn an_unprivileged_view_judges_a_taken_operation_by_its_worker_unit() {
        let taken = |unit: Option<&str>| {
            let mut op = op("op-00000008", "boot-a");
            op.worker_unit = unit.map(String::from);
            Store { schema: String::new(), recent: vec![op] }
        };
        let unit = Some("qaspa-operator-op-op-00000008.service");
        let mut killed = taken(unit);
        assert!(reconcile(&mut killed, None, "boot-a", |_| false));
        assert_eq!(killed.recent[0].state, "uncertain");
        assert_eq!(exit_for(&killed.recent[0]), 5);
        let mut running = taken(unit);
        assert!(!reconcile(&mut running, None, "boot-a", |_| true));
        let mut unobservable = taken(unit);
        let failed_show = |_: &str| observed_alive(Err("systemctl show: timed out".into()));
        assert!(!reconcile(&mut unobservable, None, "boot-a", failed_show));
        let mut in_process = taken(None);
        assert!(!reconcile(&mut in_process, None, "boot-a", |_| false));
        assert_eq!(in_process.recent[0].state, "pending");
        // The privileged view still decides by the lock alone.
        let mut held = taken(unit);
        assert!(!reconcile(&mut held, Some(true), "boot-a", |_| false));
    }

    /// Review of the readable host lock (CWE-732): the lock is created root-only, an existing readable one is narrowed
    /// before it is taken, and a lock file that cannot be opened is an unknown, not a free, lock.
    #[test]
    fn the_host_lock_is_root_only_and_an_unobservable_lock_is_unknown() {
        let _serial = observe::PROCESS_TESTS.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("qaspa-operator-lock-mode-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let config = Config { state_dir: dir.clone(), ..config() };
        let paths = Paths::new(&config);
        let mode = |p: &Path| fs::metadata(p).unwrap().permissions().mode() & 0o7777;
        assert_eq!(worker_active(&paths), Some(false), "no lock file: nobody holds it");
        let lock = try_lock(&paths).unwrap().expect("free lock");
        assert_eq!(mode(&paths.lock), 0o600);
        assert_eq!(worker_active(&paths), Some(true));
        drop(lock);
        assert_eq!(worker_active(&paths), Some(false));
        fs::set_permissions(&paths.lock, fs::Permissions::from_mode(0o644)).unwrap();
        drop(try_lock(&paths).unwrap().expect("free lock"));
        assert_eq!(mode(&paths.lock), 0o600, "a readable lock from an earlier helper is narrowed");
        // What an account without access sees (simulated by removing every permission; root would still open it).
        fs::set_permissions(&paths.lock, fs::Permissions::from_mode(0o000)).unwrap();
        if File::open(&paths.lock).is_err() {
            assert_eq!(worker_active(&paths), None);
        }
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn records_from_the_fit_slice_still_load() {
        let old = r#"{"schema":"qaspa.operator.operations.v1","recent":[{"id":"op-00000003","action":"restart","instance":"node",
            "unit":"qaspa-node.service","state":"final","outcome":"succeeded","message":"","requested_at":"","updated_at":"",
            "boot_id":"b","before":null,"after":null,"rpc_ready_after_ms":null}]}"#;
        let store: Store = serde_json::from_str(old).unwrap();
        assert_eq!(store.recent[0].params, Value::Null);
        assert!(!store.recent[0].submitted);
    }

    /// Review of ddad64ba, P2-3: a reservation whose worker unit has only a queued start job is alive.
    #[test]
    fn reservation_with_a_queued_start_job_is_alive() {
        let p = |s: &str| observe::parse_unit_show(s);
        assert!(reservation_alive(&p("LoadState=loaded\nActiveState=inactive\nJob=17\n")));
        assert!(reservation_alive(&p("ActiveState=activating\nJob=\n")));
        assert!(!reservation_alive(&p("LoadState=loaded\nActiveState=inactive\nJob=\n")));
        assert!(!reservation_alive(&p("LoadState=not-found\nActiveState=inactive\n")));
        let mut reserved = op("op-00000005", "boot-a");
        reserved.submitted = true;
        reserved.worker_unit = Some("qaspa-operator-op-op-00000005.service".into());
        let mut store = Store { schema: String::new(), recent: vec![reserved] };
        let queued = |_: &str| reservation_alive(&p("LoadState=loaded\nActiveState=inactive\nJob=17\n"));
        assert!(!reconcile(&mut store, Some(false), "boot-a", queued));
        assert_eq!(store.recent[0].state, "pending");
    }

    /// Review 4911462596: an unavailable worker-unit observation keeps the reservation pending; only a confirmed
    /// inactive unit without a job releases it.
    #[test]
    fn an_unobservable_worker_keeps_its_reservation() {
        let p = |s: &str| observe::parse_unit_show(s);
        assert!(observed_alive(Err("Failed to connect to bus".into())));
        assert!(!observed_alive(Ok(p("LoadState=not-found\nActiveState=inactive\nJob=\n"))));
        assert!(observed_alive(Ok(p("LoadState=loaded\nActiveState=inactive\nJob=17\n"))));
        let mut reserved = op("op-00000006", "boot-a");
        reserved.submitted = true;
        reserved.worker_unit = Some("qaspa-operator-op-op-00000006.service".into());
        let mut store = Store { schema: String::new(), recent: vec![reserved] };
        assert!(!reconcile(&mut store, Some(false), "boot-a", |_| observed_alive(Err("systemctl unavailable".into()))));
        assert_eq!(store.recent[0].state, "pending");
        assert!(reconcile(&mut store, Some(false), "boot-a", |_| observed_alive(Ok(p("ActiveState=inactive\nJob=\n")))));
        assert_eq!(store.recent[0].state, "uncertain");
    }

    /// Review of ddad64ba, P2-4 / 4899802632: start/restart is not `succeeded` when the unit crashed or is unsettled after the wait.
    #[test]
    fn start_succeeds_only_when_running_and_verified() {
        let after = json!({ "active_state": "active", "invocation_id": "b", "job_active": false });
        assert_eq!(started_outcome(&after, &after, Some(900), "node RPC identity").1, Some("succeeded"));
        let (_, outcome, message) = started_outcome(&after, &after, None, "node RPC identity");
        assert_eq!(outcome, Some("succeeded"), "identity is reported separately from lifecycle");
        assert!(message.contains("expected node RPC identity was not verified"), "{message}");
        let crashed = json!({ "active_state": "activating", "sub_state": "auto-restart", "invocation_id": "c", "job_active": false });
        assert_eq!(
            started_outcome(&after, &crashed, Some(900), "node RPC identity").0,
            "uncertain",
            "late failure into an automatic restart"
        );
        let transition = json!({ "active_state": "active", "invocation_id": "b", "job_active": true });
        assert_eq!(
            started_outcome(&after, &transition, Some(900), "node RPC identity").0,
            "uncertain",
            "a manager job is still active"
        );
        let failed = json!({ "active_state": "failed", "invocation_id": "b", "job_active": false });
        assert_eq!(started_outcome(&after, &failed, Some(900), "node RPC identity").1, Some("failed"), "settled late failure");
        let replaced = json!({ "active_state": "active", "invocation_id": "c", "job_active": false });
        assert_eq!(
            started_outcome(&after, &replaced, Some(900), "node RPC identity").1,
            Some("failed"),
            "restarted by systemd meanwhile"
        );
        assert_eq!(started_outcome(&after, &json!({ "status": "unavailable" }), Some(900), "node RPC identity").0, "uncertain");
    }

    /// Review 4907258751: a detached settings retry with the same ID, parameters and original base revision, sent after
    /// that change succeeded (so the file revision moved on), returns the original receipt from the under-lock
    /// admission; it is not answered with an unrecorded stale conflict and dispatches nothing. Other parameters under
    /// the same ID still conflict. (Here no settings file exists at all, so any revision pre-check would answer stale.)
    #[tokio::test]
    async fn detached_settings_retry_returns_the_recorded_receipt() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-detach-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut config = config();
        config.state_dir = dir.clone();
        let cli = Cli::try_parse_from(["qaspa-operator", "--config", "/nonexistent/operator.json", "status"]).unwrap();
        let rev0 = "0".repeat(64);
        let changes = Service::Node.parse_changes(&["outpeers=9".to_owned()]).unwrap();
        let mut done = op("op-detach-0001", "boot-a");
        done.action = Action::Config;
        done.params = config_params(Service::Node, &changes, &rev0, true);
        done.state = "final".into();
        done.outcome = Some("succeeded".into());
        done.message = "saved revision 1111 and restarted".into();
        fs::create_dir_all(&dir).unwrap();
        save_store(&Paths::new(&config), &mut Store { schema: String::new(), recent: vec![done.clone()] }).unwrap();
        let before = fs::read(Paths::new(&config).store).unwrap();
        let retry = OpArgs { op_id: Some(done.id.clone()), detach: true, worker: false };
        let (value, code) = config_detach(&cli, &config, Service::Node, &["outpeers=9".to_owned()], &rev0, true, &retry).await;
        assert_eq!(code, 0, "{value}");
        assert_eq!(value["result"], "existing", "{value}");
        assert_eq!(value["operation"]["id"], done.id.as_str());
        assert_eq!(value["operation"]["outcome"], "succeeded");
        assert_eq!(value["operation"]["message"], done.message.as_str());
        assert_eq!(fs::read(Paths::new(&config).store).unwrap(), before, "nothing reserved or recorded again");
        let (value, code) = config_detach(&cli, &config, Service::Node, &["outpeers=7".to_owned()], &rev0, true, &retry).await;
        assert_eq!((code, value["result"].as_str()), (4, Some("conflict")), "{value}");
        assert_eq!(fs::read(Paths::new(&config).store).unwrap(), before);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review 4915053575, unit level: under the host lock an ordinary node start or restart, and a node settings change
    /// with or without --restart, are refused while the record carries an unresolved install or update transition
    /// (each stage), recorded under the operation ID (exit 3) with the command that resumes the same artifact, and the
    /// record is untouched. A stop is not refused by the gate (here it is refused by ownership, since a unit test has no
    /// systemd unit), nor is a closed transition (`failed`) or a settled record, nor a Bridge request.
    #[tokio::test]
    async fn ordinary_node_operations_do_not_bypass_a_recorded_transition() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-transition-gate-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut config = config();
        config.state_dir = dir.join("state");
        config.appdir = dir.join("node");
        config.unit = "qaspa-operator-test-absent.service".into();
        fs::create_dir_all(&config.state_dir).unwrap();
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        let settled = json!({ "id": "inst-gate", "stage": "final", "artifact": { "commit": a, "node_bin": "/opt/qaspa/node-bin/a" } });
        let update = |stage: &str| {
            let mut r = settled.clone();
            r["update"] = json!({ "to": b, "stage": stage, "unit_backup": "/x/unit.prev" });
            r
        };
        let mut placed = settled.clone();
        placed["stage"] = "placed".into();
        let cases = [
            ("install placed", placed, "(stage \"placed\")", a.clone()),
            ("switching", update("switching"), "update.stage=switching", b.clone()),
            ("finalizing", update("finalizing"), "update.stage=finalizing", b.clone()),
            ("restoring", update("restoring"), "update.stage=restoring", b.clone()),
        ];
        let mut n = 0;
        let mut next_op = || {
            n += 1;
            OpArgs { op_id: Some(format!("op-gate-{n:04}")), detach: false, worker: false }
        };
        let record_file = install::record_path(&config.state_dir);
        let changes = ["outpeers=9".to_owned()];
        let rev = "0".repeat(64);
        for (label, record, marker, resume) in &cases {
            fs::write(&record_file, record.to_string()).unwrap();
            let bytes = fs::read(&record_file).unwrap();
            for action in [UnitAction::Start, UnitAction::Restart] {
                let (value, code) = {
                    let op = next_op();
                    unlocked(|| act(&config, action, Service::Node, &op)).await
                };
                let msg = value["operation"]["message"].as_str().unwrap_or_default();
                assert_eq!((code, value["operation"]["outcome"].as_str()), (3, Some("refused")), "{label} {action:?}: {value}");
                assert!(msg.contains(marker) && msg.contains(&format!("--expect-commit {resume}")), "{label} {action:?}: {msg}");
                assert!(
                    msg.contains(&format!("{} is refused", Action::from(action).verb())) && msg.ends_with("nothing changed"),
                    "{msg}"
                );
            }
            let (value, _) = {
                let op = next_op();
                unlocked(|| act(&config, UnitAction::Stop, Service::Node, &op)).await
            };
            let msg = value["operation"]["message"].as_str().unwrap_or_default();
            assert!(!msg.contains(marker) && !msg.contains("unfinished"), "{label}: stop is not gated: {msg}");
            for (restart, what) in [(false, "a settings change is refused"), (true, "a settings change with --restart is refused")] {
                let (value, code) = {
                    let op = next_op();
                    unlocked(|| config_set(&config, Service::Node, &changes, &rev, restart, &op)).await
                };
                let msg = value["operation"]["message"].as_str().unwrap_or_default();
                assert_eq!((code, value["operation"]["outcome"].as_str()), (3, Some("refused")), "{label} restart={restart}: {value}");
                assert!(msg.contains(marker) && msg.contains(what), "{label}: {msg}");
                assert_eq!(value["operation"]["action"], "config");
            }
            // A Bridge request is not gated by the node's transition (refused here by the Bridge's own ownership check).
            let (value, _) = {
                let op = next_op();
                unlocked(|| act(&config, UnitAction::Start, Service::Bridge, &op)).await
            };
            assert!(!value["operation"]["message"].as_str().unwrap_or_default().contains(marker), "{label}: {value}");
            assert_eq!(fs::read(&record_file).unwrap(), bytes, "{label}: the record is untouched");
            // Status reads the transition; journal and config show answer (exit 0) whatever the record says.
            assert_eq!(install::status_view(&config.state_dir)["stage"], record["stage"], "{label}");
            assert_eq!(install::status_view(&config.state_dir)["update"], record["update"], "{label}");
        }
        let store = load_store(&Paths::new(&config)).unwrap();
        assert!(store.recent.iter().all(|o| o.state == "final"), "every request was recorded final");
        // Settled record, or a closed (failed) update, whose unit starts the recorded artifact: the gate admits start,
        // restart and settings changes (refused here by ownership, since a unit test has no systemd unit).
        install::NEXT_START.with(|f| *f.borrow_mut() = Some((Ok("/opt/qaspa/node-bin/a".into()), Ok("/opt/qaspa/node-bin/a".into()))));
        for (label, record) in [("settled", settled.clone()), ("failed", update("failed"))] {
            fs::write(&record_file, record.to_string()).unwrap();
            for action in [UnitAction::Start, UnitAction::Restart] {
                let (value, code) = {
                    let op = next_op();
                    unlocked(|| act(&config, action, Service::Node, &op)).await
                };
                let msg = value["operation"]["message"].as_str().unwrap_or_default();
                assert!(code == 3 && !msg.contains("unfinished") && !msg.contains("update.stage"), "{label} {action:?}: {msg}");
            }
            let (value, _) = {
                let op = next_op();
                unlocked(|| config_set(&config, Service::Node, &changes, &rev, true, &op)).await
            };
            assert!(!value["operation"]["message"].as_str().unwrap_or_default().contains("update.stage"), "{label}: {value}");
        }
        install::NEXT_START.with(|f| *f.borrow_mut() = None);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review 4915559692, unit level: a record whose unit's next start (unit file or systemd's loaded unit) is not the
    /// recorded artifact, after a failed update or with none, refuses start, restart and config set with and without
    /// --restart (exit 3, recorded, record and settings untouched) with the documented recovery; data bound to a newer
    /// node DB refuses even a consistent unit and never suggests the same-A reinstall. Stop is not gated. A consistent
    /// failed record passes the gate. (The check follows ownership, which the test assumes.)
    #[tokio::test]
    async fn a_unit_that_disagrees_with_the_record_is_not_activated() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-artifact-gate-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut config = config();
        config.state_dir = dir.join("state");
        config.appdir = dir.join("node");
        config.unit = "qaspa-operator-test-absent.service".into();
        fs::create_dir_all(&config.state_dir).unwrap();
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        let (bin_a, bin_b) = (format!("/opt/qaspa/node-bin/{a}"), format!("/opt/qaspa/node-bin/{b}"));
        let settled = json!({ "id": "inst-art", "stage": "final", "max_node_db_version": 6,
                              "artifact": { "commit": a, "node_bin": bin_a, "node_db_version": 6 } });
        let failed = |reason: &str, max: u64| {
            let mut r = settled.clone();
            r["update"] = json!({ "to": b, "stage": "failed", "reason": reason });
            r["max_node_db_version"] = max.into();
            r
        };
        let next = |f: &str, l: &str| Some((Ok(PathBuf::from(f)), Ok(PathBuf::from(l))));
        let cases = [
            ("failed, B's unit", failed("a_unit_not_restorable", 6), next(&bin_b, &bin_b), "not the recorded artifact", true),
            ("failed, B loaded", failed("a_unit_not_restorable", 6), next(&bin_a, &bin_b), "systemd's loaded unit starts", true),
            ("settled, B's unit", settled.clone(), next(&bin_b, &bin_b), "not the recorded artifact", true),
            ("failed across DB, B's unit", failed("node_db_version_changed", 7), next(&bin_b, &bin_b), "node DB v7", false),
            ("failed across DB, A's unit", failed("node_db_version_changed", 7), next(&bin_a, &bin_a), "node DB v7", false),
        ];
        let mut n = 0;
        let mut next_op = || {
            n += 1;
            OpArgs { op_id: Some(format!("op-art-{n:04}")), detach: false, worker: false }
        };
        let record_file = install::record_path(&config.state_dir);
        let changes = ["outpeers=9".to_owned()];
        let rev = "0".repeat(64);
        // The artifact check follows ownership; a unit test has no owned systemd unit, so ownership is assumed here.
        install::ASSUME_OWNED.with(|o| o.set(true));
        for (label, record, observed, marker, reinstall) in &cases {
            fs::write(&record_file, record.to_string()).unwrap();
            let bytes = fs::read(&record_file).unwrap();
            install::NEXT_START.with(|f| *f.borrow_mut() = observed.clone());
            let mut refusals = Vec::new();
            for action in [UnitAction::Start, UnitAction::Restart] {
                let (value, code) = {
                    let op = next_op();
                    unlocked(|| act(&config, action, Service::Node, &op)).await
                };
                assert_eq!((code, value["operation"]["outcome"].as_str()), (3, Some("refused")), "{label} {action:?}: {value}");
                refusals.push(value["operation"]["message"].as_str().unwrap_or_default().to_owned());
            }
            for restart in [false, true] {
                let (value, code) = {
                    let op = next_op();
                    unlocked(|| config_set(&config, Service::Node, &changes, &rev, restart, &op)).await
                };
                assert_eq!((code, value["operation"]["outcome"].as_str()), (3, Some("refused")), "{label} {restart}: {value}");
                refusals.push(value["operation"]["message"].as_str().unwrap_or_default().to_owned());
            }
            for msg in &refusals {
                assert!(msg.contains(marker) && msg.ends_with("nothing changed"), "{label}: {msg}");
                assert_eq!(
                    msg.contains(&format!("install --from DIR --expect-seal S --expect-commit {a}")),
                    *reinstall,
                    "{label}: {msg}"
                );
                if record["update"]["stage"] == "failed" {
                    assert!(msg.contains("update.stage=failed"), "{label}: {msg}");
                }
            }
            let (value, _) = {
                let op = next_op();
                unlocked(|| act(&config, UnitAction::Stop, Service::Node, &op)).await
            };
            let msg = value["operation"]["message"].as_str().unwrap_or_default();
            assert!(!msg.contains(marker), "{label}: stop is not gated: {msg}");
            assert_eq!(fs::read(&record_file).unwrap(), bytes, "{label}: the record is untouched");
        }
        // The consistent failed record (A's unit, same DB) passes the gate.
        fs::write(&record_file, failed("a_unit_not_restorable", 6).to_string()).unwrap();
        install::NEXT_START.with(|f| *f.borrow_mut() = next(&bin_a, &bin_a));
        for action in [UnitAction::Start, UnitAction::Restart] {
            let (value, _) = {
                let op = next_op();
                unlocked(|| act(&config, action, Service::Node, &op)).await
            };
            let msg = value["operation"]["message"].as_str().unwrap_or_default();
            assert!(!msg.contains("recorded artifact") && !msg.contains("update.stage"), "{action:?}: {msg}");
        }
        install::NEXT_START.with(|f| *f.borrow_mut() = None);
        install::ASSUME_OWNED.with(|o| o.set(false));
        let store = load_store(&Paths::new(&config)).unwrap();
        assert!(store.recent.iter().all(|o| o.state == "final"), "every request was recorded final");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review 4915053575: the read-only commands still answer (exit 0) while an update is unfinished.
    #[tokio::test]
    async fn read_commands_answer_during_a_recorded_transition() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-transition-read-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let mut config = config();
        config.state_dir = dir.join("state");
        config.unit = "qaspa-operator-test-absent.service".into();
        fs::create_dir_all(&config.state_dir).unwrap();
        let path = dir.join("operator.json");
        fs::write(&path, serde_json::to_string(&config).unwrap()).unwrap();
        for stage in ["switching", "finalizing", "restoring"] {
            let record = json!({ "id": "i", "stage": "final", "artifact": { "commit": "a".repeat(40) },
                                 "update": { "to": "b".repeat(40), "stage": stage } });
            fs::write(install::record_path(&config.state_dir), record.to_string()).unwrap();
            for args in [vec!["journal"], vec!["config", "show"]] {
                let mut argv = vec!["qaspa-operator", "--config", path.to_str().unwrap()];
                argv.extend(args.iter().copied());
                let cli = Cli::try_parse_from(argv).unwrap();
                let (value, code) = run(&cli).await;
                assert_eq!(code, 0, "{stage} {args:?}: {value}");
                assert!(!value.to_string().contains("is refused"), "{stage} {args:?}: {value}");
            }
        }
        let _ = fs::remove_dir_all(&dir);
    }

    /// Reviews 6329495519, 4915559692: the unit's activation check skips (exit 3) a unit whose node-bin is neither the
    /// recorded artifact's nor, during an unfinished switch, the in-flight target's: the rejected B while restoring and
    /// after a failed update; a consistent (A's) unit starts. Review 4917516718: without a readable, valid configuration
    /// or record it also skips (fail closed), with repair guidance, and changes nothing.
    #[test]
    fn activation_check_skips_a_unit_the_record_does_not_admit() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-activation-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        observe::BOOT_ID.with(|boot| *boot.borrow_mut() = Some("boot-now".into()));
        let mut config = config();
        config.state_dir = dir.join("state");
        fs::create_dir_all(&config.state_dir).unwrap();
        let path = dir.join("operator.json");
        let (ca, cb) = ("a".repeat(40), "b".repeat(40));
        let (a, b) = (PathBuf::from(format!("/opt/qaspa/node-bin/{ca}")), PathBuf::from(format!("/opt/qaspa/node-bin/{cb}")));
        let skipped = |node_bin: &Path, want: &str, case: &str| {
            let (value, code) = activation_check(&path, node_bin);
            assert_eq!((code, value["result"].as_str()), (3, Some("refused")), "{case}: {value}");
            let msg = value["message"].as_str().unwrap();
            assert!(msg.contains(want) && msg.contains("fail closed") && msg.contains("Nothing was started"), "{case}: {msg}");
            assert!(msg.contains("qaspa-operator status") && msg.contains("act start"), "{case}: {msg}");
        };
        skipped(&a, "operator configuration", "no configuration");
        fs::write(&path, "{").unwrap();
        skipped(&a, "operator configuration", "invalid configuration");
        fs::write(&path, serde_json::to_string(&config).unwrap()).unwrap();
        let record_path = install::record_path(&config.state_dir);
        skipped(&a, "installation record", "no record");
        assert!(!record_path.exists(), "the check never recreates the record");
        // A valid, consistent record admits A's unit; the same record made unreadable, truncated or not an object does not.
        let consistent = json!({ "id": "i", "stage": "final", "artifact": { "commit": ca, "node_bin": a } }).to_string();
        fs::write(&record_path, &consistent).unwrap();
        assert_eq!(activation_check(&path, &a).1, 0, "a valid, consistent record");
        // SAFETY: geteuid has no preconditions. Root reads a file whatever its mode, so the case needs a non-root run.
        if unsafe { libc::geteuid() } != 0 {
            fs::set_permissions(&record_path, fs::Permissions::from_mode(0o000)).unwrap();
            skipped(&a, "installation record", "unreadable record");
            fs::set_permissions(&record_path, fs::Permissions::from_mode(0o644)).unwrap();
        }
        assert_eq!(activation_check(&path, &a).1, 0, "the record readable again");
        for (bytes, case) in [(&consistent[..consistent.len() / 2], "truncated record"), ("[]", "not an object"), ("", "empty")] {
            fs::write(&record_path, bytes).unwrap();
            skipped(&a, "installation record", case);
            assert_eq!(fs::read_to_string(&record_path).unwrap(), bytes, "{case}: the record is not overwritten");
        }
        let mut record = json!({ "id": "i", "stage": "final", "artifact": { "commit": ca, "node_bin": a } });
        for (stage, b_starts) in
            [(None, false), (Some("switching"), true), (Some("finalizing"), true), (Some("failed"), false), (Some("restoring"), false)]
        {
            if let Some(stage) = stage {
                record["update"] = json!({ "to": cb, "stage": stage, "reason": "a_unit_not_restorable", "boot_id": "boot-now" });
            }
            fs::write(install::record_path(&config.state_dir), record.to_string()).unwrap();
            assert_eq!(activation_check(&path, &a).1, 0, "{stage:?}: A's unit starts");
            let (value, code) = activation_check(&path, &b);
            if b_starts {
                assert_eq!(code, 0, "{stage:?}: the in-flight target: {value}");
            } else {
                assert_eq!((code, value["result"].as_str()), (3, Some("refused")), "{stage:?}: {value}");
                let want = stage.map(|s| format!("update.stage={s}")).unwrap_or("not the recorded artifact".into());
                assert!(value["message"].as_str().unwrap().contains(&want), "{value}");
            }
        }
        // Review 4917516718: switching with the bound raised to B's newer node DB: A's unit is skipped (B may have
        // opened the data), the in-flight B is admitted.
        record["max_node_db_version"] = 7.into();
        record["artifact"]["node_db_version"] = 6.into();
        record["update"] = json!({ "to": cb, "stage": "switching", "boot_id": "boot-now" });
        fs::write(install::record_path(&config.state_dir), record.to_string()).unwrap();
        let (value, code) = activation_check(&path, &a);
        assert_eq!(code, 3, "{value}");
        assert!(value["message"].as_str().unwrap().contains("update.stage=switching"), "{value}");
        assert_eq!(activation_check(&path, &b).1, 0, "the in-flight target");
        // Review of 980e75e2: the same switch after a reboot (the record's boot is not this one): B is skipped, and on
        // this bound A too (possibly migrated data, kept); on the same node DB A's own unit starts and B is skipped.
        observe::BOOT_ID.with(|boot| *boot.borrow_mut() = Some("boot-after-the-reboot".into()));
        for (bound, a_starts) in [(7, false), (6, true)] {
            record["max_node_db_version"] = bound.into();
            fs::write(install::record_path(&config.state_dir), record.to_string()).unwrap();
            let (value, code) = activation_check(&path, &b);
            assert_eq!((code, value["result"].as_str()), (3, Some("refused")), "{bound}: {value}");
            assert!(value["message"].as_str().unwrap().contains("interrupted by a reboot"), "{value}");
            assert_eq!(activation_check(&path, &a).1 == 0, a_starts, "v{bound}: A's unit");
        }
        // A verified `finalizing` target is still admitted after the reboot.
        record["update"]["stage"] = "finalizing".into();
        fs::write(install::record_path(&config.state_dir), record.to_string()).unwrap();
        assert_eq!(activation_check(&path, &b).1, 0, "finalizing after a reboot");
        observe::BOOT_ID.with(|boot| *boot.borrow_mut() = None);
        let cli = Cli::try_parse_from([
            "qaspa-operator",
            "--config",
            path.to_str().unwrap(),
            "activation-check",
            "--node-bin",
            "/opt/qaspa/node-bin/b",
        ]);
        assert!(matches!(cli.map(|c| c.command), Ok(Cmd::ActivationCheck { .. })));
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review 4911462610: a Bridge request's operation names the Bridge unit from `begin` on, so a reservation or
    /// receipt never carries the node's unit and snapshot; node requests keep the node unit.
    #[test]
    fn a_bridge_operation_names_the_bridge_unit_from_the_start() {
        let c = config();
        assert_eq!(op_unit(&c, &Service::Bridge.params(json!({}))), bridge::UNIT);
        assert_eq!(op_unit(&c, &config_params(Service::Bridge, &BTreeMap::new(), "r", false)), bridge::UNIT);
        assert_eq!(op_unit(&c, &json!({ "service": "bridge" })), bridge::UNIT, "bridge setup");
        assert_eq!(op_unit(&c, &Service::Node.params(json!({}))), c.unit);
        assert_eq!(op_unit(&c, &config_params(Service::Node, &BTreeMap::new(), "r", true)), c.unit);
    }

    #[test]
    fn conflict_outcome_maps_to_exit_four() {
        let mut o = op("op-00000004", "b");
        o.state = "final".into();
        o.outcome = Some("conflict".into());
        assert_eq!(exit_for(&o), 4);
    }

    /// Review 4911462691: a worker that already finished with a conflict is returned with exit 4, not 0.
    #[test]
    fn a_polled_receipt_has_its_own_exit_code() {
        let mut o = op("op-00000007", "b");
        assert_eq!(polled_receipt(o.clone()).1, 0, "pending");
        o.state = "final".into();
        o.outcome = Some("conflict".into());
        let (value, code) = polled_receipt(o.clone());
        assert_eq!((code, value["result"].as_str()), (4, Some("submitted")));
        assert_eq!(value["operation"]["id"], "op-00000007");
        o.outcome = Some("succeeded".into());
        assert_eq!(polled_receipt(o).1, 0);
    }

    /// Review 4911462627: systemd must not expand `$` in the worker's arguments.
    #[test]
    fn dispatch_passes_arguments_verbatim() {
        assert!(DISPATCH_FLAGS.contains(&"--expand-environment=no"));
        assert!(DISPATCH_FLAGS.contains(&"--same-dir") && DISPATCH_FLAGS.contains(&"--no-block"));
    }

    #[test]
    fn worker_gets_the_fault_variable_only_when_it_is_set() {
        assert!(worker_fault_env(None).is_empty());
        assert_eq!(worker_fault_env(Some("pause:worker-started")), vec!["--setenv=QASPA_OPERATOR_FAULT=pause:worker-started"]);
    }

    #[test]
    fn op_ids_are_bounded() {
        assert!(valid_op_id("0b9f3c1e-1d2a-4c55-9a51-2f3c1b2a9d10"));
        assert!(!valid_op_id("short"));
        assert!(!valid_op_id("../../etc/passwd-0000"));
    }
}
