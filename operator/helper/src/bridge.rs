//! The node+Bridge role: the existing `stratum-bridge` (bridge/ crate, unchanged) as one more owned systemd unit.
//!
//! Settings are a finite table in the Bridge's own config.yaml format, rendered by this helper in one canonical form
//! (`/etc/qaspa/bridge.yaml`); any other content is invalid for the operator and never overwritten. The unit copies
//! that file into its runtime directory at start, so the effective settings are the copy the running process read.
//! Observation is the Bridge's own `/api/stats` DTO from its loopback web listener, passed through unchanged.
//! The unit is owned only if it carries this installation's marker; anything else is foreign and refused.

use crate::install::{self, inspect_host, listening_ports, run_cmd};
use crate::observe::{self, now_ms, timestamp, unavailable};
use crate::settings::{self, Field, Kind, Saved, revision};
use crate::{Action, Begin, Config, OpArgs, begin, write_atomic};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const UNIT: &str = "qaspa-bridge.service";
pub const SETTINGS_FILE: &str = "/etc/qaspa/bridge.yaml";
pub const EFFECTIVE_FILE: &str = "/run/qaspa-bridge/bridge.yaml";
pub const DASHBOARD: &str = "127.0.0.1:3030";
pub const BINARY: &str = "stratum-bridge";
const SCHEMA: &str = "qaspa.operator.bridge-settings.v1";
const TEMPLATE: &str = include_str!("../../systemd/qaspa-bridge.service");
const UNIT_MARKER: &str = "# qaspa-operator: owned instance ";
/// Ports the Stratum listener may not take: node RPC/P2P, the Bridge dashboard and Cockpit.
const RESERVED_PORTS: [u16; 5] = [16610, 16611, 17610, 3030, 9090];
const STATS_LIMIT: u64 = 4 << 20;
const STATS_DEADLINE: Duration = Duration::from_secs(5);

pub const FIELDS: [Field; 7] = [
    Field {
        key: "profile",
        kind: Kind::BootstrapOnly,
        env: "",
        flag: "",
        allowed: "pq-devnet: expected chain and genesis come from the helper's trusted identity",
        default: "pq-devnet",
    },
    Field {
        key: "node_rpc",
        kind: Kind::ReadOnly,
        env: "",
        flag: "",
        allowed: "the owned node's loopback gRPC listener",
        default: "127.0.0.1:16610",
    },
    Field {
        key: "dashboard_listen",
        kind: Kind::ReadOnly,
        env: "",
        flag: "",
        allowed: "loopback 127.0.0.1:3030 only (the Bridge web listener has no authentication)",
        default: DASHBOARD,
    },
    Field {
        key: "stratum_listen",
        kind: Kind::Editable,
        env: "",
        flag: "",
        allowed: "127.0.0.1:PORT (this host only) or 0.0.0.0:PORT (miners on the network); PORT 1024-65535, not 3030, 9090, 16610, 16611, 17610",
        default: "127.0.0.1:5555",
    },
    Field { key: "min_share_diff", kind: Kind::Editable, env: "", flag: "", allowed: "integer 1-1048576", default: "4096" },
    Field { key: "var_diff", kind: Kind::Editable, env: "", flag: "", allowed: "true or false", default: "true" },
    Field { key: "shares_per_min", kind: Kind::Editable, env: "", flag: "", allowed: "integer 1-120", default: "20" },
];

fn field(key: &str) -> Option<&'static Field> {
    FIELDS.iter().find(|f| f.key == key)
}

fn canonical_int(value: &str, lo: u64, hi: u64) -> bool {
    let canonical = value == "0" || (!value.is_empty() && !value.starts_with('0') && value.chars().all(|c| c.is_ascii_digit()));
    canonical && value.len() <= 7 && value.parse::<u64>().is_ok_and(|v| (lo..=hi).contains(&v))
}

fn listen_port(value: &str) -> Option<u16> {
    let (host, port) = value.rsplit_once(':')?;
    let ok = matches!(host, "127.0.0.1" | "0.0.0.0") && canonical_int(port, 1024, 65535);
    port.parse::<u16>().ok().filter(|p| ok && !RESERVED_PORTS.contains(p))
}

/// One rule set for `config set`, the saved file and the effective copy.
pub fn validate(key: &str, value: &str) -> Result<(), String> {
    let ok = match key {
        "stratum_listen" => listen_port(value).is_some(),
        "min_share_diff" => canonical_int(value, 1, 1_048_576),
        "var_diff" => matches!(value, "true" | "false"),
        "shares_per_min" => canonical_int(value, 1, 120),
        _ => return Err(format!("unknown Bridge setting {key}")),
    };
    if ok { Ok(()) } else { Err(format!("{key}={value} is not allowed ({})", field(key).map(|f| f.allowed).unwrap_or_default())) }
}

/// The fixed inputs of the rendered file: trusted identity and the owned node's loopback RPC.
pub struct Fixed {
    chain_id: String,
    genesis_hash: String,
    node_rpc: String,
}

pub fn fixed(config: &Config) -> Result<Fixed, String> {
    let (chain, genesis) = observe::expected_identity(&config.profile).ok_or(format!("unsupported profile {}", config.profile))?;
    let node_rpc = config.rpc_url.strip_prefix("grpc://").ok_or("rpc_url is not grpc://")?.to_owned();
    Ok(Fixed { chain_id: chain.to_string(), genesis_hash: genesis.to_string(), node_rpc })
}

pub fn defaults() -> Saved {
    FIELDS.iter().filter(|f| f.kind == Kind::Editable).map(|f| (f.key, f.default.to_owned())).collect()
}

/// The canonical Bridge config.yaml: every global field explicit, one Stratum instance, no per-instance metrics
/// listener (its /api/config endpoint is not used), no file logging (journald), no stats table on stdout.
pub fn render(saved: &Saved, fixed: &Fixed) -> String {
    format!(
        "# Qaspa Bridge settings ({SCHEMA}), rendered by qaspa-operator: the only source of these values.\n\
         # Change them with `qaspa-operator config set --service bridge` or the Cockpit page; they take effect at the next\n\
         # controlled restart of {UNIT}. Any other edit makes this file invalid for the operator.\n\
         kaspad_address: \"{node_rpc}\"\n\
         expected_pq_identity:\n  chain_id: \"{chain}\"\n  genesis_hash: \"{genesis}\"\n\
         block_wait_time: 1000\n\
         print_stats: false\n\
         log_to_file: false\n\
         health_check_port: \"\"\n\
         web_dashboard_port: \"{DASHBOARD}\"\n\
         var_diff: {var_diff}\n\
         shares_per_min: {spm}\n\
         var_diff_stats: false\n\
         extranonce_size: 0\n\
         pow2_clamp: false\n\
         coinbase_tag_suffix: \"\"\n\
         instances:\n  - stratum_port: \"{stratum}\"\n    min_share_diff: {diff}\n",
        node_rpc = fixed.node_rpc,
        chain = fixed.chain_id,
        genesis = fixed.genesis_hash,
        var_diff = saved["var_diff"],
        spm = saved["shares_per_min"],
        stratum = saved["stratum_listen"],
        diff = saved["min_share_diff"],
    )
}

/// Read the editable values back; the file must be exactly what `render` writes for them.
pub fn parse(text: &str, fixed: &Fixed) -> Result<Saved, String> {
    let grab = |prefix: &str, suffix: &str| -> Result<String, String> {
        let found: Vec<&str> = text.lines().filter_map(|l| l.strip_prefix(prefix)).collect();
        match found.as_slice() {
            [one] => one.strip_suffix(suffix).map(str::to_owned).ok_or(format!("malformed line {prefix}{one}")),
            _ => Err(format!("expected exactly one line starting with {:?}", prefix.trim())),
        }
    };
    let mut saved = Saved::new();
    saved.insert("stratum_listen", grab("  - stratum_port: \"", "\"")?);
    saved.insert("min_share_diff", grab("    min_share_diff: ", "")?);
    saved.insert("var_diff", grab("var_diff: ", "")?);
    saved.insert("shares_per_min", grab("shares_per_min: ", "")?);
    for (key, value) in &saved {
        validate(key, value)?;
    }
    if render(&saved, fixed) != text {
        return Err("not the operator's canonical form (edited outside qaspa-operator, or another identity or node RPC)".into());
    }
    Ok(saved)
}

/// Parse `KEY=VALUE` arguments of `config set --service bridge`: (editable changes) or (exit code, kind, message).
pub fn parse_changes(args: &[String]) -> Result<BTreeMap<&'static str, String>, (u8, &'static str, String)> {
    let mut changes = BTreeMap::new();
    if args.is_empty() {
        return Err((2, "invalid", "no KEY=VALUE given".into()));
    }
    for arg in args {
        let (key, value) = arg.split_once('=').ok_or_else(|| (2, "invalid", format!("not KEY=VALUE: {arg}")))?;
        let f = field(key).ok_or_else(|| (2, "invalid", format!("unknown Bridge setting {key}")))?;
        if f.kind != Kind::Editable {
            return Err((3, "refused", format!("{key} is {}; it is not changed through the settings table", f.kind.name())));
        }
        validate(key, value).map_err(|e| (2, "invalid", e))?;
        if changes.insert(f.key, value.to_owned()).is_some() {
            return Err((2, "invalid", format!("{key} given twice")));
        }
    }
    Ok(changes)
}

/// `config show --service bridge`: saved values from the file, effective values from the copy the running
/// process started with, and whether a restart is required to apply the saved ones.
pub fn view(config: &Config, service: &Value) -> Value {
    let path = Path::new(SETTINGS_FILE);
    let fixed = fixed(config);
    let prev = fs::read(path.with_extension("yaml.prev")).ok().map(|b| revision(&b));
    let (status, reason, rev, saved) = match (fs::read(path), &fixed) {
        (Err(e), _) => ("unavailable", Some(format!("{SETTINGS_FILE}: {e} (run `bridge setup`)")), Value::Null, None),
        (_, Err(e)) => ("invalid", Some(e.clone()), Value::Null, None),
        (Ok(bytes), Ok(fixed)) => match parse(&String::from_utf8_lossy(&bytes), fixed) {
            Ok(saved) => ("ok", None, revision(&bytes).into(), Some(saved)),
            Err(e) => ("invalid", Some(e), revision(&bytes).into(), None),
        },
    };
    let (effective, running) = match (service["main_pid"].as_u64().filter(|_| service["state"] == "running"), &fixed) {
        (None, _) => (unavailable("the Bridge unit is not running"), None),
        (_, Err(e)) => (unavailable(e.clone()), None),
        (Some(pid), Ok(fixed)) => match fs::read(EFFECTIVE_FILE) {
            Err(e) => (unavailable(format!("{EFFECTIVE_FILE}: {e}")), None),
            Ok(bytes) => {
                let mut view = json!({ "status": "ok", "source": EFFECTIVE_FILE, "main_pid": pid,
                                       "invocation_id": service["invocation_id"], "revision": revision(&bytes) });
                match parse(&String::from_utf8_lossy(&bytes), fixed) {
                    Ok(values) => (view, Some(values)),
                    Err(e) => {
                        view["status"] = "conflict".into();
                        view["reason"] = format!("the running copy is not canonical: {e}").into();
                        (view, None)
                    }
                }
            }
        },
    };
    let restart_required = match (&saved, &running) {
        (Some(s), Some(r)) => Value::from(s != r),
        _ => Value::Null,
    };
    let fixed_value = |key: &str| -> Option<String> {
        match key {
            "profile" => Some(config.profile.clone()),
            "node_rpc" => fixed.as_ref().ok().map(|f| f.node_rpc.clone()),
            _ => Some(DASHBOARD.to_owned()),
        }
    };
    let fields: Vec<Value> = FIELDS
        .iter()
        .map(|f| {
            let (saved_value, effective_value) = match f.kind {
                Kind::Editable => {
                    (saved.as_ref().and_then(|s| s.get(f.key).cloned()), running.as_ref().and_then(|r| r.get(f.key).cloned()))
                }
                _ => (saved.as_ref().and_then(|_| fixed_value(f.key)), running.as_ref().and_then(|_| fixed_value(f.key))),
            };
            json!({
                "key": f.key, "kind": f.kind.name(), "allowed": f.allowed, "default": f.default,
                "apply": match f.kind { Kind::Editable => "restart", Kind::BootstrapOnly => "install", Kind::ReadOnly => "none" },
                "saved": saved_value, "effective": effective_value,
            })
        })
        .collect();
    let mut out = json!({
        "schema": "qaspa.operator.config-view.v1",
        "service": "bridge",
        "observed_at": timestamp(now_ms()),
        "file": SETTINGS_FILE,
        "status": status,
        "revision": rev,
        "previous_revision": prev,
        "effective": effective,
        "restart_required": restart_required,
        "fields": fields,
    });
    if let Some(reason) = reason {
        out["reason"] = reason.into();
    }
    out
}

pub fn unit_file() -> PathBuf {
    Path::new("/etc/systemd/system").join(UNIT)
}

/// Why the Bridge unit is not ours: it belongs to something else, or it cannot be observed at all (#127).
#[derive(Debug, PartialEq)]
pub enum NotOwned {
    Foreign(String),
    Unavailable(String),
}

impl NotOwned {
    /// The refusal of an action on the Bridge.
    pub fn refusal(&self) -> String {
        match self {
            NotOwned::Foreign(e) => format!("foreign Bridge unit: {e}; it is not adopted or changed"),
            NotOwned::Unavailable(e) => format!("the Bridge unit cannot be observed: {e}; nothing changed"),
        }
    }
}

/// `Ok(true)`: our owned Bridge unit; `Ok(false)`: no Bridge unit; `Err`: a foreign or unmarked one, or one that cannot
/// be observed.
pub fn ownership(instance_id: Option<&str>) -> Result<bool, NotOwned> {
    ownership_with(observe::unit_properties(UNIT), fs::read_to_string(unit_file()), instance_id)
}

fn ownership_with(
    props: Result<BTreeMap<String, String>, String>,
    unit_text: std::io::Result<String>,
    instance_id: Option<&str>,
) -> Result<bool, NotOwned> {
    let props = props.map_err(NotOwned::Unavailable)?;
    if props.get("LoadState").is_some_and(|s| s == "loaded") && props.get("FragmentPath").is_some_and(|f| Path::new(f) != unit_file())
    {
        return Err(NotOwned::Foreign(format!("{UNIT} is loaded from {}", props["FragmentPath"])));
    }
    match unit_text {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(NotOwned::Unavailable(format!("{}: {e}", unit_file().display()))),
        Ok(text) => {
            let marker = text.lines().find_map(|l| l.strip_prefix(UNIT_MARKER)).map(str::trim);
            match (marker, instance_id) {
                (Some(m), Some(id)) if m == id => Ok(true),
                _ => {
                    Err(NotOwned::Foreign(format!("{} exists without this installation's marker ({marker:?})", unit_file().display())))
                }
            }
        }
    }
}

fn instance_id(config: &Config) -> Option<String> {
    install::read_record(&config.state_dir).ok().and_then(|r| r["id"].as_str().map(str::to_owned))
}

/// A Bridge action or settings change acts only on our own set-up Bridge.
pub fn owned(config: &Config) -> Result<(), String> {
    match ownership(instance_id(config).as_deref()) {
        Ok(true) => Ok(()),
        Ok(false) => Err("the Bridge is not set up (run `bridge setup`)".into()),
        Err(e) => Err(e.refusal()),
    }
}

/// `stratum-bridge` in the installed node-bin, checked against that directory's SHA256SUMS.
fn verified_binary(node_bin: &Path) -> Result<PathBuf, String> {
    let listed = install::listed_sum(node_bin, BINARY).map_err(|e| {
        format!("the installed node-bin {} has no {BINARY} ({e}; installed by a helper without Bridge support); update to an artifact with Bridge", node_bin.display())
    })?;
    let path = node_bin.join(BINARY);
    let actual = settings::sha256_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    if actual != listed {
        return Err(format!("{} differs from its SHA256SUMS entry", path.display()));
    }
    Ok(path)
}

/// The executable the running Bridge process actually runs (review 4904905203), observed like the node's: the path
/// and SHA-256 of `/proc/<MainPID>/exe`, verified against the SHA256SUMS of the node-bin it runs from. Reading another
/// user's process image needs administrative access; without it the observation is unavailable, never guessed.
fn running_binary(service: &Value) -> Value {
    install::running_exe(service, BINARY, "Bridge")
}

/// `status.bridge.binary`: the next-start artifact (the unit's ExecStart) and the running one, reported separately.
/// `state`: `current` (the running process is the verified next-start binary), `restart_required` (it runs another
/// verified binary, e.g. A after `bridge setup` re-rendered the unit for B; the next restart switches),
/// `next_start_unverified` (it runs a verified binary but the next-start binary fails verification, e.g. it is missing:
/// a restart would stop a healthy Bridge without starting a verified one, review 4907401978), `unverified`
/// (its image is not its node-bin's sealed `stratum-bridge`), `not_running`, or `unavailable`. Nothing restarts the
/// Bridge to change this: restarts stay manual.
fn binary_view(
    next_start: Option<String>,
    next_verified: Result<(), String>,
    installed: Option<String>,
    unit_running: bool,
    running: Value,
) -> Value {
    let matches_installed = match (&next_start, &installed) {
        (Some(b), Some(i)) => Value::from(Path::new(b).parent() == Some(Path::new(i))),
        _ => Value::Null,
    };
    let (state, restart_required) = if !unit_running {
        ("not_running", json!(false))
    } else if running["status"] != "ok" {
        ("unavailable", Value::Null)
    } else if running["verified"] != true {
        ("unverified", Value::Null)
    } else if next_start.as_deref().is_some_and(|n| running["path"] == n) {
        ("current", json!(false))
    } else if next_verified.is_err() {
        ("next_start_unverified", json!(false))
    } else {
        ("restart_required", json!(true))
    };
    json!({
        "path": next_start, "installed_node_bin": installed, "matches_installed": matches_installed,
        "next_start": { "source": "unit ExecStart", "path": next_start, "verified": next_verified.is_ok(), "reason": next_verified.err() },
        "running": running,
        "state": state,
        "restart_required": restart_required,
    })
}

/// Render the owned unit, write default settings if there are none, enable at boot. Never starts the Bridge.
pub async fn setup(config: &Config, op: &OpArgs) -> (Value, u8) {
    let mut run = match begin(config, Action::BridgeSetup, json!({ "service": "bridge" }), op).await {
        Begin::Done(value, code) => return (value, code),
        Begin::Run(run) => run,
    };
    run.op.unit = UNIT.into();
    run.op.before = observe::service_view(UNIT);
    let record = match inspect_host(config) {
        Ok(Some(r)) if r["stage"] == "final" => r,
        Ok(_) => return run.finish("final", Some("refused"), "no completed owned node installation; install the node first"),
        Err(foreign) => {
            return run.finish("final", Some("refused"), format!("foreign installation present ({foreign:?}); nothing changed"));
        }
    };
    // The final record alone is not a completed owned node (review 6323590102): the node's unit, data marker and
    // systemd's view must be this installation's too, as for node mutations. A stopped owned node qualifies.
    if let Err(e) = install::node_owned(config) {
        return run.finish("final", Some("refused"), format!("{e}; the Bridge is not set up"));
    }
    let id = record["id"].as_str().unwrap_or_default().to_owned();
    if let Err(e) = ownership(Some(&id)) {
        return run.finish("final", Some("refused"), e.refusal());
    }
    let fixed = match fixed(config) {
        Ok(fixed) => fixed,
        Err(e) => return run.finish("final", Some("refused"), e),
    };
    let existing = match fs::read(SETTINGS_FILE) {
        Ok(bytes) => match parse(&String::from_utf8_lossy(&bytes), &fixed) {
            Ok(saved) => Some(saved),
            Err(e) => {
                return run.finish(
                    "final",
                    Some("refused"),
                    format!("{SETTINGS_FILE} exists but is not ours ({e}); it is not overwritten"),
                );
            }
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return run.finish("final", Some("failed"), format!("{SETTINGS_FILE}: {e}")),
    };
    let node_bin = PathBuf::from(record["artifact"]["node_bin"].as_str().unwrap_or_default());
    if let Err(e) = verified_binary(&node_bin) {
        return run.finish("final", Some("refused"), e);
    }
    let saved = existing.clone().unwrap_or_else(defaults);
    if run.op.before["state"] != "running" {
        let wanted = [listen_port(&saved["stratum_listen"]).unwrap_or(0), 3030];
        let busy: Vec<u16> = match listening_ports() {
            Ok(ports) => ports.into_iter().filter(|p| wanted.contains(p)).collect(),
            Err(e) => {
                return run.finish(
                    "final",
                    Some("refused"),
                    format!("{e}; whether the Bridge ports are free is not known; nothing changed"),
                );
            }
        };
        if !busy.is_empty() {
            return run.finish(
                "final",
                Some("refused"),
                format!("port(s) {busy:?} already in use by another process; nothing changed"),
            );
        }
    }
    if let Err(e) = run.persist() {
        return run.finish("final", Some("failed"), e);
    }
    let steps = || -> Result<String, String> {
        if existing.is_none() {
            write_atomic(Path::new(SETTINGS_FILE), render(&saved, &fixed).as_bytes(), 0o644)
                .map_err(|e| format!("{SETTINGS_FILE}: {e}"))?;
        }
        let unit = TEMPLATE.replace("@NODE_BIN@", &node_bin.to_string_lossy()).replace("@INSTANCE_ID@", &id);
        if fs::read_to_string(unit_file()).ok().as_deref() != Some(unit.as_str()) {
            write_atomic(&unit_file(), unit.as_bytes(), 0o644).map_err(|e| format!("{}: {e}", unit_file().display()))?;
        }
        run_cmd("systemctl", &["daemon-reload"])?;
        run_cmd("systemctl", &["enable", UNIT])?;
        Ok(settings::sha256_file(Path::new(SETTINGS_FILE)).unwrap_or_default())
    };
    match steps() {
        Err(e) => run.finish("final", Some("failed"), format!("Bridge setup stopped: {e}; rerun `bridge setup` to resume")),
        Ok(rev) => {
            run.op.after = observe::service_view(UNIT);
            let running = run.op.before["state"] == "running";
            let message = format!(
                "Bridge unit owned and enabled at boot for artifact {} ({}); settings revision {rev}{}",
                record["artifact"]["commit"].as_str().unwrap_or("unknown"),
                node_bin.join(BINARY).display(),
                if running { "; the running Bridge uses its binary until its next restart" } else { "; not started" }
            );
            run.finish("final", Some("succeeded"), message)
        }
    }
}

/// Time left before DEADLINE; an error once it has passed.
fn remaining(deadline: Instant) -> Result<Duration, String> {
    deadline
        .checked_duration_since(Instant::now())
        .filter(|left| !left.is_zero())
        .ok_or_else(|| format!("no complete reply within {}s", STATS_DEADLINE.as_secs()))
}

/// Read until EOF, at most LIMIT bytes, and fail once DEADLINE passes, however the reply is paced.
fn read_capped(stream: &mut TcpStream, limit: u64, deadline: Instant) -> Result<Vec<u8>, String> {
    let mut body = Vec::new();
    let mut buf = [0u8; 8192];
    loop {
        let want = (limit.saturating_sub(body.len() as u64)).min(buf.len() as u64) as usize;
        if want == 0 {
            return Ok(body);
        }
        stream.set_read_timeout(Some(remaining(deadline)?)).map_err(|e| e.to_string())?;
        match stream.read(&mut buf[..want]) {
            Ok(0) => return Ok(body),
            Ok(n) => body.extend_from_slice(&buf[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                return Err(format!("no complete reply within {}s", STATS_DEADLINE.as_secs()));
            }
            Err(e) => return Err(format!("read: {e}")),
        }
    }
}

/// GET /api/stats from the Bridge's loopback web listener: its own DTO, unchanged, with source and time.
pub fn stats() -> Value {
    let observed = now_ms();
    let result = (|| -> Result<Value, String> {
        // One deadline for the whole request (review 4907401979): a reply that keeps trickling cannot hold a lifecycle
        // operation past its readiness wait.
        let deadline = Instant::now() + STATS_DEADLINE;
        let addr: SocketAddr = DASHBOARD.parse().map_err(|e| format!("{e}"))?;
        let mut stream = TcpStream::connect_timeout(&addr, Duration::from_secs(2)).map_err(|e| format!("connect {DASHBOARD}: {e}"))?;
        stream.set_write_timeout(Some(remaining(deadline)?)).map_err(|e| e.to_string())?;
        stream
            .write_all(format!("GET /api/stats HTTP/1.1\r\nHost: {DASHBOARD}\r\nConnection: close\r\n\r\n").as_bytes())
            .map_err(|e| e.to_string())?;
        let body = read_capped(&mut stream, STATS_LIMIT, deadline)?;
        let text = String::from_utf8_lossy(&body);
        let (head, payload) = text.split_once("\r\n\r\n").ok_or("no HTTP header")?;
        if head.lines().next().is_none_or(|l| l.split_whitespace().nth(1) != Some("200")) {
            return Err(format!("HTTP status {}", head.lines().next().unwrap_or("")));
        }
        serde_json::from_str(payload).map_err(|e| format!("not JSON: {e}"))
    })();
    match result {
        Ok(dto) => json!({
            "status": "ok", "source": format!("http://{DASHBOARD}/api/stats"), "observed_at": timestamp(observed),
            "observed_at_ms": observed, "dto": dto,
        }),
        Err(e) => unavailable(e),
    }
}

/// The Bridge section of `status`: ownership, unit, settings, binary, Stratum listener and the Bridge's own stats.
pub fn status_view(config: &Config) -> Value {
    let id = instance_id(config);
    let ownership = match ownership(id.as_deref()) {
        Ok(true) => json!("owned"),
        Ok(false) => json!("not_set_up"),
        Err(NotOwned::Foreign(e)) => json!({ "foreign": e }),
        Err(NotOwned::Unavailable(e)) => json!({ "unavailable": e }),
    };
    let service = observe::service_view(UNIT);
    let config_view = view(config, &service);
    let binary = fs::read_to_string(unit_file()).ok().and_then(|t| {
        t.lines().find_map(|l| l.strip_prefix("ExecStart=")).and_then(|l| l.split_whitespace().next()).map(str::to_owned)
    });
    let next_verified = match binary.as_deref().map(Path::new) {
        Some(b) if b.file_name() == Some(BINARY.as_ref()) => verified_binary(b.parent().unwrap_or(Path::new(""))).map(|_| ()),
        Some(b) => Err(format!("{} is not {BINARY}", b.display())),
        None => Err(format!("no ExecStart in {}", unit_file().display())),
    };
    let installed = install::read_record(&config.state_dir).ok().and_then(|r| r["artifact"]["node_bin"].as_str().map(str::to_owned));
    let listen = config_view["fields"]
        .as_array()
        .and_then(|f| f.iter().find(|f| f["key"] == "stratum_listen"))
        .and_then(|f| f["effective"].as_str().or(f["saved"].as_str()).map(str::to_owned));
    let running = service["state"] == "running";
    let listening = match (&listen, running) {
        (Some(l), true) => match (listen_port(l), listening_ports()) {
            (Some(p), Ok(ports)) => Value::from(ports.contains(&p)),
            _ => Value::Null,
        },
        _ => Value::Null,
    };
    json!({
        "unit": UNIT,
        "ownership": ownership,
        "service": service,
        "config": config_view,
        "binary": binary_view(binary, next_verified, installed, running, running_binary(&service)),
        "stratum": { "listen": listen, "listening": listening,
                     "note": "Bridge starts its Stratum listener only after the node reports synced" },
        "stats": if running { stats() } else { unavailable("the Bridge unit is not running") },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded_here() -> BTreeMap<String, String> {
        BTreeMap::from([("LoadState".into(), "loaded".into()), ("FragmentPath".into(), unit_file().display().to_string())])
    }

    /// #127: a Bridge unit that systemd cannot report, or whose file cannot be read, is unavailable, never "not set up";
    /// a foreign one stays foreign.
    #[test]
    fn ownership_separates_absent_foreign_and_unobservable() {
        let absent = || Ok(BTreeMap::from([("LoadState".to_owned(), "not-found".to_owned())]));
        let missing = || Err(std::io::Error::from(std::io::ErrorKind::NotFound));
        let ours = || Ok(format!("{UNIT_MARKER} id-1\n"));
        assert_eq!(ownership_with(absent(), missing(), Some("id-1")), Ok(false));
        assert_eq!(ownership_with(Ok(loaded_here()), ours(), Some("id-1")), Ok(true));
        assert!(matches!(ownership_with(Ok(loaded_here()), ours(), Some("id-2")), Err(NotOwned::Foreign(_))));
        let elsewhere = BTreeMap::from([("LoadState".into(), "loaded".into()), ("FragmentPath".into(), "/lib/systemd/x".into())]);
        assert!(matches!(ownership_with(Ok(elsewhere), missing(), Some("id-1")), Err(NotOwned::Foreign(_))));
        // systemctl failed or timed out: unknown, even though no unit file is visible
        let stuck = ownership_with(Err("systemctl show: timed out after 5000 ms".into()), missing(), Some("id-1"));
        assert_eq!(stuck, Err(NotOwned::Unavailable("systemctl show: timed out after 5000 ms".into())));
        assert!(stuck.unwrap_err().refusal().contains("cannot be observed"));
        let unreadable = ownership_with(absent(), Err(std::io::Error::from(std::io::ErrorKind::PermissionDenied)), Some("id-1"));
        assert!(matches!(unreadable, Err(NotOwned::Unavailable(_))));
    }

    fn fixed_for_test() -> Fixed {
        let config: Config = serde_json::from_str(include_str!("../../config/operator.json")).unwrap();
        fixed(&config).unwrap()
    }

    #[test]
    fn values_are_validated_by_one_rule_set() {
        for (k, v) in [
            ("stratum_listen", "127.0.0.1:5555"),
            ("stratum_listen", "0.0.0.0:3333"),
            ("min_share_diff", "1"),
            ("min_share_diff", "1048576"),
            ("var_diff", "false"),
            ("shares_per_min", "120"),
        ] {
            assert!(validate(k, v).is_ok(), "{k}={v}");
        }
        for (k, v) in [
            ("stratum_listen", "10.0.0.1:5555"),
            ("stratum_listen", ":5555"),
            ("stratum_listen", "0.0.0.0:3030"),
            ("stratum_listen", "127.0.0.1:16610"),
            ("stratum_listen", "127.0.0.1:80"),
            ("stratum_listen", "127.0.0.1:05555"),
            ("min_share_diff", "0"),
            ("min_share_diff", "1048577"),
            ("var_diff", "yes"),
            ("shares_per_min", "0"),
            ("node_rpc", "127.0.0.1:16610"),
        ] {
            assert!(validate(k, v).is_err(), "{k}={v}");
        }
    }

    #[test]
    fn canonical_file_round_trips_and_any_edit_is_invalid() {
        let fixed = fixed_for_test();
        let text = render(&defaults(), &fixed);
        assert_eq!(parse(&text, &fixed).unwrap(), defaults());
        assert!(text.contains("web_dashboard_port: \"127.0.0.1:3030\"") && text.contains("kaspad_address: \"127.0.0.1:16610\""));
        for edited in [
            text.replace("print_stats: false", "print_stats: true"),
            text.replace("127.0.0.1:3030", "0.0.0.0:3030"),
            format!("{text}extra: 1\n"),
            text.replace("min_share_diff: 4096", "min_share_diff: 0"),
            text.replace(&fixed.chain_id, &"0".repeat(64)),
            text.replace(
                "    min_share_diff: 4096\n",
                "    min_share_diff: 4096\n  - stratum_port: \":5556\"\n    min_share_diff: 8\n",
            ),
        ] {
            assert!(parse(&edited, &fixed).is_err(), "accepted {edited}");
        }
    }

    #[test]
    fn changes_reject_unknown_and_fixed_keys_before_any_write() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(parse_changes(&args(&["min_share_diff=2048", "var_diff=false"])).unwrap().len(), 2);
        assert_eq!(parse_changes(&args(&["payout=x"])).unwrap_err().0, 2);
        assert_eq!(parse_changes(&args(&["dashboard_listen=0.0.0.0:3030"])).unwrap_err().0, 3);
        assert_eq!(parse_changes(&args(&["profile=pq-testnet"])).unwrap_err().0, 3);
        assert_eq!(parse_changes(&args(&["min_share_diff=0"])).unwrap_err().0, 2);
        assert_eq!(parse_changes(&args(&["var_diff=true", "var_diff=false"])).unwrap_err().0, 2);
    }

    /// Review 4904905203: after `bridge setup` re-rendered the unit for B while the process still runs A, status reports
    /// next start B, running A and restart_required; it is `current` only when the running image is the next start.
    #[test]
    fn running_and_next_start_binaries_are_reported_separately() {
        let (a, b) = ("/opt/qaspa/node-bin/aaaa", "/opt/qaspa/node-bin/bbbb");
        let next = Some(format!("{b}/stratum-bridge"));
        let running =
            |bin: &str, verified: bool| json!({ "status": "ok", "path": format!("{bin}/stratum-bridge"), "verified": verified });
        let v = binary_view(next.clone(), Ok(()), Some(b.into()), true, running(a, true));
        assert_eq!((v["state"].as_str(), &v["restart_required"]), (Some("restart_required"), &json!(true)), "{v}");
        assert_eq!((&v["path"], &v["matches_installed"]), (&json!(format!("{b}/stratum-bridge")), &json!(true)), "compatible fields");
        assert_eq!(v["next_start"]["path"], v["path"]);
        assert_eq!(v["running"]["path"], format!("{a}/stratum-bridge"));
        let v = binary_view(next.clone(), Ok(()), Some(b.into()), true, running(b, true));
        assert_eq!((v["state"].as_str(), &v["restart_required"]), (Some("current"), &json!(false)));
        let v = binary_view(next.clone(), Ok(()), Some(b.into()), true, running(b, false));
        assert_eq!((v["state"].as_str(), &v["restart_required"]), (Some("unverified"), &Value::Null));
        let v = binary_view(next.clone(), Ok(()), Some(b.into()), true, unavailable("needs administrative access"));
        assert_eq!((v["state"].as_str(), &v["restart_required"]), (Some("unavailable"), &Value::Null));
        let v = binary_view(next.clone(), Err("x".into()), Some(b.into()), false, unavailable("the Bridge unit is not running"));
        assert_eq!(
            (v["state"].as_str(), &v["restart_required"], &v["next_start"]["verified"]),
            (Some("not_running"), &json!(false), &json!(false))
        );
        let v = binary_view(Some(format!("{a}/stratum-bridge")), Ok(()), Some(b.into()), true, running(a, true));
        assert_eq!((v["state"].as_str(), &v["matches_installed"]), (Some("current"), &json!(false)), "not re-rendered yet");
    }

    /// Review 4907401978: a verified running Bridge whose next-start binary fails verification is not told to restart.
    #[test]
    fn unverified_next_start_is_not_a_restart_recommendation() {
        let (a, b) = ("/opt/qaspa/node-bin/aaaa", "/opt/qaspa/node-bin/bbbb");
        let running = json!({ "status": "ok", "path": format!("{a}/stratum-bridge"), "verified": true });
        let missing = Err(format!("{b}/stratum-bridge: No such file or directory"));
        let v = binary_view(Some(format!("{b}/stratum-bridge")), missing, Some(b.into()), true, running);
        assert_eq!((v["state"].as_str(), &v["restart_required"]), (Some("next_start_unverified"), &json!(false)), "{v}");
        assert_eq!(v["next_start"]["verified"], false);
        assert!(v["next_start"]["reason"].as_str().unwrap().contains("No such file"));
    }

    /// Review 4907401979: the stats reply is bounded by one deadline and by its size, however it is paced.
    #[test]
    fn stats_reply_has_a_request_wide_deadline_and_size_cap() {
        use std::net::TcpListener;
        let serve = |chunks: Vec<(Vec<u8>, u64)>| {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = listener.local_addr().unwrap();
            std::thread::spawn(move || {
                let (mut peer, _) = listener.accept().unwrap();
                for (bytes, pause_ms) in chunks {
                    if peer.write_all(&bytes).is_err() {
                        return;
                    }
                    std::thread::sleep(Duration::from_millis(pause_ms));
                }
            });
            TcpStream::connect(addr).unwrap()
        };
        // A complete reply within the deadline.
        let mut stream = serve(vec![(b"HTTP/1.1 200 OK\r\n\r\n{}".to_vec(), 0)]);
        assert_eq!(read_capped(&mut stream, 1 << 10, Instant::now() + Duration::from_secs(5)).unwrap(), b"HTTP/1.1 200 OK\r\n\r\n{}");
        // One byte every 100 ms keeps every single read under any per-read timeout, but not the whole request.
        let mut stream = serve((0..100).map(|_| (b"x".to_vec(), 100)).collect());
        let started = Instant::now();
        let err = read_capped(&mut stream, 1 << 10, Instant::now() + Duration::from_millis(700)).unwrap_err();
        assert!(err.contains("no complete reply"), "{err}");
        assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());
        // The size cap ends the read without waiting for EOF.
        let mut stream = serve(vec![(vec![b'y'; 64], 5000)]);
        assert_eq!(read_capped(&mut stream, 16, Instant::now() + Duration::from_secs(5)).unwrap().len(), 16);
    }

    /// The running observation is the process image: its own image is readable, an absent process is not running.
    #[test]
    fn running_binary_observes_the_process_image() {
        let own = running_binary(&json!({ "state": "running", "main_pid": std::process::id() }));
        if Path::new("/proc/self/exe").exists() {
            assert_eq!(own["status"], "ok", "{own}");
            assert_eq!(own["path"], json!(std::env::current_exe().unwrap()));
            assert_eq!(own["verified"], false, "a test binary is in no node-bin");
        }
        assert_eq!(running_binary(&json!({ "state": "stopped", "main_pid": null }))["status"], "unavailable");
    }

    #[test]
    fn unit_template_is_owned_and_has_one_settings_source() {
        let unit = TEMPLATE.replace("@NODE_BIN@", "/opt/qaspa/node-bin/c").replace("@INSTANCE_ID@", "id-1");
        assert!(unit.lines().any(|l| l == "# qaspa-operator: owned instance id-1"));
        let exec = unit.lines().find(|l| l.starts_with("ExecStart=")).unwrap();
        assert_eq!(exec, "ExecStart=/opt/qaspa/node-bin/c/stratum-bridge --node-mode external --config /run/qaspa-bridge/bridge.yaml");
        assert!(unit.contains("ExecStartPre=/usr/bin/install -m 0444 /etc/qaspa/bridge.yaml /run/qaspa-bridge/bridge.yaml"));
        assert!(!unit.contains("Wants=qaspa-node") && !unit.contains("Requires="), "starting the Bridge never starts a stopped node");
        assert!(!unit.contains("RKSTRATUM_ALLOW_CONFIG_WRITE"), "the Bridge never writes its own config");
    }
}
