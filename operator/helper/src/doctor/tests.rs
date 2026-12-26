use super::*;
use crate::collect::{Observation, SourceError};
use std::collections::BTreeMap;

const CONTRACT: &str = include_str!("../../../../docs/product/contracts/doctor.v1.schema.json");
const EXAMPLE: &str = include_str!("../../../../docs/product/contracts/doctor.v1/example-incomplete.json");
const REDACTION: &str = include_str!("../../../../docs/product/contracts/doctor.v1/redaction.json");
const OPERATOR_RUNBOOK: &str = include_str!("../../../RUNBOOK.md");

/// A healthy node seen with administrative access.
fn healthy() -> Value {
    json!({
        "service": { "status": "ok", "state": "running", "restarts": 0, "main_pid": 100 },
        "active_age_s": 3600,
        "chain": { "status": "ok", "state": "synced", "identity": { "match": true, "error": null },
                   "peers": { "status": "ok", "connected": 3 } },
        "disk": { "status": "ok", "available_bytes": 50u64 << 30 },
        "install": { "status": "ok", "stage": "final", "update": null },
        "running": { "status": "ok", "matches_record": true },
        "operation": { "status": "ok", "latest": { "state": "final" } },
        "ports": { "status": "ok", "node_listening": [16610, 16611, 17610] },
        "bridge": {
            "status": "ok",
            "ownership": "owned",
            "service": { "status": "ok", "state": "running", "main_pid": 200 },
            "binary": { "state": "current", "running": { "status": "ok", "verified": true } },
            "stratum": { "listen": "127.0.0.1:5555", "listening": true },
            "stats": { "status": "ok", "dto": { "workers": [{ "worker": "rig-1" }], "internalCpu": null } },
        },
        "bridge_ports": { "status": "ok", "listening": [3030, 5555] },
        "clock": { "status": "ok", "ntp_synchronized": "yes" },
    })
}

/// The node role alone: the Bridge was never set up.
fn node_only() -> Value {
    with(
        healthy(),
        "/bridge",
        json!({ "status": "ok", "ownership": "not_set_up", "service": { "status": "ok", "state": "not_installed" } }),
    )
}

fn with(mut facts: Value, pointer: &str, value: Value) -> Value {
    *facts.pointer_mut(pointer).unwrap_or_else(|| panic!("{pointer}")) = value;
    facts
}

fn check(facts: &Value, id: &str) -> Check {
    judge(facts).into_iter().find(|c| c.id == id).unwrap()
}

fn status_of(facts: &Value, id: &str) -> Status {
    check(facts, id).status
}

#[test]
fn a_healthy_node_is_ok_with_exit_0() {
    let checks = judge(&healthy());
    assert!(checks.iter().all(|c| c.status == Status::Ok), "{checks:#?}");
    assert_eq!(verdict(&checks), ("ok", 0));
    assert_eq!(checks.len(), CHECKS.len());
}

/// Each check's statuses from the catalog table (plan §3.1), one fixture per row.
#[test]
fn every_check_reaches_its_statuses() {
    let h = healthy;
    let unavailable = json!({ "status": "unavailable", "reason": "x" });
    let cases: Vec<(&str, Value, Status, Option<&str>)> = vec![
        ("node.unit", with(h(), "/service/state", json!("starting")), Status::Warn, Some("wait_restart")),
        ("node.unit", with(h(), "/service/state", json!("stopped")), Status::Fail, Some("start_node")),
        ("node.unit", with(h(), "/service/state", json!("fault")), Status::Fail, Some("inspect_journal")),
        ("node.unit", with(h(), "/service/state", json!("not_installed")), Status::Fail, Some("install_node")),
        ("node.unit", with(h(), "/service", unavailable.clone()), Status::Unavailable, Some("check_systemd")),
        ("node.restarts", with(h(), "/service/restarts", json!(2)), Status::Info, None),
        ("node.identity", with(h(), "/chain/state", json!("identity_mismatch")), Status::Fail, Some("wrong_chain_check_profile")),
        ("node.identity", with(h(), "/chain/identity/match", json!(false)), Status::Fail, Some("wrong_chain_check_profile")),
        ("node.identity", with(h(), "/chain", unavailable.clone()), Status::Fail, Some("check_rpc")),
        (
            "node.identity",
            with(with(h(), "/chain", unavailable.clone()), "/active_age_s", json!(30)),
            Status::Warn,
            Some("wait_start"),
        ),
        (
            "node.identity",
            with(with(h(), "/chain", unavailable.clone()), "/service/state", json!("starting")),
            Status::Warn,
            Some("wait_start"),
        ),
        (
            "node.identity",
            with(with(h(), "/chain", unavailable.clone()), "/service/state", json!("stopped")),
            Status::Unavailable,
            Some("see_node_unit"),
        ),
        ("node.sync", with(h(), "/chain/state", json!("syncing")), Status::Warn, Some("wait_for_sync")),
        ("node.sync", with(h(), "/chain/state", json!("identity_mismatch")), Status::NotApplicable, None),
        ("node.peers", with(h(), "/chain/peers/connected", json!(0)), Status::Warn, Some("check_peers")),
        ("node.rpc_port", with(h(), "/chain", unavailable.clone()), Status::Unavailable, Some("check_rpc")),
        ("node.other_ports", with(h(), "/ports/node_listening", json!([16610, 16611])), Status::Fail, Some("node_port_closed")),
        (
            "node.other_ports",
            with(h(), "/ports", json!({ "status": "unavailable", "cause": "permission", "reason": "x" })),
            Status::Unavailable,
            Some("rerun_with_sudo"),
        ),
        ("node.disk", with(h(), "/disk/available_bytes", json!(3u64 << 30)), Status::Warn, Some("free_disk_appdir")),
        ("node.disk", with(h(), "/disk/available_bytes", json!(1u64 << 30)), Status::Fail, Some("free_disk_appdir")),
        ("node.binary", with(h(), "/running/matches_record", json!(false)), Status::Fail, Some("recover_binary")),
        (
            "node.binary",
            with(h(), "/running", json!({ "status": "unavailable", "cause": "permission", "reason": "x" })),
            Status::Unavailable,
            Some("rerun_with_sudo"),
        ),
        ("node.install", with(h(), "/install/stage", json!("placed")), Status::Fail, Some("resume_install")),
        ("node.install", with(h(), "/install", unavailable.clone()), Status::Unavailable, Some("no_install_record")),
        (
            "node.binary",
            with(with(h(), "/install", unavailable.clone()), "/running", unavailable.clone()),
            Status::Unavailable,
            Some("no_install_record"),
        ),
        ("node.install", with(h(), "/install/update", json!({ "stage": "switching" })), Status::Warn, Some("wait_update")),
        ("node.install", with(h(), "/install/update", json!({ "stage": "restoring" })), Status::Fail, Some("recover_update")),
        ("node.install", with(h(), "/install/update", json!({ "stage": "failed" })), Status::Fail, Some("recover_update")),
        ("node.operation", with(h(), "/operation/latest", Value::Null), Status::Ok, None),
        ("node.operation", with(h(), "/operation/latest/state", json!("pending")), Status::Warn, Some("wait_operation")),
        ("node.operation", with(h(), "/operation/latest/state", json!("uncertain")), Status::Fail, Some("see_operation")),
        ("host.clock", with(h(), "/clock/ntp_synchronized", json!("no")), Status::Warn, Some("check_ntp")),
        ("host.clock", with(h(), "/clock", json!({ "status": "not_applicable", "container": "docker" })), Status::NotApplicable, None),
        (
            "host.clock",
            with(h(), "/clock", json!({ "status": "unavailable", "cause": "error", "reason": "timedatectl: cannot run" })),
            Status::Unavailable,
            Some("check_clock_source"),
        ),
        ("bridge.ownership", with(h(), "/bridge/ownership", json!({ "foreign": "no marker" })), Status::Fail, Some("bridge_foreign")),
        (
            "bridge.ownership",
            with(h(), "/bridge/ownership", json!({ "unavailable": "systemctl show: timed out" })),
            Status::Unavailable,
            Some("check_bridge_unit"),
        ),
        ("bridge.ownership", with(h(), "/bridge", unavailable.clone()), Status::Unavailable, Some("check_bridge_unit")),
        ("bridge.ownership", node_only(), Status::NotApplicable, None),
        (
            "bridge.unit",
            with(h(), "/bridge/ownership", json!({ "foreign": "no marker" })),
            Status::Unavailable,
            Some("see_bridge_ownership"),
        ),
        (
            "bridge.unit",
            with(h(), "/bridge/ownership", json!({ "unavailable": "systemctl show: timed out" })),
            Status::Unavailable,
            Some("check_bridge_unit"),
        ),
        ("bridge.unit", with(h(), "/bridge/service/state", json!("starting")), Status::Warn, Some("wait_bridge")),
        ("bridge.unit", with(h(), "/bridge/service/state", json!("stopped")), Status::Fail, Some("start_bridge")),
        ("bridge.unit", with(h(), "/bridge/service/state", json!("fault")), Status::Fail, Some("inspect_bridge_journal")),
        ("bridge.unit", with(h(), "/bridge/service/state", json!("not_installed")), Status::Fail, Some("setup_bridge")),
        ("bridge.unit", with(h(), "/bridge/service", unavailable.clone()), Status::Unavailable, Some("check_bridge_unit")),
        ("bridge.binary", with(h(), "/bridge/binary/state", json!("restart_required")), Status::Warn, Some("restart_bridge")),
        (
            "bridge.binary",
            with(h(), "/bridge/binary/state", json!("next_start_unverified")),
            Status::Warn,
            Some("recover_bridge_binary"),
        ),
        ("bridge.binary", with(h(), "/bridge/binary/state", json!("unverified")), Status::Fail, Some("recover_bridge_binary")),
        (
            "bridge.binary",
            with(
                with(h(), "/bridge/binary/state", json!("unavailable")),
                "/bridge/binary/running",
                json!({ "status": "unavailable", "cause": "permission", "reason": "x" }),
            ),
            Status::Unavailable,
            Some("rerun_with_sudo"),
        ),
        (
            "bridge.binary",
            with(with(h(), "/bridge/binary/state", json!("not_running")), "/bridge/service/state", json!("stopped")),
            Status::Unavailable,
            Some("see_bridge_unit"),
        ),
        ("bridge.stratum", with(h(), "/bridge_ports/listening", json!([3030])), Status::Fail, Some("stratum_closed")),
        (
            "bridge.stratum",
            with(with(h(), "/bridge_ports/listening", json!([3030])), "/chain/state", json!("syncing")),
            Status::Info,
            None,
        ),
        (
            "bridge.stratum",
            with(with(h(), "/bridge_ports/listening", json!([3030])), "/chain", unavailable.clone()),
            Status::Unavailable,
            Some("check_rpc"),
        ),
        (
            "bridge.stratum",
            with(h(), "/bridge_ports", json!({ "status": "unavailable", "cause": "permission", "reason": "x" })),
            Status::Unavailable,
            Some("rerun_with_sudo"),
        ),
        ("bridge.stratum", with(h(), "/bridge_ports", unavailable.clone()), Status::Unavailable, Some("check_ports")),
        ("bridge.stratum", with(h(), "/bridge/stratum/listen", Value::Null), Status::Unavailable, Some("check_bridge_config")),
        ("bridge.stratum", with(h(), "/bridge/service/state", json!("stopped")), Status::Unavailable, Some("see_bridge_unit")),
        ("bridge.workers", with(h(), "/bridge/stats/dto/workers", json!([])), Status::Info, None),
        ("bridge.workers", with(h(), "/bridge/stats", unavailable.clone()), Status::Unavailable, Some("check_bridge_stats")),
        (
            "bridge.workers",
            with(with(h(), "/bridge/stats", unavailable.clone()), "/bridge/service/state", json!("stopped")),
            Status::Unavailable,
            Some("see_bridge_unit"),
        ),
    ];
    for (id, facts, status, action) in cases {
        let c = check(&facts, id);
        assert_eq!((c.status, c.action), (status, action), "{id}: {c:?}");
        assert_eq!(c.cause.is_some(), status == Status::Unavailable, "{id}: cause only for unavailable");
    }
}

/// Plan §6: for every dependency of every check, a missing, null or unavailable fact never leaves the check ok, info or
/// not_applicable, and the verdict is never ok.
#[test]
fn unknown_is_never_ok() {
    let mutations = [None, Some(Value::Null), Some(json!({ "status": "unavailable", "reason": "x" })), Some(json!("garbage"))];
    for (id, judge_one, deps) in CHECKS {
        assert!(!deps.is_empty(), "{id} declares no facts it depends on");
        assert_eq!(judge_one(&healthy()).status, Status::Ok, "{id} on the healthy fixture");
        for dep in *deps {
            for mutation in &mutations {
                let mut facts = healthy();
                let (parent, key) = dep.rsplit_once('/').unwrap();
                let parent = facts.pointer_mut(if parent.is_empty() { "" } else { parent }).unwrap().as_object_mut().unwrap();
                match mutation {
                    None => drop(parent.remove(key)),
                    Some(v) => drop(parent.insert(key.to_owned(), v.clone())),
                }
                let c = judge_one(&facts);
                assert!(
                    !matches!(c.status, Status::Ok | Status::Info | Status::NotApplicable),
                    "{id}: {dep} = {mutation:?} gave {:?}",
                    c.status
                );
                assert_ne!(verdict(&judge(&facts)).0, "ok", "{id}: {dep} = {mutation:?}");
            }
        }
    }
}

/// `not_applicable` only from its positive fact (plan 2.3): a container for host.clock, a mismatched chain for node.sync.
#[test]
fn not_applicable_only_from_its_fact() {
    let empty_container = with(healthy(), "/clock", json!({ "status": "not_applicable", "container": "" }));
    assert_eq!(status_of(&empty_container, "host.clock"), Status::Unavailable);
    let no_container = with(healthy(), "/clock", json!({ "status": "not_applicable" }));
    assert_eq!(status_of(&no_container, "host.clock"), Status::Unavailable);
    // syncing or unanswered chains are never not_applicable for node.sync
    for state in ["syncing", "unavailable"] {
        assert_ne!(status_of(&with(healthy(), "/chain/state", json!(state)), "node.sync"), Status::NotApplicable);
    }
    // bridge.*: only a Bridge that is not set up; a foreign, unobservable or unknown ownership never
    let bridge_ids = ["bridge.ownership", "bridge.unit", "bridge.binary", "bridge.stratum", "bridge.workers"];
    let checks = judge(&node_only());
    for id in bridge_ids {
        assert_eq!(checks.iter().find(|c| c.id == id).unwrap().status, Status::NotApplicable, "{id}");
    }
    assert_eq!(verdict(&checks), ("ok", 0), "a node without a Bridge is healthy");
    for ownership in [json!({ "foreign": "x" }), json!({ "unavailable": "x" }), json!("garbage"), Value::Null] {
        let facts = with(healthy(), "/bridge/ownership", ownership.clone());
        for id in bridge_ids {
            assert_ne!(status_of(&facts, id), Status::NotApplicable, "{id} with ownership {ownership}");
        }
    }
}

/// Plan 10.7: no external worker is shown as info and does not change the verdict; the internal CPU miner is no worker.
#[test]
fn no_external_worker_is_info() {
    let facts = with(healthy(), "/bridge/stats/dto", json!({ "workers": [], "internalCpu": { "blocksAccepted": 3 } }));
    assert_eq!(check(&facts, "bridge.workers").status, Status::Info);
    assert_eq!(verdict(&judge(&facts)), ("ok", 0));
}

#[test]
fn verdicts_and_exit_codes() {
    let c = |status| Check { id: "node.unit", status, cause: None, reason: "r".into(), action: None };
    assert_eq!(verdict(&[c(Status::Ok), c(Status::Info), c(Status::NotApplicable)]), ("ok", 0));
    assert_eq!(verdict(&[c(Status::Ok), c(Status::Warn)]), ("warn", 10));
    assert_eq!(verdict(&[c(Status::Warn), c(Status::Unavailable)]), ("incomplete", 12));
    assert_eq!(verdict(&[c(Status::Unavailable), c(Status::Fail)]), ("fail", 11));
}

/// Every action a judge can name resolves to text and a runbook section that exists; ok, info and not_applicable name
/// none (plan §4).
#[test]
fn the_catalog_is_complete_and_its_sections_exist() {
    for (key, text, section) in catalog::ACTIONS {
        assert!(!text.is_empty(), "{key}");
        let number = section.trim_start_matches('§');
        assert!(
            OPERATOR_RUNBOOK.lines().any(|l| l.starts_with(&format!("## {number}. "))),
            "{key}: {section} not in operator/RUNBOOK.md"
        );
    }
    let mut fixtures = vec![healthy()];
    for (_, _, deps) in CHECKS {
        for dep in *deps {
            fixtures.push(with(healthy(), dep, json!({ "status": "unavailable", "reason": "x" })));
            fixtures.push(with(healthy(), dep, Value::Null));
        }
    }
    for facts in &fixtures {
        for c in judge(facts) {
            match c.status {
                Status::Ok | Status::Info | Status::NotApplicable => assert!(c.action.is_none(), "{c:?}"),
                _ => {
                    let key = c.action.unwrap_or_else(|| panic!("{c:?} has no next action"));
                    assert!(catalog::action(key).is_some(), "{key} is not in the catalog");
                }
            }
        }
    }
    for key in ["check_ntp", "check_clock_source"] {
        assert!(catalog::action(key).is_some_and(|(t, _)| !t.is_empty()), "{key} from host_clock.json");
    }
}

#[test]
fn redaction_follows_the_shared_vectors() {
    let vectors: Value = serde_json::from_str(REDACTION).unwrap();
    for case in vectors["cases"].as_array().unwrap() {
        assert_eq!(redact(case["in"].as_str().unwrap()), case["out"].as_str().unwrap());
    }
}

/// Review 4991712784: a quoted libpq value (spaces, escaped and double quotes) is masked in both outputs, and the JSON
/// output stays valid JSON.
#[test]
fn quoted_secrets_are_masked_and_json_stays_valid() {
    let secret = r#"host=db password='s3 "cr" \'et' sslpassword = 'k y' dbname=qaspa"#;
    let mut obs = observation(json!({ "status": "ok", "state": "running", "restarts": 0 }));
    obs.chain = Err(SourceError::error(secret));
    let facts = with(healthy(), "/chain", json!({ "status": "unavailable", "cause": "error", "reason": secret }));
    let report = report(&test_config(), &obs, &facts, std::time::Instant::now());
    assert!(report.json.to_string().contains("k y"), "the secret reaches the report before masking");
    let masked = redact_json(&report.json);
    let printed = masked.to_string();
    let parsed: Value = serde_json::from_str(&printed).expect("valid JSON");
    assert_eq!(parsed, masked);
    let text = redact(&text(&Report { json: masked, ..report }));
    for out in [&printed, &text] {
        for leaked in ["s3", "cr", "et'", "k y"] {
            assert!(!out.contains(leaked), "{leaked} in {out}");
        }
    }
    assert!(printed.contains("password=*** sslpassword = *** dbname=qaspa"), "{printed}");
}

/// The subset of JSON Schema the contract uses: const, enum, type, required, additionalProperties false, properties,
/// items, minItems, minLength, minimum, pattern (only its prefix alternatives).
fn validate(schema: &Value, value: &Value, at: &str) -> Vec<String> {
    let mut errors = Vec::new();
    if let Some(c) = schema.get("const")
        && c != value
    {
        errors.push(format!("{at}: not {c}"));
    }
    if let Some(choices) = schema["enum"].as_array()
        && !choices.contains(value)
    {
        errors.push(format!("{at}: {value} not in {choices:?}"));
    }
    if let Some(types) = schema.get("type") {
        let types: Vec<&str> = match types {
            Value::String(t) => vec![t.as_str()],
            Value::Array(ts) => ts.iter().filter_map(Value::as_str).collect(),
            _ => vec![],
        };
        let actual = match value {
            Value::Null => "null",
            Value::Bool(_) => "boolean",
            Value::Number(n) if n.is_u64() || n.is_i64() => "integer",
            Value::Number(_) => "number",
            Value::String(_) => "string",
            Value::Array(_) => "array",
            Value::Object(_) => "object",
        };
        if !types.contains(&actual) {
            errors.push(format!("{at}: {actual} is not {types:?}"));
        }
    }
    if let (Some(min), Some(s)) = (schema["minLength"].as_u64(), value.as_str())
        && (s.chars().count() as u64) < min
    {
        errors.push(format!("{at}: shorter than {min}"));
    }
    if let (Some(min), Some(n)) = (schema["minimum"].as_i64(), value.as_i64())
        && n < min
    {
        errors.push(format!("{at}: below {min}"));
    }
    if let (Some(pattern), Some(s)) = (schema["pattern"].as_str(), value.as_str()) {
        let prefixes = pattern.trim_start_matches("^(").split(')').next().unwrap_or_default();
        if !prefixes.split('|').any(|p| s.starts_with(&format!("{p}."))) {
            errors.push(format!("{at}: {s} does not match {pattern}"));
        }
    }
    if let Some(object) = value.as_object() {
        for key in schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if !object.contains_key(key) {
                errors.push(format!("{at}: missing {key}"));
            }
        }
        for (key, item) in object {
            match schema["properties"].get(key) {
                Some(sub) => errors.extend(validate(sub, item, &format!("{at}/{key}"))),
                None if schema["additionalProperties"] == false => errors.push(format!("{at}: unexpected {key}")),
                None => {}
            }
        }
    }
    if let Some(items) = value.as_array() {
        if let Some(min) = schema["minItems"].as_u64()
            && (items.len() as u64) < min
        {
            errors.push(format!("{at}: fewer than {min} items"));
        }
        if let Some(sub) = schema.get("items") {
            for (i, item) in items.iter().enumerate() {
                errors.extend(validate(sub, item, &format!("{at}/{i}")));
            }
        }
    }
    errors
}

fn test_config() -> Config {
    Config {
        schema: "qaspa.operator.config.v1".into(),
        instance: "node".into(),
        unit: format!("{}.service", crate::observe::TEST_ABSENT_UNIT),
        profile: "pq-devnet".into(),
        rpc_url: "grpc://127.0.0.1:1".into(),
        appdir: std::env::temp_dir(),
        state_dir: std::env::temp_dir().join("qaspa-doctor-absent-state"),
    }
}

fn observation(service: Value) -> Observation {
    let unavailable = |r: &str| Ok(json!({ "status": "unavailable", "reason": r }));
    Observation {
        observed_ms: 1_766_224_800_000,
        unit: Ok(BTreeMap::from([("LoadState".to_owned(), "loaded".to_owned())])),
        service: Ok(service),
        install: unavailable("no record"),
        running: Err(SourceError::error("no installation record")),
        chain: Err(SourceError::deadline("node RPC")),
        disk: Ok(json!({ "status": "ok", "available_bytes": 1u64 << 40 })),
        operation: Ok(Value::Null),
        config: unavailable("no settings"),
        bridge: Ok(json!({ "ownership": "not_set_up" })),
    }
}

/// Reports of every verdict are valid against the contract, and so is the shared example; the rules the schema cannot
/// express hold too.
#[test]
fn output_matches_the_contract() {
    let schema: Value = serde_json::from_str(CONTRACT).unwrap();
    let example: Value = serde_json::from_str(EXAMPLE).unwrap();
    assert_eq!(validate(&schema, &example, ""), Vec::<String>::new());
    let config = test_config();
    let obs = observation(json!({ "status": "ok", "state": "running", "restarts": 0 }));
    for facts in [healthy(), with(healthy(), "/chain/state", json!("syncing")), with(healthy(), "/disk/available_bytes", json!(1))] {
        let report = report(&config, &obs, &facts, std::time::Instant::now());
        assert_eq!(validate(&schema, &report.json, ""), Vec::<String>::new());
        for c in report.json["checks"].as_array().unwrap() {
            let quiet = matches!(c["status"].as_str(), Some("ok" | "info" | "not_applicable"));
            assert_eq!(c["next_action"].is_null(), quiet, "{c}");
            assert_eq!(c["doc"].is_null(), quiet, "{c}");
            assert_eq!(c["cause"].is_null(), c["status"] != "unavailable", "{c}");
        }
        assert_eq!(report.json["observation"]["schema"], "qaspa.operator.status.v1");
        assert!(text(&report).ends_with(&format!("doctor: {} (exit {})", report.verdict, report.code)));
    }
}

#[test]
fn rpc_error_is_safe_in_terminal_output() {
    let reason = "échec password='test-secret'\r\n\t\x1b\x07\x7f\u{85}\u{9b}\u{2028}\u{2029}";
    let chain = |reason: &str| json!({ "status": "unavailable", "state": "unavailable", "reason": reason });
    let make_report = |reason| {
        let mut obs = observation(json!({ "status": "ok", "state": "running", "restarts": 0 }));
        obs.chain = Ok(chain(reason));
        let facts = facts(&obs, false, Value::Null, Value::Null, Value::Null);
        let report = report(&test_config(), &obs, &facts, std::time::Instant::now());
        Report { json: redact_json(&report.json), ..report }
    };

    let report = make_report(reason);
    let plain = make_report("échec");
    let output = text(&report);
    let escaped = r"échec password=***\r\n\t\u{1b}\u{7}\u{7f}\u{85}\u{9b}\u{2028}\u{2029}";
    assert!(output.lines().any(|line| line.contains("node.rpc_port") && line.ends_with(escaped)));
    assert_eq!(output.replace(escaped, "échec"), text(&plain));

    let decoded: Value = serde_json::from_str(&report.json.to_string()).unwrap();
    assert_eq!(decoded["observation"]["chain"]["reason"], reason.replace("'test-secret'", "***"));
}

/// `status.v1` keeps its sections; a source past the deadline is folded into `unavailable` with its reason (plan 2.4).
#[test]
fn status_keeps_its_shape_on_the_collector() {
    let config = test_config();
    let status = crate::status_from(&config, &observation(json!({ "status": "ok", "state": "running" })));
    let keys: Vec<&String> = status.as_object().unwrap().keys().collect();
    assert_eq!(
        keys,
        [
            "bridge",
            "chain",
            "config",
            "disk",
            "helper_version",
            "install",
            "observed_at",
            "observed_at_ms",
            "operation",
            "schema",
            "service",
            "stale_after_ms",
            "target"
        ]
    );
    assert_eq!(status["chain"], json!({ "status": "unavailable", "reason": "node RPC: not observed within the 15 s budget" }));
    assert_eq!(status["operation"], Value::Null, "no operation is null, as before");
    assert!(status["install"].get("running").is_none(), "running is shown only with an installation record");
}

/// The facts keep the cause of a missing source, and the executable is a permission matter only without root.
#[test]
fn facts_keep_the_cause() {
    let obs = observation(json!({ "status": "ok", "state": "running", "restarts": 0, "main_pid": 7 }));
    let f = facts(&obs, false, json!({}), json!({}), json!({}));
    assert_eq!(f["chain"]["cause"], "deadline");
    assert_eq!(f["running"]["cause"], "permission");
    assert_eq!(f["operation"], json!({ "status": "ok", "latest": null }));
    let f = facts(&obs, true, json!({}), json!({}), json!({}));
    assert_eq!(f["running"]["cause"], "error");
    let mut stuck = obs;
    stuck.unit = Err(SourceError::deadline("systemd unit"));
    assert_eq!(facts(&stuck, true, json!({}), json!({}), json!({}))["service"]["cause"], "deadline");
    // The Bridge section is marked observed, and its running executable is a permission matter only without root.
    assert_eq!(f["bridge"], json!({ "status": "ok", "ownership": "not_set_up" }));
    let mut bridged = observation(json!({ "status": "ok", "state": "running" }));
    bridged.bridge = Ok(json!({ "ownership": "owned", "service": { "state": "running" },
                                "binary": { "state": "unavailable", "running": { "status": "unavailable", "reason": "EACCES" } } }));
    assert_eq!(facts(&bridged, false, json!({}), json!({}), json!({}))["bridge"]["binary"]["running"]["cause"], "permission");
    assert!(facts(&bridged, true, json!({}), json!({}), json!({}))["bridge"]["binary"]["running"].get("cause").is_none());
    bridged.bridge = Err(SourceError::deadline("Bridge"));
    assert_eq!(facts(&bridged, true, json!({}), json!({}), json!({}))["bridge"]["cause"], "deadline");
}

/// A stuck source is cut at the deadline instead of holding the command (plan §6, deadline).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stuck_source_ends_at_the_deadline() {
    let started = std::time::Instant::now();
    let deadline = Instant::now() + Duration::from_millis(300);
    let stuck = bounded(deadline, "stuck source", || std::thread::sleep(Duration::from_secs(5))).await;
    assert_eq!(stuck.unwrap_err().cause, Cause::Deadline);
    assert!(started.elapsed() < Duration::from_secs(2), "{:?}", started.elapsed());
    let quick = bounded(Instant::now() + Duration::from_secs(5), "quick", || 7).await;
    assert_eq!(quick, Ok(7));
}

/// A timed-out command is killed with everything it started (its process group).
#[test]
fn a_timeout_kills_the_whole_group() {
    let _serial = crate::observe::PROCESS_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let marker = std::env::temp_dir().join(format!("qaspa-doctor-grandchild-{}", std::process::id()));
    let _ = std::fs::remove_file(&marker);
    let mut command = Command::new("sh");
    command.args(["-c", &format!("sleep 30 & echo $! > {}; wait", marker.display())]);
    assert!(run_bounded(command, Duration::from_millis(500)).unwrap_err().contains("timed out"));
    let pid: libc::pid_t = std::fs::read_to_string(&marker).unwrap().trim().parse().unwrap();
    let gone = (0..50).any(|_| {
        // SAFETY: signal 0 only checks that the process exists.
        let alive = unsafe { libc::kill(pid, 0) } == 0;
        if alive {
            std::thread::sleep(Duration::from_millis(20));
        }
        !alive
    });
    let _ = std::fs::remove_file(&marker);
    assert!(gone, "the grandchild {pid} survived the timeout");
}

/// `operator.json` does not change (plan 2.5): the helper of a previous release must still read it.
#[test]
fn the_config_shape_is_unchanged() {
    let fields: Vec<String> = serde_json::to_value(test_config()).unwrap().as_object().unwrap().keys().cloned().collect();
    assert_eq!(fields, ["appdir", "instance", "profile", "rpc_url", "schema", "state_dir", "unit"]);
    let shipped: Value = serde_json::from_str(include_str!("../../../config/operator.json")).unwrap();
    let mut shipped_fields: Vec<&String> = shipped.as_object().unwrap().keys().collect();
    shipped_fields.sort();
    assert_eq!(shipped_fields, fields.iter().collect::<Vec<_>>());
}
