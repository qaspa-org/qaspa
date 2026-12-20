//! The finite v1 node settings table: one canonical source per field, validation shared by the
//! Cockpit page and the console, and requested (saved) vs effective (running argv) values.

use crate::observe::{self, now_ms, timestamp, unavailable};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::Path;

pub const NODE_ENV: &str = "/etc/qaspa/node.env";
pub const SETTINGS_SCHEMA: &str = "qaspa.operator.node-settings.v1";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Editable,
    BootstrapOnly,
    ReadOnly,
}

impl Kind {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Kind::Editable => "editable",
            Kind::BootstrapOnly => "bootstrap-only",
            Kind::ReadOnly => "read-only",
        }
    }
}

pub struct Field {
    pub key: &'static str,
    pub kind: Kind,
    /// node.env variable of an editable field
    pub env: &'static str,
    /// kaspad flag; a value flag ends with '='
    pub flag: &'static str,
    pub allowed: &'static str,
    pub default: &'static str,
}

pub const FIELDS: [Field; 9] = [
    Field { key: "profile", kind: Kind::BootstrapOnly, env: "", flag: "--pq-devnet", allowed: "pq-devnet", default: "pq-devnet" },
    Field {
        key: "appdir",
        kind: Kind::BootstrapOnly,
        env: "",
        flag: "--appdir=",
        allowed: "/var/lib/qaspa/node",
        default: "/var/lib/qaspa/node",
    },
    Field {
        key: "rpc_listen",
        kind: Kind::ReadOnly,
        env: "",
        flag: "--rpclisten=",
        allowed: "loopback 127.0.0.1:16610",
        default: "127.0.0.1:16610",
    },
    Field {
        key: "borsh_listen",
        kind: Kind::ReadOnly,
        env: "",
        flag: "--rpclisten-borsh=",
        allowed: "loopback 127.0.0.1:17610",
        default: "127.0.0.1:17610",
    },
    Field {
        key: "p2p_listen",
        kind: Kind::ReadOnly,
        env: "",
        flag: "--listen=",
        allowed: "127.0.0.1:16611 (public P2P is decided by C/N)",
        default: "127.0.0.1:16611",
    },
    Field { key: "outpeers", kind: Kind::Editable, env: "QASPA_OUTPEERS", flag: "--outpeers=", allowed: "integer 0-32", default: "8" },
    Field {
        key: "maxinpeers",
        kind: Kind::Editable,
        env: "QASPA_MAXINPEERS",
        flag: "--maxinpeers=",
        allowed: "integer 0-128",
        default: "16",
    },
    Field {
        key: "ram_scale",
        kind: Kind::Editable,
        env: "QASPA_RAM_SCALE",
        flag: "--ram-scale=",
        allowed: "decimal 0.1-4.0, at most 2 fraction digits",
        default: "0.3",
    },
    Field {
        key: "log_level",
        kind: Kind::Editable,
        env: "QASPA_LOG_LEVEL",
        flag: "--loglevel=",
        allowed: "off, error, warn, info, debug, trace",
        default: "info",
    },
];

pub fn field(key: &str) -> Option<&'static Field> {
    FIELDS.iter().find(|f| f.key == key)
}

fn integer(value: &str, max: u32) -> bool {
    let canonical = value == "0" || (!value.starts_with('0') && !value.is_empty() && value.chars().all(|c| c.is_ascii_digit()));
    canonical && value.len() <= 3 && value.parse::<u32>().is_ok_and(|v| v <= max)
}

fn decimal(value: &str) -> bool {
    let (whole, fraction) = value.split_once('.').unwrap_or((value, ""));
    let whole_ok = whole == "0" || (!whole.is_empty() && !whole.starts_with('0') && whole.chars().all(|c| c.is_ascii_digit()));
    let fraction_ok =
        value.contains('.') != fraction.is_empty() && fraction.len() <= 2 && fraction.chars().all(|c| c.is_ascii_digit());
    whole_ok && fraction_ok && whole.len() <= 1 && value.parse::<f64>().is_ok_and(|v| (0.1..=4.0).contains(&v))
}

/// Validate one editable value; the same rules serve `config set` and the saved file.
pub fn validate(key: &str, value: &str) -> Result<(), String> {
    let ok = match key {
        "outpeers" => integer(value, 32),
        "maxinpeers" => integer(value, 128),
        "ram_scale" => decimal(value),
        "log_level" => matches!(value, "off" | "error" | "warn" | "info" | "debug" | "trace"),
        _ => return Err(format!("unknown setting {key}")),
    };
    if ok { Ok(()) } else { Err(format!("{key}={value} is not allowed ({})", field(key).map(|f| f.allowed).unwrap_or_default())) }
}

/// Saved editable values keyed by setting key, in table order.
pub type Saved = BTreeMap<&'static str, String>;

pub fn parse(text: &str) -> Result<Saved, String> {
    let mut saved = Saved::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
        let (name, value) = line.split_once('=').ok_or_else(|| format!("not KEY=VALUE: {line}"))?;
        let f = FIELDS.iter().find(|f| f.kind == Kind::Editable && f.env == name).ok_or_else(|| format!("unknown key {name}"))?;
        validate(f.key, value)?;
        if saved.insert(f.key, value.to_owned()).is_some() {
            return Err(format!("duplicate key {name}"));
        }
    }
    if let Some(missing) = FIELDS.iter().find(|f| f.kind == Kind::Editable && !saved.contains_key(f.key)) {
        return Err(format!("missing key {}", missing.env));
    }
    Ok(saved)
}

pub fn render(saved: &Saved) -> String {
    let mut text = format!(
        "# Qaspa node settings ({SETTINGS_SCHEMA}), the only source of these values.\n\
         # Change them with `qaspa-operator config set` or the Cockpit page; they take effect at the next controlled\n\
         # restart of qaspa-node.service (no hot reload). Unknown keys make the whole file invalid.\n"
    );
    for f in FIELDS.iter().filter(|f| f.kind == Kind::Editable) {
        text.push_str(&format!("{}={}\n", f.env, saved[f.key]));
    }
    text
}

pub fn revision(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    Ok(revision(&std::fs::read(path)?))
}

/// Parse `KEY=VALUE` arguments of `config set`: (editable changes) or (exit code, kind, message).
pub fn parse_changes(args: &[String]) -> Result<BTreeMap<&'static str, String>, (u8, &'static str, String)> {
    let mut changes = BTreeMap::new();
    if args.is_empty() {
        return Err((2, "invalid", "no KEY=VALUE given".into()));
    }
    for arg in args {
        let (key, value) = arg.split_once('=').ok_or_else(|| (2, "invalid", format!("not KEY=VALUE: {arg}")))?;
        let f = field(key).ok_or_else(|| (2, "invalid", format!("unknown setting {key}")))?;
        if f.kind != Kind::Editable {
            return Err((3, "refused", format!("{key} is {}; it cannot be changed after install", f.kind.name())));
        }
        validate(key, value).map_err(|e| (2, "invalid", e))?;
        if changes.insert(f.key, value.to_owned()).is_some() {
            return Err((2, "invalid", format!("{key} given twice")));
        }
    }
    Ok(changes)
}

/// Values of every table flag in an argv: a flag given more than once is a hidden override.
pub fn argv_values(argv: &[String]) -> Result<BTreeMap<&'static str, String>, String> {
    let mut values = BTreeMap::new();
    for f in &FIELDS {
        let found: Vec<&str> = if f.flag.ends_with('=') {
            argv.iter().filter_map(|a| a.strip_prefix(f.flag)).collect()
        } else {
            argv.iter().filter(|a| *a == f.flag).map(|_| f.default).collect()
        };
        match found.as_slice() {
            [] => {}
            [one] => {
                values.insert(f.key, (*one).to_owned());
            }
            _ => return Err(format!("{} is given {} times; only one source is allowed", f.flag.trim_end_matches('='), found.len())),
        }
    }
    Ok(values)
}

fn effective(service: &Value) -> (Value, Option<BTreeMap<&'static str, String>>) {
    let Some(pid) = service["main_pid"].as_u64().filter(|_| service["state"] == "running") else {
        return (unavailable("the unit is not running"), None);
    };
    let source = format!("/proc/{pid}/cmdline");
    let argv: Vec<String> = match std::fs::read(&source) {
        Ok(bytes) => bytes.split(|b| *b == 0).filter(|a| !a.is_empty()).map(|a| String::from_utf8_lossy(a).into_owned()).collect(),
        Err(e) => return (unavailable(format!("{source}: {e}")), None),
    };
    let mut view = json!({ "status": "ok", "source": source, "main_pid": pid, "invocation_id": service["invocation_id"] });
    match argv_values(&argv) {
        Ok(values) => (view, Some(values)),
        Err(reason) => {
            view["status"] = "conflict".into();
            view["reason"] = reason.into();
            (view, None)
        }
    }
}

/// `config show`: the table with saved and effective values. Read-only fields' saved values come from the
/// installed unit's ExecStart, bootstrap-only ones from the helper config.
pub fn view(env_path: &Path, profile: &str, appdir: &Path, unit: &str, service: &Value) -> Value {
    let text = std::fs::read(env_path);
    let prev = std::fs::read(env_path.with_extension("env.prev")).ok().map(|b| revision(&b));
    let (status, reason, rev, saved) = match &text {
        Err(e) => ("unavailable", Some(format!("{}: {e}", env_path.display())), Value::Null, None),
        Ok(bytes) => match parse(&String::from_utf8_lossy(bytes)) {
            Ok(saved) => ("ok", None, revision(bytes).into(), Some(saved)),
            Err(e) => ("invalid", Some(e), revision(bytes).into(), None),
        },
    };
    let unit_values = unit_exec_values(unit);
    let (effective, running) = effective(service);
    let mut restart_required = Value::Null;
    if let (Some(saved), Some(running)) = (&saved, &running) {
        restart_required = FIELDS.iter().filter(|f| f.kind == Kind::Editable).any(|f| running.get(f.key) != saved.get(f.key)).into();
    }
    let fields: Vec<Value> = FIELDS
        .iter()
        .map(|f| {
            let saved_value = match f.kind {
                Kind::Editable => saved.as_ref().and_then(|s| s.get(f.key).cloned()),
                Kind::BootstrapOnly if f.key == "profile" => Some(profile.to_owned()),
                Kind::BootstrapOnly => Some(appdir.display().to_string()),
                Kind::ReadOnly => unit_values.as_ref().ok().and_then(|v| v.get(f.key).cloned()),
            };
            json!({
                "key": f.key, "kind": f.kind.name(), "allowed": f.allowed, "default": f.default,
                "apply": match f.kind { Kind::Editable => "restart", Kind::BootstrapOnly => "install", Kind::ReadOnly => "none" },
                "saved": saved_value,
                "effective": running.as_ref().and_then(|r| r.get(f.key).cloned()),
            })
        })
        .collect();
    let mut out = json!({
        "schema": "qaspa.operator.config-view.v1",
        "observed_at": timestamp(now_ms()),
        "file": env_path,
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
    if let Err(reason) = unit_values {
        out["unit_status"] = observe::unavailable(reason);
    }
    out
}

/// Table values declared by the installed unit (ExecStart argv as systemd reports it, variables unexpanded).
/// An editable flag must reference its node.env variable exactly once.
fn unit_exec_values(unit: &str) -> Result<BTreeMap<&'static str, String>, String> {
    let output = std::process::Command::new("systemctl")
        .args(["show", unit, "--property", "ExecStart", "--value"])
        .output()
        .map_err(|e| format!("systemctl unavailable: {e}"))?;
    let text = String::from_utf8_lossy(&output.stdout);
    let argv_text = text.split("argv[]=").nth(1).and_then(|s| s.split(" ;").next()).ok_or("unit has no ExecStart")?;
    let argv: Vec<String> = argv_text.split_whitespace().map(str::to_owned).collect();
    let values = argv_values(&argv)?;
    for f in FIELDS.iter().filter(|f| f.kind == Kind::Editable) {
        let want = format!("${{{}}}", f.env);
        if values.get(f.key) != Some(&want) {
            return Err(format!("unit flag {} must be {want}", f.flag));
        }
    }
    Ok(values)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_validated_by_one_rule_set() {
        for (key, value) in [
            ("outpeers", "0"),
            ("outpeers", "32"),
            ("maxinpeers", "128"),
            ("ram_scale", "0.1"),
            ("ram_scale", "4"),
            ("ram_scale", "0.35"),
            ("log_level", "trace"),
        ] {
            assert!(validate(key, value).is_ok(), "{key}={value}");
        }
        for (key, value) in [
            ("outpeers", "33"),
            ("outpeers", "08"),
            ("outpeers", "-1"),
            ("outpeers", ""),
            ("maxinpeers", "129"),
            ("ram_scale", "0.123"),
            ("ram_scale", "4.01"),
            ("ram_scale", "0.0"),
            ("ram_scale", ".5"),
            ("ram_scale", "1."),
            ("ram_scale", "1e0"),
            ("log_level", "loud"),
            ("log_level", "info,kaspa=debug"),
            ("profile", "pq-devnet"),
        ] {
            assert!(validate(key, value).is_err(), "{key}={value}");
        }
    }

    #[test]
    fn default_file_round_trips_and_unknown_keys_invalidate_it() {
        let text = include_str!("../../config/node.env");
        let saved = parse(text).unwrap();
        assert_eq!(saved["outpeers"], "8");
        assert_eq!(parse(&render(&saved)).unwrap(), saved);
        assert!(parse(&format!("{text}QASPA_EXTRA=1\n")).is_err());
        assert!(parse(&format!("{text}QASPA_OUTPEERS=9\n")).is_err());
        assert!(parse("QASPA_OUTPEERS=8\n").is_err());
    }

    #[test]
    fn changes_reject_unknown_and_bootstrap_keys_before_any_write() {
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(parse_changes(&args(&["outpeers=9", "log_level=debug"])).unwrap().len(), 2);
        assert_eq!(parse_changes(&args(&["colour=red"])).unwrap_err().0, 2);
        assert_eq!(parse_changes(&args(&["outpeers=99"])).unwrap_err().0, 2);
        assert_eq!(parse_changes(&args(&["profile=pq-testnet"])).unwrap_err().0, 3);
        assert_eq!(parse_changes(&args(&["rpc_listen=0.0.0.0:16610"])).unwrap_err().0, 3);
        assert_eq!(parse_changes(&args(&["outpeers=9", "outpeers=10"])).unwrap_err().0, 2);
        assert_eq!(parse_changes(&args(&[])).unwrap_err().0, 2);
    }

    #[test]
    fn argv_values_detect_hidden_overrides() {
        let argv = |s: &str| s.split(' ').map(str::to_owned).collect::<Vec<_>>();
        let v = argv_values(&argv("kaspad --pq-devnet --appdir=/var/lib/qaspa/node --outpeers=8 --ram-scale=0.3")).unwrap();
        assert_eq!(v["profile"], "pq-devnet");
        assert_eq!(v["outpeers"], "8");
        assert!(!v.contains_key("log_level"));
        assert!(argv_values(&argv("kaspad --outpeers=8 --outpeers=9")).is_err());
    }
}
