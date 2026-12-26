//! `qaspa-operator doctor` for the node and node + Bridge roles (doctor plan, stages D0 and D1): one verdict with the reason and the next action of
//! every check, over the same bounded collection as `status`. Read-only: it creates and changes nothing.
//!
//! The judges are pure functions over `facts`, a JSON document built from the observation. A fact that is missing,
//! `null` or `unavailable` never makes a check `ok`, `info` or `not_applicable` (tested by mutating every dependency).

pub mod catalog;

use crate::collect::{self, Cause, Observation, Source, SourceError, bounded};
use crate::observe::{run_bounded, timestamp};
use crate::{Config, install};
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use tokio::time::Instant;

pub const SCHEMA: &str = "qaspa.doctor.v1";
/// The node's start window: RPC that is not up yet is a warning, not a failure (plan 10.4).
pub const START_WINDOW_S: u64 = 120;
const GIB: u64 = 1 << 30;
/// Below this the node must not run (plan 10.5); the warning is at twice the value.
pub const DISK_FAIL_BYTES: u64 = 2 * GIB;
pub const DISK_WARN_BYTES: u64 = 2 * DISK_FAIL_BYTES;
/// The node ports other than RPC (`install::NODE_PORTS`); RPC is proven by an answer with the right identity.
const OTHER_PORTS: [u16; 2] = [install::NODE_PORTS[1], install::NODE_PORTS[2]];
const PROBE_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Status {
    Ok,
    Info,
    NotApplicable,
    Warn,
    Unavailable,
    Fail,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Info => "info",
            Status::NotApplicable => "not_applicable",
            Status::Warn => "warn",
            Status::Unavailable => "unavailable",
            Status::Fail => "fail",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Check {
    pub id: &'static str,
    pub status: Status,
    pub cause: Option<Cause>,
    pub reason: String,
    /// The catalog key of the next action; none for ok, info and not_applicable.
    pub action: Option<&'static str>,
}

impl Check {
    fn new(id: &'static str, status: Status, reason: impl Into<String>, action: Option<&'static str>) -> Self {
        Check { id, status, cause: None, reason: reason.into(), action }
    }

    fn ok(id: &'static str, reason: impl Into<String>) -> Self {
        Check::new(id, Status::Ok, reason, None)
    }

    fn unavailable(id: &'static str, section: &Value, action: &'static str) -> Self {
        let cause = match section["cause"].as_str() {
            Some("deadline") => Cause::Deadline,
            Some("permission") => Cause::Permission,
            _ => Cause::Error,
        };
        let reason = section["reason"].as_str().unwrap_or("not observed").to_owned();
        Check { id, status: Status::Unavailable, cause: Some(cause), reason, action: Some(action) }
    }
}

/// Every check with the facts it depends on (JSON pointers into `facts`); the completeness test needs the list.
/// A judge: the facts in, one check out.
pub type Judge = fn(&Value) -> Check;

pub const CHECKS: &[(&str, Judge, &[&str])] = &[
    ("node.unit", node_unit, &["/service/status", "/service/state"]),
    ("node.restarts", node_restarts, &["/service/status", "/service/restarts"]),
    ("node.identity", node_identity, &["/chain/status", "/chain/state", "/chain/identity/match"]),
    ("node.sync", node_sync, &["/chain/status", "/chain/state"]),
    ("node.peers", node_peers, &["/chain/status", "/chain/peers/status", "/chain/peers/connected"]),
    ("node.rpc_port", node_rpc_port, &["/chain/status", "/chain/identity/match"]),
    ("node.other_ports", node_other_ports, &["/ports/status", "/ports/node_listening", "/service/status", "/service/state"]),
    ("node.disk", node_disk, &["/disk/status", "/disk/available_bytes"]),
    ("node.binary", node_binary, &["/running/status", "/running/matches_record"]),
    ("node.install", node_install, &["/install/status", "/install/stage"]),
    ("node.operation", node_operation, &["/operation/status", "/operation/latest/state"]),
    ("host.clock", host_clock, &["/clock/status", "/clock/ntp_synchronized"]),
    ("bridge.ownership", bridge_ownership, &["/bridge/status", "/bridge/ownership"]),
    ("bridge.unit", bridge_unit, &["/bridge/status", "/bridge/ownership", "/bridge/service/status", "/bridge/service/state"]),
    ("bridge.binary", bridge_binary, &["/bridge/status", "/bridge/ownership", "/bridge/binary/state"]),
    (
        "bridge.stratum",
        bridge_stratum,
        &[
            "/bridge/status",
            "/bridge/ownership",
            "/bridge/service/status",
            "/bridge/service/state",
            "/bridge/stratum/listen",
            "/bridge_ports/status",
            "/bridge_ports/listening",
        ],
    ),
    ("bridge.workers", bridge_workers, &["/bridge/status", "/bridge/ownership", "/bridge/stats/status", "/bridge/stats/dto/workers"]),
];

fn ok_section(v: &Value) -> bool {
    v["status"] == "ok"
}

fn node_unit(f: &Value) -> Check {
    const ID: &str = "node.unit";
    let svc = &f["service"];
    if !ok_section(svc) {
        return Check::unavailable(ID, svc, "check_systemd");
    }
    match svc["state"].as_str() {
        Some("running") => Check::ok(ID, "running"),
        Some(s @ ("starting" | "stopping")) => Check::new(ID, Status::Warn, s, Some("wait_restart")),
        Some("stopped") => Check::new(ID, Status::Fail, "stopped", Some("start_node")),
        Some("not_installed") => Check::new(ID, Status::Fail, "the node unit is not installed", Some("install_node")),
        Some(s @ ("fault" | "unknown")) => Check::new(ID, Status::Fail, s, Some("inspect_journal")),
        _ => Check::unavailable(ID, &json!({ "reason": "no unit state" }), "check_systemd"),
    }
}

fn node_restarts(f: &Value) -> Check {
    const ID: &str = "node.restarts";
    let svc = &f["service"];
    if !ok_section(svc) {
        return Check::unavailable(ID, svc, "check_systemd");
    }
    match svc["restarts"].as_u64() {
        Some(0) => Check::ok(ID, "no automatic restart since the unit was started"),
        Some(n) => Check::new(ID, Status::Info, format!("{n} automatic restart(s) since the unit was started"), None),
        None => Check::unavailable(ID, &json!({ "reason": "no restart count" }), "check_systemd"),
    }
}

/// Unit state when systemd answered, `None` when it is not known.
fn unit_state(f: &Value) -> Option<&str> {
    ok_section(&f["service"]).then(|| f["service"]["state"].as_str()).flatten()
}

fn chain_answered(f: &Value) -> bool {
    ok_section(&f["chain"]) && matches!(f["chain"]["state"].as_str(), Some("synced" | "syncing" | "identity_mismatch"))
}

fn node_identity(f: &Value) -> Check {
    const ID: &str = "node.identity";
    let chain = &f["chain"];
    if chain_answered(f) {
        return match (chain["state"].as_str(), chain["identity"]["match"].as_bool()) {
            (Some("identity_mismatch"), _) | (_, Some(false)) => Check::new(
                ID,
                Status::Fail,
                chain["identity"]["error"].as_str().unwrap_or("the node serves another chain"),
                Some("wrong_chain_check_profile"),
            ),
            (_, Some(true)) => Check::ok(ID, "the node serves this installation's chain"),
            _ => Check::unavailable(ID, &json!({ "reason": "no identity in the node's answer" }), "check_rpc"),
        };
    }
    let rpc = chain["reason"].as_str().unwrap_or("the node RPC did not answer");
    match unit_state(f) {
        Some("stopped" | "fault" | "not_installed") => {
            Check::unavailable(ID, &json!({ "reason": format!("{rpc}; the node is not running (node.unit)") }), "see_node_unit")
        }
        Some("starting") => Check::new(ID, Status::Warn, format!("{rpc}; the node is starting"), Some("wait_start")),
        Some("running") if f["active_age_s"].as_u64().is_some_and(|age| age < START_WINDOW_S) => {
            Check::new(ID, Status::Warn, format!("{rpc}; the node started less than {START_WINDOW_S} s ago"), Some("wait_start"))
        }
        Some(_) => Check::new(ID, Status::Fail, rpc, Some("check_rpc")),
        None => Check::unavailable(ID, chain, "check_rpc"),
    }
}

fn node_sync(f: &Value) -> Check {
    const ID: &str = "node.sync";
    if !chain_answered(f) {
        return Check::unavailable(ID, &f["chain"], "check_rpc");
    }
    match f["chain"]["state"].as_str() {
        Some("identity_mismatch") => Check::new(
            ID,
            Status::NotApplicable,
            "the node serves another chain (node.identity); its sync state means nothing here",
            None,
        ),
        Some("synced") => Check::ok(ID, "synced"),
        _ => Check::new(ID, Status::Warn, "syncing", Some("wait_for_sync")),
    }
}

fn node_peers(f: &Value) -> Check {
    const ID: &str = "node.peers";
    let peers = &f["chain"]["peers"];
    if !chain_answered(f) {
        return Check::unavailable(ID, &f["chain"], "check_rpc");
    }
    if !ok_section(peers) {
        return Check::unavailable(ID, peers, "check_rpc");
    }
    match peers["connected"].as_u64() {
        Some(0) => Check::new(ID, Status::Warn, "no connected peers", Some("check_peers")),
        Some(n) => Check::ok(ID, format!("{n} connected peer(s)")),
        None => Check::unavailable(ID, &json!({ "reason": "no peer count" }), "check_rpc"),
    }
}

fn node_rpc_port(f: &Value) -> Check {
    const ID: &str = "node.rpc_port";
    if chain_answered(f) && f["chain"]["identity"]["match"] == true {
        Check::ok(ID, "the RPC port answers with this installation's chain")
    } else if chain_answered(f) {
        Check::unavailable(ID, &json!({ "reason": "the RPC port answers for another chain (node.identity)" }), "check_rpc")
    } else {
        Check::unavailable(ID, &f["chain"], "check_rpc")
    }
}

fn node_other_ports(f: &Value) -> Check {
    const ID: &str = "node.other_ports";
    let ports = &f["ports"];
    if !ok_section(ports) {
        let action = if ports["cause"] == "permission" { "rerun_with_sudo" } else { "check_ports" };
        return Check::unavailable(ID, ports, action);
    }
    match unit_state(f) {
        Some("running") => {}
        Some(_) => return Check::unavailable(ID, &json!({ "reason": "the node is not running (node.unit)" }), "see_node_unit"),
        None => return Check::unavailable(ID, &f["service"], "check_systemd"),
    }
    let Some(listening) = ports["node_listening"].as_array() else {
        return Check::unavailable(ID, &json!({ "reason": "no socket list" }), "check_ports");
    };
    let missing: Vec<u16> = OTHER_PORTS.into_iter().filter(|p| !listening.iter().any(|l| l.as_u64() == Some(*p as u64))).collect();
    if missing.is_empty() {
        Check::ok(ID, format!("the node process listens on {OTHER_PORTS:?}"))
    } else {
        Check::new(ID, Status::Fail, format!("the node process does not listen on {missing:?}"), Some("node_port_closed"))
    }
}

fn node_disk(f: &Value) -> Check {
    const ID: &str = "node.disk";
    let disk = &f["disk"];
    if !ok_section(disk) {
        return Check::unavailable(ID, disk, "check_disk");
    }
    let Some(free) = disk["available_bytes"].as_u64() else {
        return Check::unavailable(ID, &json!({ "reason": "no free space value" }), "check_disk");
    };
    let text = format!("{:.1} GiB free", free as f64 / GIB as f64);
    if free < DISK_FAIL_BYTES {
        Check::new(ID, Status::Fail, text, Some("free_disk_appdir"))
    } else if free < DISK_WARN_BYTES {
        Check::new(ID, Status::Warn, text, Some("free_disk_appdir"))
    } else {
        Check::ok(ID, text)
    }
}

fn node_binary(f: &Value) -> Check {
    const ID: &str = "node.binary";
    let run = &f["running"];
    if !ok_section(run) {
        let action = match (run["cause"].as_str(), unit_state(f)) {
            _ if !ok_section(&f["install"]) => "no_install_record",
            (Some("permission"), _) => "rerun_with_sudo",
            (_, Some(s)) if s != "running" => "see_node_unit",
            _ => "recover_binary",
        };
        return Check::unavailable(ID, run, action);
    }
    match run["matches_record"].as_bool() {
        Some(true) => Check::ok(ID, "the running executable is the recorded, verified kaspad"),
        Some(false) => {
            Check::new(ID, Status::Fail, "the running executable is not the recorded, verified kaspad", Some("recover_binary"))
        }
        None => Check::unavailable(ID, &json!({ "reason": "no comparison with the record" }), "recover_binary"),
    }
}

fn node_install(f: &Value) -> Check {
    const ID: &str = "node.install";
    let rec = &f["install"];
    if !ok_section(rec) {
        return Check::unavailable(ID, rec, "no_install_record");
    }
    match rec["stage"].as_str() {
        Some("final") => {}
        Some(stage) => return Check::new(ID, Status::Fail, format!("installation stage {stage}"), Some("resume_install")),
        None => return Check::unavailable(ID, &json!({ "reason": "no installation stage" }), "resume_install"),
    }
    match &rec["update"] {
        Value::Null => Check::ok(ID, "installed, no update in progress"),
        update => match update["stage"].as_str() {
            Some(stage @ ("restoring" | "failed")) => Check::new(ID, Status::Fail, format!("update {stage}"), Some("recover_update")),
            Some(stage) => Check::new(ID, Status::Warn, format!("update in progress ({stage})"), Some("wait_update")),
            None => Check::unavailable(ID, &json!({ "reason": "an update without a stage" }), "recover_update"),
        },
    }
}

fn node_operation(f: &Value) -> Check {
    const ID: &str = "node.operation";
    let op = &f["operation"];
    if !ok_section(op) {
        return Check::unavailable(ID, op, "check_operation_store");
    }
    if op.get("latest").is_some_and(Value::is_null) {
        return Check::ok(ID, "no operation recorded");
    }
    match op["latest"]["state"].as_str() {
        Some("final") => Check::ok(ID, "the last operation is final"),
        Some("pending") => Check::new(ID, Status::Warn, "an operation is pending", Some("wait_operation")),
        Some("uncertain") => Check::new(ID, Status::Fail, "the last operation's outcome is uncertain", Some("see_operation")),
        _ => Check::unavailable(ID, &json!({ "reason": "no operation state" }), "check_operation_store"),
    }
}

fn host_clock(f: &Value) -> Check {
    const ID: &str = "host.clock";
    let clock = &f["clock"];
    match clock["status"].as_str() {
        Some("not_applicable") if clock["container"].as_str().is_some_and(|c| !c.is_empty()) => Check::new(
            ID,
            Status::NotApplicable,
            format!("container ({}): the host owns the clock", clock["container"].as_str().unwrap_or_default()),
            None,
        ),
        Some("ok") => match clock["ntp_synchronized"].as_str() {
            Some("yes") => Check::ok(ID, "NTPSynchronized=yes"),
            Some("no") => Check::new(ID, Status::Warn, "NTPSynchronized=no", Some("check_ntp")),
            _ => Check::unavailable(ID, &json!({ "reason": "no NTPSynchronized value" }), "check_clock_source"),
        },
        _ => Check::unavailable(ID, clock, "check_clock_source"),
    }
}

/// The Bridge checks apply only to an owned Bridge. `None`: go on and judge it. Not set up is the one positive fact for
/// `not_applicable` (plan 2.3); a Bridge that cannot be observed or is not ours leaves the check unavailable.
fn bridge_gate(f: &Value, id: &'static str) -> Option<Check> {
    let bridge = &f["bridge"];
    if !ok_section(bridge) {
        return Some(Check::unavailable(id, bridge, "check_bridge_unit"));
    }
    match &bridge["ownership"] {
        Value::String(o) if o == "owned" => None,
        Value::String(o) if o == "not_set_up" => {
            Some(Check::new(id, Status::NotApplicable, "the Bridge is not set up on this host (node role only)", None))
        }
        _ if id == "bridge.ownership" => None,
        o if o.get("foreign").is_some() => Some(Check::unavailable(
            id,
            &json!({ "reason": "the Bridge unit is not this installation's (bridge.ownership)" }),
            "see_bridge_ownership",
        )),
        _ => Some(Check::unavailable(
            id,
            &json!({ "reason": "whether the Bridge unit is this installation's could not be observed (bridge.ownership)" }),
            "check_bridge_unit",
        )),
    }
}

fn bridge_ownership(f: &Value) -> Check {
    const ID: &str = "bridge.ownership";
    if let Some(c) = bridge_gate(f, ID) {
        return c;
    }
    let ownership = &f["bridge"]["ownership"];
    if ownership == "owned" {
        return Check::ok(ID, "qaspa-bridge.service is this installation's unit");
    }
    if let Some(foreign) = ownership["foreign"].as_str() {
        return Check::new(
            ID,
            Status::Fail,
            format!("qaspa-bridge.service is not this installation's: {foreign}"),
            Some("bridge_foreign"),
        );
    }
    let reason = ownership["unavailable"].as_str().unwrap_or("no ownership answer");
    Check::unavailable(ID, &json!({ "reason": reason }), "check_bridge_unit")
}

/// The Bridge unit's state when systemd answered, `None` when it is not known.
fn bridge_state(f: &Value) -> Option<&str> {
    ok_section(&f["bridge"]["service"]).then(|| f["bridge"]["service"]["state"].as_str()).flatten()
}

/// Why a check that needs a running Bridge cannot be judged; `None` when it runs.
fn bridge_not_running(f: &Value, id: &'static str) -> Option<Check> {
    match bridge_state(f) {
        Some("running") => None,
        Some(_) => Some(Check::unavailable(id, &json!({ "reason": "the Bridge is not running (bridge.unit)" }), "see_bridge_unit")),
        None => Some(Check::unavailable(id, &f["bridge"]["service"], "check_bridge_unit")),
    }
}

fn bridge_unit(f: &Value) -> Check {
    const ID: &str = "bridge.unit";
    if let Some(c) = bridge_gate(f, ID) {
        return c;
    }
    let svc = &f["bridge"]["service"];
    if !ok_section(svc) {
        return Check::unavailable(ID, svc, "check_bridge_unit");
    }
    match svc["state"].as_str() {
        Some("running") => Check::ok(ID, "running"),
        Some(s @ ("starting" | "stopping")) => Check::new(ID, Status::Warn, s, Some("wait_bridge")),
        Some("stopped") => Check::new(ID, Status::Fail, "stopped", Some("start_bridge")),
        Some("not_installed") => Check::new(ID, Status::Fail, "the Bridge unit is missing", Some("setup_bridge")),
        Some(s @ ("fault" | "unknown")) => Check::new(ID, Status::Fail, s, Some("inspect_bridge_journal")),
        _ => Check::unavailable(ID, &json!({ "reason": "no Bridge unit state" }), "check_bridge_unit"),
    }
}

fn bridge_binary(f: &Value) -> Check {
    const ID: &str = "bridge.binary";
    if let Some(c) = bridge_gate(f, ID) {
        return c;
    }
    let binary = &f["bridge"]["binary"];
    match binary["state"].as_str() {
        Some("current") => Check::ok(ID, "the Bridge runs the verified stratum-bridge it will start next"),
        Some("restart_required") => Check::new(
            ID,
            Status::Warn,
            "the Bridge runs a verified binary other than the one it will start next",
            Some("restart_bridge"),
        ),
        Some("next_start_unverified") => Check::new(
            ID,
            Status::Warn,
            binary["next_start"]["reason"].as_str().unwrap_or("the binary the Bridge will start next is not verified"),
            Some("recover_bridge_binary"),
        ),
        Some("unverified") => Check::new(
            ID,
            Status::Fail,
            "the running Bridge is not the sealed stratum-bridge of a node-bin",
            Some("recover_bridge_binary"),
        ),
        Some("not_running") => bridge_not_running(f, ID).unwrap_or_else(|| {
            Check::unavailable(ID, &json!({ "reason": "the Bridge is not running (bridge.unit)" }), "see_bridge_unit")
        }),
        Some("unavailable") => {
            let running = &binary["running"];
            let action = if running["cause"] == "permission" { "rerun_with_sudo" } else { "recover_bridge_binary" };
            Check::unavailable(ID, running, action)
        }
        _ => Check::unavailable(ID, &json!({ "reason": "no Bridge binary state" }), "check_bridge_unit"),
    }
}

fn bridge_stratum(f: &Value) -> Check {
    const ID: &str = "bridge.stratum";
    if let Some(c) = bridge_gate(f, ID).or_else(|| bridge_not_running(f, ID)) {
        return c;
    }
    let listen = f["bridge"]["stratum"]["listen"].as_str();
    let Some(port) = listen.and_then(|l| l.rsplit_once(':')).and_then(|(_, p)| p.parse::<u16>().ok()) else {
        return Check::unavailable(
            ID,
            &json!({ "reason": "no Stratum listen address in the Bridge settings" }),
            "check_bridge_config",
        );
    };
    let ports = &f["bridge_ports"];
    if !ok_section(ports) {
        let action = if ports["cause"] == "permission" { "rerun_with_sudo" } else { "check_ports" };
        return Check::unavailable(ID, ports, action);
    }
    let Some(listening) = ports["listening"].as_array() else {
        return Check::unavailable(ID, &json!({ "reason": "no socket list" }), "check_ports");
    };
    if listening.iter().any(|l| l.as_u64() == Some(port as u64)) {
        return Check::ok(ID, format!("the Bridge process listens on {}", listen.unwrap_or_default()));
    }
    // The Bridge opens Stratum only once the node reports synced (`bridge.rs`): before that it is no fault.
    match (chain_answered(f), f["chain"]["state"].as_str()) {
        (true, Some("synced")) => Check::new(
            ID,
            Status::Fail,
            format!("the node is synced but the Bridge does not listen on {}", listen.unwrap_or_default()),
            Some("stratum_closed"),
        ),
        (true, Some("syncing")) => Check::new(ID, Status::Info, "the Bridge opens Stratum once the node is synced (node.sync)", None),
        _ => Check::unavailable(
            ID,
            &json!({ "reason": "the Bridge does not listen and the node's sync state is not known (node.sync)" }),
            "check_rpc",
        ),
    }
}

fn bridge_workers(f: &Value) -> Check {
    const ID: &str = "bridge.workers";
    if let Some(c) = bridge_gate(f, ID) {
        return c;
    }
    let stats = &f["bridge"]["stats"];
    if !ok_section(stats) {
        return bridge_not_running(f, ID).unwrap_or_else(|| Check::unavailable(ID, stats, "check_bridge_stats"));
    }
    // `workers` are the Stratum workers; the internal CPU miner is reported apart (`internalCpu`).
    match stats["dto"]["workers"].as_array().map(Vec::len) {
        Some(0) => Check::new(ID, Status::Info, "no external Stratum worker is connected", None),
        Some(n) => Check::ok(ID, format!("{n} external Stratum worker(s)")),
        None => Check::unavailable(ID, &json!({ "reason": "no worker list in the Bridge stats" }), "check_bridge_stats"),
    }
}

pub fn judge(facts: &Value) -> Vec<Check> {
    CHECKS.iter().map(|(_, check, _)| check(facts)).collect()
}

/// fail > incomplete (any unavailable) > warn > ok; info and not_applicable do not count (plan 2.3).
pub fn verdict(checks: &[Check]) -> (&'static str, u8) {
    let has = |s: Status| checks.iter().any(|c| c.status == s);
    if has(Status::Fail) {
        ("fail", 11)
    } else if has(Status::Unavailable) {
        ("incomplete", 12)
    } else if has(Status::Warn) {
        ("warn", 10)
    } else {
        ("ok", 0)
    }
}

/// A source error as a fact section.
fn error_section(e: &SourceError) -> Value {
    json!({ "status": "unavailable", "cause": e.cause.as_str(), "reason": e.reason })
}

fn section(source: &Source) -> Value {
    match source {
        Ok(v) => v.clone(),
        Err(e) => error_section(e),
    }
}

/// The facts the judges read, from the observation and the doctor-only probes.
pub fn facts(obs: &Observation, root: bool, ports: Value, bridge_ports: Value, clock: Value) -> Value {
    let mut service = section(&obs.service);
    if let Err(e) = &obs.unit {
        service = error_section(e);
    }
    let mut running = section(&obs.running);
    if !ok_section(&running) && !root && service["state"] == "running" {
        running["cause"] = "permission".into();
    }
    let operation = match section(&obs.operation) {
        v if v.is_null() => json!({ "status": "ok", "latest": null }),
        v if v["status"] == "unavailable" => v,
        v => json!({ "status": "ok", "latest": v }),
    };
    let mut bridge = section(&obs.bridge);
    if bridge.is_object() && bridge.get("status").is_none() {
        bridge["status"] = "ok".into();
    }
    if !root
        && bridge["service"]["state"] == "running"
        && let Some(running) = bridge.pointer_mut("/binary/running").and_then(Value::as_object_mut)
        && running.get("status").and_then(Value::as_str) != Some("ok")
    {
        running.insert("cause".into(), "permission".into());
    }
    let active_age_s = obs.unit.as_ref().ok().and_then(|u| u.get("ActiveEnterTimestampMonotonic")).and_then(|v| active_age(v));
    json!({
        "service": service,
        "active_age_s": active_age_s,
        "chain": section(&obs.chain),
        "disk": section(&obs.disk),
        "install": section(&obs.install),
        "running": running,
        "operation": operation,
        "ports": ports,
        "bridge": bridge,
        "bridge_ports": bridge_ports,
        "clock": clock,
    })
}

/// Seconds since the unit became active, from systemd's monotonic microseconds.
fn active_age(monotonic_us: &str) -> Option<u64> {
    let since = monotonic_us.parse::<u64>().ok().filter(|us| *us > 0)?;
    // SAFETY: clock_gettime writes into the zeroed struct we own.
    let mut now: libc::timespec = unsafe { std::mem::zeroed() };
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) } != 0 {
        return None;
    }
    let now_us = now.tv_sec as u64 * 1_000_000 + now.tv_nsec as u64 / 1_000;
    Some(now_us.saturating_sub(since) / 1_000_000)
}

/// The listening ports of the node's and the Bridge's main process, from one read of the port table. Needs root: a
/// process's descriptors are not readable otherwise.
fn ports_probe(root: bool, node_pid: Option<u64>, bridge_pid: Option<u64>) -> (Value, Value) {
    if !root {
        let denied = json!({ "status": "unavailable", "cause": "permission",
                             "reason": "which process owns a socket is visible only with administrative access" });
        return (denied.clone(), denied);
    }
    let sockets = match install::listening_sockets() {
        Ok(sockets) => sockets,
        Err(e) => {
            let unreadable = json!({ "status": "unavailable", "cause": "error", "reason": e });
            return (unreadable.clone(), unreadable);
        }
    };
    let node = process_ports(&sockets, node_pid);
    let node = match node.get("listening") {
        Some(l) => json!({ "status": "ok", "node_listening": l }),
        None => node,
    };
    (node, process_ports(&sockets, bridge_pid))
}

/// The ports among `sockets` that the process holds; none without a process.
fn process_ports(sockets: &[(u16, u64)], main_pid: Option<u64>) -> Value {
    let Some(pid) = main_pid else {
        return json!({ "status": "ok", "listening": [] });
    };
    let fd_dir = format!("/proc/{pid}/fd");
    let inodes: Vec<u64> = match std::fs::read_dir(&fd_dir) {
        Ok(entries) => entries
            .filter_map(|e| std::fs::read_link(e.ok()?.path()).ok())
            .filter_map(|l| l.to_str()?.strip_prefix("socket:[")?.strip_suffix(']')?.parse().ok())
            .collect(),
        Err(e) => return json!({ "status": "unavailable", "cause": "error", "reason": format!("{fd_dir}: {e}") }),
    };
    let mut listening: Vec<u16> = sockets.iter().filter(|(_, inode)| inodes.contains(inode)).map(|(p, _)| *p).collect();
    listening.sort_unstable();
    listening.dedup();
    json!({ "status": "ok", "listening": listening })
}

/// `host.clock`: not applicable in a container, otherwise NTPSynchronized from timedatectl (plan 2.3).
fn clock_probe() -> Value {
    let mut detect = Command::new("systemd-detect-virt");
    detect.arg("--container");
    let container = match run_bounded(detect, PROBE_TIMEOUT) {
        Ok(name) if !name.trim().is_empty() && name.trim() != "none" => Some(name.trim().to_owned()),
        _ => ["/.dockerenv", "/run/.containerenv"].iter().find(|m| Path::new(m).exists()).map(|m| format!("marker {m}")),
    };
    if let Some(container) = container {
        return json!({ "status": "not_applicable", "container": container });
    }
    let mut show = Command::new("timedatectl");
    show.args(["show", "--property", "NTPSynchronized", "--value"]);
    match run_bounded(show, PROBE_TIMEOUT) {
        Ok(value) => json!({ "status": "ok", "ntp_synchronized": value.trim() }),
        Err(e) => json!({ "status": "unavailable", "cause": "error", "reason": format!("timedatectl: {e}") }),
    }
}

/// Masks secrets in text: URL userinfo, and the values of the password, sslpassword and passfile parameters, quoted
/// libpq values included (plan §5). The same rules and test vectors as the services bundle (contract fixture
/// `redaction.json`). JSON output is masked value by value (`redact_json`), so it stays valid JSON.
pub fn redact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("://") {
        let (head, tail) = rest.split_at(at + 3);
        out.push_str(head);
        let end = tail.find(|c: char| c == '/' || c == '?' || c == '#' || c == '"' || c.is_whitespace()).unwrap_or(tail.len());
        match tail[..end].rfind('@') {
            Some(userinfo) => {
                out.push_str("***");
                rest = &tail[userinfo..];
            }
            None => rest = tail,
        }
    }
    out.push_str(rest);
    for key in ["sslpassword", "password", "passfile"] {
        out = mask_values(&out, key);
    }
    out
}

/// Every string in the value, masked by `redact`; keys and structure are kept.
pub fn redact_json(value: &Value) -> Value {
    match value {
        Value::String(s) => Value::String(redact(s)),
        Value::Array(items) => Value::Array(items.iter().map(redact_json).collect()),
        Value::Object(map) => Value::Object(map.iter().map(|(k, v)| (k.clone(), redact_json(v))).collect()),
        other => other.clone(),
    }
}

/// Masks the value of each `key = value` (libpq allows spaces around `=`, and a value in single quotes with `\'` and
/// `\\` escapes) and of each `key=value` URL parameter. An unterminated quoted value is masked to the end.
fn mask_values(text: &str, key: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(key) {
        // `password` inside `sslpassword` is the same parameter, masked by its own key.
        let part_of_longer = rest[..at].chars().last().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        let after_key = &rest[at + key.len()..];
        let spaced = after_key.trim_start_matches([' ', '\t']);
        let Some(value) = spaced.strip_prefix('=').filter(|_| !part_of_longer) else {
            out.push_str(&rest[..at + key.len()]);
            rest = after_key;
            continue;
        };
        let value = value.trim_start_matches([' ', '\t']);
        out.push_str(&rest[..rest.len() - value.len()]);
        let end = match value.strip_prefix('\'') {
            Some(quoted) => {
                let mut escaped = false;
                quoted
                    .char_indices()
                    .find(|&(_, c)| {
                        let closes = c == '\'' && !escaped;
                        escaped = c == '\\' && !escaped;
                        closes
                    })
                    .map_or(value.len(), |(i, _)| i + 2)
            }
            None => value.find(|c: char| c == '&' || c == '"' || c == '\'' || c.is_whitespace()).unwrap_or(value.len()),
        };
        if end > 0 {
            out.push_str("***");
        }
        rest = &value[end..];
    }
    out.push_str(rest);
    out
}

pub struct Report {
    pub verdict: &'static str,
    pub code: u8,
    pub json: Value,
}

pub fn report(config: &Config, obs: &Observation, facts: &Value, started: std::time::Instant) -> Report {
    let checks = judge(facts);
    let (verdict, code) = verdict(&checks);
    let rows: Vec<Value> = checks
        .iter()
        .map(|c| {
            let (next_action, doc) =
                c.action.and_then(catalog::action).map(|(t, d)| (Value::from(t), Value::from(d))).unwrap_or_default();
            json!({ "id": c.id, "status": c.status.as_str(), "cause": c.cause.map(Cause::as_str), "reason": c.reason,
                    "next_action": next_action, "doc": doc })
        })
        .collect();
    let json = json!({
        "schema": SCHEMA,
        "tool": format!("qaspa-operator {}", env!("CARGO_PKG_VERSION")),
        "observed_at": timestamp(obs.observed_ms),
        "deadline_ms": collect::DEADLINE.as_millis() as u64,
        "elapsed_ms": started.elapsed().as_millis() as u64,
        "verdict": verdict,
        "checks": rows,
        "observation": crate::status_from(config, obs),
    });
    Report { verdict, code, json }
}

/// Keep observation text on one terminal line without changing printable text.
fn terminal_reason(reason: &str) -> String {
    let mut escaped = String::with_capacity(reason.len());
    for c in reason.chars() {
        if c.is_control() || matches!(c, '\u{2028}' | '\u{2029}') {
            escaped.extend(c.escape_debug());
        } else {
            escaped.push(c);
        }
    }
    escaped
}

/// Text for a terminal: one line per check, the next action under it, the verdict last.
pub fn text(report: &Report) -> String {
    let mut out = String::new();
    for c in &report.json["checks"].as_array().cloned().unwrap_or_default() {
        let status = c["status"].as_str().unwrap_or_default().to_uppercase();
        out.push_str(&format!(
            "{status:<15} {:<18} {}\n",
            c["id"].as_str().unwrap_or_default(),
            terminal_reason(c["reason"].as_str().unwrap_or_default())
        ));
        if let Some(action) = c["next_action"].as_str() {
            out.push_str(&format!("{:<15} {:<18} → {action} ({})\n", "", "", c["doc"].as_str().unwrap_or_default()));
        }
    }
    out.push_str(&format!("doctor: {} (exit {})", report.verdict, report.code));
    out
}

/// The command: collect within the deadline, judge, print. Returns the text to print and the exit code.
pub async fn doctor(config: &Config, as_json: bool) -> (String, u8) {
    let started = std::time::Instant::now();
    let deadline = Instant::now() + collect::DEADLINE;
    let root = crate::is_root();
    let clock = bounded(deadline, "host clock", clock_probe);
    let (obs, clock) = tokio::join!(collect::collect(config, deadline), clock);
    let main_pid = obs.service.as_ref().ok().and_then(|s| s["main_pid"].as_u64());
    let bridge_pid = obs.bridge.as_ref().ok().and_then(|b| b["service"]["main_pid"].as_u64());
    let ports = bounded(deadline, "port table", move || ports_probe(root, main_pid, bridge_pid)).await;
    let (ports, bridge_ports) = match ports {
        Ok(both) => both,
        Err(e) => (error_section(&e), error_section(&e)),
    };
    let section = |r: Result<Value, SourceError>| r.unwrap_or_else(|e| error_section(&e));
    let facts = facts(&obs, root, ports, bridge_ports, section(clock));
    let report = report(config, &obs, &facts, started);
    let report = Report { json: redact_json(&report.json), ..report };
    let printed = if as_json { report.json.to_string() } else { text(&report) };
    (printed, report.code)
}

#[cfg(test)]
mod tests;
