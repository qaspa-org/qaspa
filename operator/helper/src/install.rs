//! Install the node role from a verified extraction of the sealed node-role artifact.
//!
//! Trust is established before this code runs: `verify-node-role.sh` checks the out-of-band seal,
//! every file and the closed set (the Services release-bundle format). Here the same seal and hashes are
//! re-checked against tampering in between, the profile is matched to this helper's trusted identity, the
//! host is inspected for a foreign installation, and the payload is placed in stages under the shared
//! operation lock. Data and settings of an owned instance are never reset; nothing foreign is adopted.

use crate::observe::{self, now_ms, timestamp, unavailable};
use crate::settings::{self, revision};
use crate::{Action, Begin, Config, OpArgs, Running, UnitAction, atomic_tmp, begin, load_config, response, write_atomic};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

pub const MANIFEST_SCHEMA: &str = "qaspa.operator.node-role.v1";
const SEAL: &str = "artifact-inputs.sha256";
const NODE_BIN_ROOT: &str = "/opt/qaspa/node-bin";
const HELPER_LINK: &str = "/usr/local/bin/qaspa-operator";
const COCKPIT_DIR: &str = "/usr/local/share/cockpit/qaspa";
const OPERATOR_CONFIG: &str = "/etc/qaspa/operator.json";
const UNIT_DIR: &str = "/etc/systemd/system";
const MARKER: &str = ".qaspa-instance";
const UNIT_MARKER: &str = "# qaspa-operator: owned instance ";
/// Placed in node-bin: name there -> path in the artifact. `stratum-bridge` (the existing Bridge, unchanged) is inert
/// until `bridge setup` renders its unit; the node-only role never configures, enables or starts it.
const NODE_BIN_FILES: [(&str, &str); 6] = [
    ("kaspa-cli", "built-cli/kaspa-cli"),
    ("kaspad", "built-cli/kaspad"),
    ("qaspa-operator", "built-cli/qaspa-operator"),
    ("release-manifest.json", "release-manifest.json"),
    ("stratum-bridge", "built-cli/stratum-bridge"),
    ("verify-node-role.sh", "operator/release/verify-node-role.sh"),
];
pub(crate) const NODE_PORTS: [u16; 3] = [16610, 16611, 17610];
const MIN_DATA_BYTES: u64 = 2 << 30;

#[derive(Debug)]
pub struct Artifact {
    pub dir: PathBuf,
    pub commit: String,
    pub seal: String,
    pub db_version: u64,
    /// the node admission contract it serves; artifacts before the field serve 1 (PR 93)
    pub admission_contract: u64,
    pub sums: BTreeMap<String, String>,
}

pub(crate) fn hex(s: &str, len: usize) -> bool {
    s.len() == len && s.chars().all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
}

fn files_under(root: &Path, dir: &Path, out: &mut Vec<String>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
        let path = entry.map_err(|e| e.to_string())?.path();
        let meta = fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        let rel = path.strip_prefix(root).expect("under root").to_string_lossy().into_owned();
        if meta.is_dir() {
            files_under(root, &path, out)?;
        } else if meta.is_file() {
            out.push(rel);
        } else {
            return Err(format!("not a regular file: {rel}"));
        }
    }
    Ok(())
}

/// Re-check the verified extraction: seal, closed set, every hash, manifest and profile identity.
pub fn check_artifact(dir: &Path, expect_seal: &str, expect_commit: &str, profile: &str) -> Result<Artifact, String> {
    if !hex(expect_seal, 64) || !hex(expect_commit, 40) {
        return Err("expected seal must be 64 and commit 40 lowercase hex characters".into());
    }
    let seal_bytes = fs::read(dir.join(SEAL)).map_err(|e| format!("{SEAL}: {e}"))?;
    if revision(&seal_bytes) != expect_seal {
        return Err(format!("seal mismatch: {SEAL} does not have the expected SHA-256 {expect_seal}"));
    }
    let mut sums = BTreeMap::new();
    for line in String::from_utf8_lossy(&seal_bytes).lines() {
        let (digest, name) =
            line.split_once("  ").filter(|(d, n)| hex(d, 64) && !n.is_empty()).ok_or(format!("malformed seal line {line:?}"))?;
        if name.starts_with('/')
            || name.split('/').any(|p| p == ".." || p == ".")
            || sums.insert(name.to_owned(), digest.to_owned()).is_some()
        {
            return Err(format!("unsafe or duplicate seal entry {name}"));
        }
    }
    let mut files = Vec::new();
    files_under(dir, dir, &mut files)?;
    files.retain(|f| f != SEAL);
    files.sort();
    let listed: Vec<&String> = sums.keys().collect();
    if files.iter().collect::<Vec<_>>() != listed {
        return Err("the artifact's files are not exactly the sealed set".into());
    }
    for (name, digest) in &sums {
        if settings::sha256_file(&dir.join(name)).map_err(|e| format!("{name}: {e}"))? != *digest {
            return Err(format!("SHA-256 mismatch: {name}"));
        }
    }
    let manifest: Value = serde_json::from_slice(&fs::read(dir.join("release-manifest.json")).map_err(|e| e.to_string())?)
        .map_err(|e| format!("release-manifest.json: {e}"))?;
    let source = fs::read_to_string(dir.join("source.txt")).map_err(|e| e.to_string())?;
    if manifest["schema"] != MANIFEST_SCHEMA || manifest["role"] != "node" {
        return Err(format!("not a node-role artifact (schema {})", manifest["schema"]));
    }
    if manifest["source"]["commit"] != expect_commit || source.trim() != expect_commit {
        return Err(format!("artifact source commit {} is not the expected {expect_commit}", manifest["source"]["commit"]));
    }
    let p = &manifest["profile"];
    let (chain, genesis) = observe::expected_identity(profile).ok_or(format!("unsupported profile {profile}"))?;
    if p["operator_profile"] != profile || p["chain_id"] != chain.to_string() || p["genesis_hash"] != genesis.to_string() {
        return Err(format!(
            "wrong profile: artifact {} (chain {}) is not the trusted {profile} identity (chain {chain})",
            p["operator_profile"], p["chain_id"]
        ));
    }
    if manifest["platform"] != json!({ "os": "linux", "arch": "x86_64" }) || std::env::consts::ARCH != "x86_64" {
        return Err(format!("unsupported platform {} on {}", manifest["platform"], std::env::consts::ARCH));
    }
    let db_version = manifest["node_db_version"].as_u64().ok_or("manifest lacks node_db_version")?;
    let admission_contract = match &manifest["admission_contract"] {
        Value::Null => 1,
        v => v.as_u64().filter(|c| *c > 0).ok_or("invalid admission_contract")?,
    };
    for (_, path) in NODE_BIN_FILES {
        if !sums.contains_key(path) {
            return Err(format!("the seal does not list {path}"));
        }
    }
    Ok(Artifact { dir: dir.to_owned(), commit: expect_commit.into(), seal: expect_seal.into(), db_version, admission_contract, sums })
}

pub fn record_path(state_dir: &Path) -> PathBuf {
    state_dir.join("instance.json")
}

pub fn read_record(state_dir: &Path) -> Result<Value, String> {
    let path = record_path(state_dir);
    let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// `update` is the record's unfinished (or failed) update transition, null when there is none: while it is `switching` or
/// `finalizing` the unit may already run B although `artifact` still names A, so status must show it.
pub fn status_view(state_dir: &Path) -> Value {
    match read_record(state_dir) {
        Err(e) => unavailable(e),
        Ok(r) => json!({
            "status": "ok", "source": record_path(state_dir), "id": r["id"], "stage": r["stage"], "profile": r["profile"],
            "artifact": r["artifact"], "previous_artifact": r["previous_artifact"], "max_node_db_version": r["max_node_db_version"],
            "update": r["update"], "updated_at": r["updated_at"],
        }),
    }
}

pub fn unit_path(config: &Config) -> PathBuf {
    Path::new(UNIT_DIR).join(&config.unit)
}

fn unit_marker(config: &Config) -> Option<Option<String>> {
    marker_at(&unit_path(config))
}

/// The unit file's marker line: `None` only when no directory entry exists at `path`. An entry that exists but cannot
/// be read (a dangling symlink, an unreadable file) is `Some(None)`, i.e. present without this installation's marker,
/// so install's recovery admission does not take it for a clean host and replace it (review 4911462545).
fn marker_at(path: &Path) -> Option<Option<String>> {
    fs::symlink_metadata(path).ok()?;
    let Ok(text) = fs::read_to_string(path) else { return Some(None) };
    Some(text.lines().find_map(|l| l.strip_prefix(UNIT_MARKER)).map(|s| s.trim().to_owned()))
}

fn dir_has_entries(path: &Path) -> bool {
    fs::read_dir(path).is_ok_and(|mut d| d.next().is_some())
}

/// What already exists on the host: `Ok(Some(record))` for our instance, `Ok(None)` for a clean host,
/// `Err(list)` for anything foreign. Same owner or same path does not make an installation ours.
pub fn inspect_host(config: &Config) -> Result<Option<Value>, Vec<String>> {
    inspect_host_with(config, observe::unit_properties(&config.unit))
}

/// `inspect_host` on given unit properties. A unit that cannot be observed is no evidence that it is absent (#127): the
/// host is reported as unrecognised, so install, update and Bridge setup refuse instead of going ahead.
fn inspect_host_with(config: &Config, unit: Result<BTreeMap<String, String>, String>) -> Result<Option<Value>, Vec<String>> {
    let mut foreign = Vec::new();
    let record = read_record(&config.state_dir).ok();
    let id = record.as_ref().and_then(|r| r["id"].as_str().map(str::to_owned));
    let marker = fs::read_to_string(config.appdir.join(MARKER)).ok().map(|s| s.trim().to_owned());
    let loaded = match unit {
        Ok(props) => Some(props).filter(|p| p.get("LoadState").is_some_and(|s| s == "loaded")),
        Err(e) => {
            foreign.push(format!("unit {} cannot be observed ({e}), so its owner is not known", config.unit));
            None
        }
    };
    if let Some(props) = &loaded
        && props.get("FragmentPath").is_some_and(|p| Path::new(p) != unit_path(config))
    {
        foreign.push(format!("unit {} is loaded from {}", config.unit, props["FragmentPath"]));
    }
    match (&id, unit_marker(config)) {
        (_, None) => {}
        (Some(id), Some(Some(m))) if &m == id => {}
        (_, found) => foreign.push(format!("{} exists without this installation's marker ({found:?})", unit_path(config).display())),
    }
    match (&id, &marker) {
        (Some(id), Some(m)) if m == id => {}
        (_, None) if !dir_has_entries(&config.appdir) => {}
        (Some(id), None) if marker_staged(&config.appdir, id) => {}
        _ => foreign.push(format!("data directory {} is not owned by this installation", config.appdir.display())),
    }
    if id.is_none() {
        for path in [OPERATOR_CONFIG, settings::NODE_ENV, HELPER_LINK, COCKPIT_DIR] {
            if fs::symlink_metadata(path).is_ok() {
                foreign.push(format!("{path} exists without an installation record"));
            }
        }
    }
    if foreign.is_empty() { Ok(record) } else { Err(foreign) }
}

/// Review 4907728792: an install interrupted during marker creation leaves only its staging file. That is
/// resumable for the recorded installation when the staging file is the directory's only entry, a regular file, and
/// holds a prefix of this installation's marker; any other content stays foreign.
fn marker_staged(appdir: &Path, id: &str) -> bool {
    let tmp = atomic_tmp(&appdir.join(MARKER));
    let names = fs::read_dir(appdir).map(|d| d.filter_map(|e| e.ok().map(|e| e.file_name())).collect::<Vec<_>>());
    names.is_ok_and(|n| n.len() == 1 && Some(n[0].as_os_str()) == tmp.file_name())
        && fs::symlink_metadata(&tmp).is_ok_and(|m| m.file_type().is_file())
        && fs::read(&tmp).is_ok_and(|b| format!("{id}\n").as_bytes().starts_with(&b))
}

/// The data directory carries this installation's marker. `inspect_host` admits a missing marker on an empty directory
/// so that an interrupted first install can resume; a completed installation always has it.
pub fn owned_data(config: &Config, record: &Value) -> Result<(), String> {
    let path = config.appdir.join(MARKER);
    let id = record["id"].as_str().unwrap_or_default();
    match fs::read_to_string(&path) {
        Ok(m) if !id.is_empty() && m.trim() == id => Ok(()),
        Ok(m) => Err(format!("the data directory marker {} names {:?}, not this installation", path.display(), m.trim())),
        Err(e) => Err(format!("the data directory has no marker of this installation ({}: {e})", path.display())),
    }
}

/// Review 4911462556: a completed installation (record `final`) always has its data marker; an empty mountpoint left by
/// a missing data mount is not resumed or reinstalled over, since that would write the old ID into it and a later
/// start would run the node on empty data. The empty-directory and staged-marker admissions of `inspect_host` stay for
/// an interrupted first install.
fn completed_data(config: &Config, existing: Option<&Value>) -> Result<(), String> {
    match existing {
        Some(r) if r["stage"] == "final" => owned_data(config, r)
            .map_err(|e| format!("{e}; the installation is complete, so its data directory must carry the marker")),
        _ => Ok(()),
    }
}

/// Node lifecycle and settings mutations act only on this package's installation (reviews 4904932718, 4907222094):
/// the same inspection install and update use (installation record, no unit or data of another installation, unit not
/// loaded from elsewhere), the record's canonical target equal to this configuration, and then positive evidence that
/// install's recovery admission does not ask for: the unit file present with the record's marker, the data directory
/// present with the record's marker, and systemd observed to have that unit loaded from the canonical path. Anything
/// missing, unreadable, empty or unobservable is refused before the unit or the settings are touched; nothing foreign is
/// adopted. `inspect_host` itself, and so install/update recovery, is unchanged.
pub fn node_owned(config: &Config) -> Result<(), String> {
    #[cfg(test)]
    if ASSUME_OWNED.with(|o| o.get()) {
        return Ok(());
    }
    let record = match inspect_host(config) {
        Ok(Some(record)) => record,
        Ok(None) => {
            return Err(format!(
                "no installation record in {}: the node is not installed by this package (use install); nothing changed",
                config.state_dir.display()
            ));
        }
        Err(foreign) => {
            return Err(format!(
                "a foreign or unrecognised node installation is present ({}); it is not adopted or changed",
                foreign.join("; ")
            ));
        }
    };
    canonical_target(&record, config)?;
    let evidence = NodeEvidence {
        unit_path: unit_path(config),
        unit_marker: unit_marker(config),
        data_marker: fs::read_to_string(config.appdir.join(MARKER)).map(|s| s.trim().to_owned()).map_err(|e| e.to_string()),
        unit: observe::unit_properties(&config.unit),
    };
    positive_evidence(&record, config, &evidence).map_err(|missing| {
        let commit = record["artifact"]["commit"].as_str().unwrap_or("C");
        format!(
            "the node installation is not verifiably this package's ({}); nothing changed. Restore what is missing, or \
             resume this installation with the same artifact: sudo qaspa-operator install --from DIR --expect-seal S \
             --expect-commit {commit}",
            missing.join("; ")
        )
    })
}

/// Review 4915053575: an ordinary node start or restart, or a node settings change, never acts across a recorded
/// artifact transition. While an install is unfinished (record stage not `final`) or an update is (any `update.stage`
/// but the closed `failed`), the installed unit may start an artifact that only that install or update verifies
/// (sealed executable, identity, DB recovery, publication); WHAT is refused, with the command that resumes the same
/// artifact. Stop, status, journal and `config show` do not come here. Checked under the host lock from the record
/// alone, before ownership; an unreadable record is left to `node_owned`, which refuses it with its own reason.
pub fn node_transition_settled(config: &Config, what: &str) -> Result<(), String> {
    match read_record(&config.state_dir) {
        Ok(record) => unresolved_transition(&record, what),
        Err(_) => Ok(()),
    }
}

/// Review 4915559692: a closed or absent transition is not evidence that the unit is on the recorded artifact. Checked
/// after `node_owned` (so a replaced or missing unit is refused as not this package's first): the unit's next start
/// (the rendered unit file's and systemd's loaded `ExecStart`) must be the recorded artifact's node-bin, and the data
/// must not be bound to a newer node DB than that artifact supports; a `failed` update can leave the rejected
/// successor's unit installed or the data possibly migrated. With RUNNING (a start, or `config set --restart`, which
/// can answer without replacing the process) a running unit must also run the recorded artifact's verified kaspad.
pub fn node_artifact_settled(config: &Config, what: &str, running: bool) -> Result<(), String> {
    let record = read_record(&config.state_dir)?;
    settled_artifact(&record, &observe_next_start(config), what)?;
    if running {
        let service = observe::service_view(&config.unit);
        if service["state"] == "running" {
            runs_recorded(&record, &running_view(&service, &record["artifact"]), what)?;
        }
    }
    Ok(())
}

const KEPT: &str = "stop, status, journal and config show stay available; nothing changed";

/// The refusal for WHAT while RECORD carries an unresolved artifact transition (see `node_transition_settled`).
pub fn unresolved_transition(record: &Value, what: &str) -> Result<(), String> {
    let commit = record["artifact"]["commit"].as_str().unwrap_or("C");
    if record["stage"] != "final" {
        return Err(format!(
            "the installation of artifact {commit} is unfinished (stage {}); {what} is refused until it completes. Resume it \
             with the same artifact: sudo qaspa-operator install --from DIR --expect-seal S --expect-commit {commit}; {KEPT}",
            record["stage"]
        ));
    }
    let stage = match record["update"]["stage"].as_str() {
        None if record["update"].is_null() => return Ok(()),
        Some("failed") => return Ok(()),
        stage => stage.unwrap_or("unknown"),
    };
    let to = record["update"]["to"].as_str().unwrap_or("B");
    let resume = format!(
        "with the same artifact and a new operation ID: sudo qaspa-operator update --artifact qaspa-node-role-{to}.tar \
         --expect-seal S --expect-commit {to}"
    );
    Err(match stage {
        "switching" if switch_interrupted_by_reboot(record, &observe::boot_id()) => {
            format!("{what} is refused: {}; {KEPT}", interrupted_switch_recovery(record))
        }
        "restoring" => format!(
            "{to} failed and the recovery of {commit} is unresolved (update.stage=restoring); {what} is refused: {to} is not \
             started again, and {commit} counts as recovered only after the update's checks (its unit, its sealed kaspad, \
             identity). Retry the recovery {resume}; {KEPT}"
        ),
        "finalizing" => format!(
            "the update to {to} is unfinished (update.stage=finalizing): {to} ran verified but its publication is incomplete \
             and the record still names {commit}; {what} is refused until the update completes. Finish it {resume}; {KEPT}"
        ),
        _ => format!(
            "the update to {to} is unfinished (update.stage={stage}): the installed unit may already start {to}, which the \
             update has not verified (sealed executable, identity, DB recovery, publication); {what} is refused so that {to} \
             is not started outside those checks. Finish the switch {resume}; {KEPT}"
        ),
    })
}

/// The node unit's next start (review 4915559692): the node-bin whose kaspad the rendered unit file starts, and the one
/// systemd has loaded (`ExecStart`), observed separately because a unit written but not reloaded differs.
pub struct NextStart {
    pub unit_file: Result<PathBuf, String>,
    pub loaded: Result<PathBuf, String>,
}

fn kaspad_node_bin(exec: &str, source: &str) -> Result<PathBuf, String> {
    let path = Path::new(exec);
    match path.parent() {
        Some(dir) if path.is_absolute() && path.file_name() == Some("kaspad".as_ref()) => Ok(dir.to_path_buf()),
        _ => Err(format!("{source} does not start a node-bin's kaspad ({exec:?})")),
    }
}

/// The node-bin of the first `ExecStart=` of a unit file.
pub fn unit_file_node_bin(text: &str) -> Result<PathBuf, String> {
    let exec = text
        .lines()
        .find_map(|l| l.trim_start().strip_prefix("ExecStart="))
        .and_then(|l| l.split_whitespace().next())
        .ok_or("no ExecStart")?;
    kaspad_node_bin(exec, "its ExecStart")
}

/// The node-bin of the single `ExecStart` that `systemctl show -p ExecStart --value` reports (`{ path=… ; argv[]=… }`).
pub fn loaded_node_bin(show: &str) -> Result<PathBuf, String> {
    let paths: Vec<&str> = show.split("{ path=").skip(1).map(|s| s.split([' ', ';']).next().unwrap_or_default()).collect();
    match paths[..] {
        [exec] => kaspad_node_bin(exec, "its ExecStart"),
        [] => Err("no ExecStart reported".into()),
        _ => Err(format!("{} ExecStart commands reported", paths.len())),
    }
}

/// Test-only: the unit file's and the loaded unit's next start, as `NextStart` holds them.
#[cfg(test)]
pub type NextStartFixture = (Result<PathBuf, String>, Result<PathBuf, String>);

#[cfg(test)]
thread_local! {
    /// Test-only: `node_owned` admits the fixture, so that a unit test reaches the checks after ownership.
    pub static ASSUME_OWNED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// Test-only: the next start a unit test observes instead of the host's.
    pub static NEXT_START: std::cell::RefCell<Option<NextStartFixture>> = const { std::cell::RefCell::new(None) };
}

/// The installed node unit's next start, from the unit file on disk and from systemd's loaded definition.
pub fn observe_next_start(config: &Config) -> NextStart {
    #[cfg(test)]
    if let Some((unit_file, loaded)) = NEXT_START.with(|f| f.borrow().clone()) {
        return NextStart { unit_file, loaded };
    }
    let path = unit_path(config);
    let unit_file = fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| unit_file_node_bin(&t));
    let loaded = Command::new("systemctl")
        .args(["show", &config.unit, "--property", "ExecStart", "--value"])
        .output()
        .map_err(|e| format!("systemctl unavailable: {e}"))
        .and_then(|o| if o.status.success() { Ok(o.stdout) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_owned()) })
        .and_then(|out| loaded_node_bin(&String::from_utf8_lossy(&out)));
    NextStart { unit_file, loaded }
}

/// The data's node DB bound and the recorded artifact's node DB version, when the bound is higher: a failed update
/// to a newer DB version may have migrated the data, so the recorded artifact is not started on it.
fn db_bound(record: &Value) -> Option<(u64, u64)> {
    let max = record["max_node_db_version"].as_u64()?;
    let own = record["artifact"]["node_db_version"].as_u64()?;
    (max > own).then_some((max, own))
}

/// The closed update a refusal names: ` (the update to B ended at update.stage=failed, reason R)` or nothing.
fn closed_note(record: &Value) -> String {
    if record["update"]["stage"] != "failed" {
        return String::new();
    }
    format!(
        " (the update to {} ended at update.stage=failed, reason {})",
        record["update"]["to"].as_str().unwrap_or("B"),
        record["update"]["reason"].as_str().unwrap_or("unrecorded")
    )
}

/// The documented recovery for a unit or data that disagrees with the recorded artifact. Possibly migrated data: an
/// explicit verified update, or the existing backup restore; never the recorded artifact on that data (a same-artifact
/// reinstall is refused there as an unsupported DB transition). Otherwise a same-artifact reinstall re-renders and
/// reloads the recorded unit without starting it.
fn repair(record: &Value) -> String {
    let commit = record["artifact"]["commit"].as_str().unwrap_or("C");
    match db_bound(record) {
        Some((max, own)) => format!(
            "the data is bound to node DB v{max} and may have been migrated, which {commit} (node DB v{own}) does not \
             support, so {commit} is not started on it. Recover with an explicit verified update to an artifact that \
             supports node DB v{max} (sudo qaspa-operator update --artifact qaspa-node-role-<C>.tar --expect-seal S \
             --expect-commit <C>, with a new operation ID{}), or restore {commit}'s data from a backup taken before the \
             update (the existing restore path) before pointing the unit back",
            record["update"]["to"].as_str().map(|to| format!("; e.g. {to} again")).unwrap_or_default()
        ),
        None => format!(
            "Re-render the recorded artifact's unit with a same-artifact reinstall (it does not start the node): sudo \
             qaspa-operator install --from DIR --expect-seal S --expect-commit {commit}; then restart it"
        ),
    }
}

/// Review 4915559692: WHAT starts (or keeps) the unit only when its next start is the recorded artifact (see
/// `node_transition_settled`), and never on data bound to a newer node DB than that artifact supports.
pub fn settled_artifact(record: &Value, next: &NextStart, what: &str) -> Result<(), String> {
    let commit = record["artifact"]["commit"].as_str().unwrap_or("C");
    let recorded = record["artifact"]["node_bin"].as_str().unwrap_or_default();
    let note = closed_note(record);
    if db_bound(record).is_some() {
        return Err(format!("{what} is refused{note}: {}; {KEPT}", repair(record)));
    }
    let mut differs = Vec::new();
    for (source, observed) in [("the unit file", &next.unit_file), ("systemd's loaded unit", &next.loaded)] {
        match observed {
            Ok(dir) if !recorded.is_empty() && dir == Path::new(recorded) => {}
            Ok(dir) => differs.push(format!("{source} starts {}/kaspad", dir.display())),
            Err(e) => differs.push(format!("{source} cannot be read ({e})")),
        }
    }
    if differs.is_empty() {
        return Ok(());
    }
    // A completed install always records its node-bin; a record without one admits no next start.
    let recorded = if recorded.is_empty() { "none recorded".to_owned() } else { recorded.to_owned() };
    Err(format!(
        "{what} is refused: the node unit's next start is not the recorded artifact {commit} (node-bin {recorded}){note}: \
         {}. An ordinary start would run an artifact that no install or update has verified. {}; {KEPT}",
        differs.join("; "),
        repair(record)
    ))
}

/// Review 4915559692: a start of a running unit changes nothing, so WHAT may report the running process as the node only
/// when it is the recorded artifact's verified kaspad (RUNNING is `running_view`); a restart replaces it.
pub fn runs_recorded(record: &Value, running: &Value, what: &str) -> Result<(), String> {
    if running["status"] == "ok" && running["matches_record"] == true {
        return Ok(());
    }
    let commit = record["artifact"]["commit"].as_str().unwrap_or("C");
    let seen = if running["status"] == "ok" {
        format!("runs {} (sealed for its node-bin: {})", running["path"].as_str().unwrap_or("?"), running["verified"])
    } else {
        format!("its process cannot be observed ({})", running["reason"].as_str().unwrap_or("unavailable"))
    };
    Err(format!(
        "{what} is refused: the unit is running but {seen}, not the recorded artifact {commit}'s verified kaspad{}; {what} \
         would report that process as the node. act restart replaces it with the unit's next start, which is the recorded \
         artifact; {KEPT}",
        closed_note(record)
    ))
}

/// The activation check's own observation of what will start: NODE_BIN comes from the unit's `ExecCondition` argument,
/// so the unit file on disk (readable by the service user) must start kaspad from the same node-bin. A unit whose
/// ExecCondition names one node-bin while its `ExecStart` runs another (an edited or partially rewritten unit) is not
/// admitted on the argument alone. An unreadable unit file gives no second observation and leaves the argument.
pub fn activation_unit_agrees(config: &Config, node_bin: &Path) -> Result<(), String> {
    unit_text_agrees(fs::read_to_string(unit_path(config)).ok().as_deref(), node_bin)
}

fn unit_text_agrees(text: Option<&str>, node_bin: &Path) -> Result<(), String> {
    let Some(text) = text else { return Ok(()) };
    match unit_file_node_bin(text) {
        Ok(dir) if dir == node_bin => Ok(()),
        Ok(dir) => Err(format!(
            "not started: the unit's activation check names node-bin {} but its unit file starts {}/kaspad; a unit that \
             disagrees with itself is not admitted. A same-artifact install re-renders the recorded unit",
            node_bin.display(),
            dir.display()
        )),
        Err(e) => Err(format!("not started: the unit file has {e}")),
    }
}

/// Review of 980e75e2 (C/N, option 2): whether RECORD's `update.stage=switching` was recorded in an earlier boot than
/// BOOT (this boot's `/proc/sys/kernel/random/boot_id`). The update writes `update.boot_id` with the `switching` record;
/// a record without it (an older helper), or a boot ID that cannot be read, counts as an earlier boot (fail closed).
/// Such a switch was interrupted by a reboot: its target never verified, so it is not started at boot, and the next
/// `update` to it recovers the recorded artifact instead of resuming the switch (see `update::interrupted_switch`).
pub fn switch_interrupted_by_reboot(record: &Value, boot: &str) -> bool {
    record["update"]["stage"] == "switching"
        && (boot.is_empty() || record["update"]["boot_id"].as_str().is_none_or(|recorded| recorded != boot))
}

/// The node DB cannot have been migrated by the update's target: both versions are recorded and the data's bound
/// (`max_node_db_version`, raised to the target's before the switch) is not above the recorded artifact's. Anything
/// else, including a missing value, counts as possibly migrated.
pub fn same_node_db(record: &Value) -> bool {
    matches!(
        (record["max_node_db_version"].as_u64(), record["artifact"]["node_db_version"].as_u64()),
        (Some(max), Some(own)) if max <= own
    )
}

/// What a switch interrupted by a reboot leaves to do (see `switch_interrupted_by_reboot`): on the same node DB the
/// existing durable recovery of the recorded artifact through `update` to the target; on possibly migrated data no
/// downgrade, the data kept, and an explicit recovery.
pub fn interrupted_switch_recovery(record: &Value) -> String {
    let commit = record["artifact"]["commit"].as_str().unwrap_or("C");
    let to = record["update"]["to"].as_str().unwrap_or("B");
    let head = format!(
        "the switch to {to} was interrupted by a reboot (update.stage=switching from an earlier boot); {to} never \
         verified, so it is not started after the reboot"
    );
    if same_node_db(record) {
        return format!(
            "{head}. Recover {commit} on the same node DB with a new operation ID: sudo qaspa-operator update --artifact \
             qaspa-node-role-{to}.tar --expect-seal S --expect-commit {to}; it does not start {to}: it records \
             update.stage=restoring durably before it changes the unit, restores {commit}'s kept unit, starts {commit} only \
             if the node ran before the switch and the unit is enabled, verifies it and clears the transition"
        );
    }
    format!(
        "{head}, and {commit} is not started on the data either: the data's node DB bound ({}) is above {commit}'s ({}) \
         or not recorded, so {to} may have migrated it; the data is kept and nothing is downgraded. Explicit recovery: \
         an explicit verified update to an artifact that supports that node DB, e.g. {to} again with a new operation ID \
         (sudo qaspa-operator update --artifact qaspa-node-role-{to}.tar --expect-seal S --expect-commit {to}; the unit \
         stays stopped, then sudo qaspa-operator act start verifies the start), or restore {commit}'s data from a backup \
         taken before the update (the existing restore path) before pointing the unit back",
        version(&record["max_node_db_version"]),
        version(&record["artifact"]["node_db_version"])
    )
}

fn version(v: &Value) -> String {
    v.as_u64().map_or("not recorded".into(), |v| format!("node DB v{v}"))
}

/// The node unit's activation check (`ExecCondition=`; reviews 6329495519, 4915559692), so that the record also decides
/// when systemd starts the unit without a helper request (boot, a reload, `Restart=`). NODE_BIN is the unit's own
/// rendered node-bin (the same `@NODE_BIN@` as its `ExecStart`); BOOT is this boot's ID. It may start only:
/// - the recorded artifact's node-bin, except on data bound to a newer node DB than that artifact supports (an update
///   across DB versions, failed or unresolved at any stage: B may have opened the data);
/// - the in-flight target `/opt/qaspa/node-bin/<update.to>` at `update.stage=finalizing` (B already ran verified) and
///   at `switching` recorded in this boot (the update's own restart, or `Restart=` while it waits for B).
///
/// Any other unit is skipped: the target of a `switching` recorded in an earlier boot (review of 980e75e2: a switch
/// interrupted by a reboot never verified its target, so the boot does not start it; `update` to it then recovers the
/// recorded artifact durably, see `interrupted_switch_recovery`), the rejected successor after a `failed` update or
/// during `restoring` (the same-B retry then restores, starts and verifies A), or anything else.
pub fn activation_allowed(record: &Value, node_bin: &Path, boot: &str) -> Result<(), String> {
    let commit = record["artifact"]["commit"].as_str().unwrap_or("C");
    let recorded = record["artifact"]["node_bin"].as_str().unwrap_or_default();
    let stage = record["update"]["stage"].as_str();
    let to = record["update"]["to"].as_str().filter(|to| hex(to, 40));
    let interrupted = switch_interrupted_by_reboot(record, boot);
    let in_flight = record["stage"] == "final"
        && (stage == Some("finalizing") || (stage == Some("switching") && !interrupted))
        && to.is_some_and(|to| Path::new(NODE_BIN_ROOT).join(to) == node_bin);
    if in_flight {
        return Ok(());
    }
    let is_recorded = !recorded.is_empty() && Path::new(recorded) == node_bin;
    if interrupted && !is_recorded {
        return Err(format!("not started: this unit starts {}; {}", node_bin.display(), interrupted_switch_recovery(record)));
    }
    if stage == Some("restoring") && !is_recorded {
        let to = to.unwrap_or("B");
        return Err(format!(
            "not started: {to} failed and the recovery of the recorded artifact (node-bin {recorded}) is unresolved \
             (update.stage=restoring); this unit starts {}. Retry the recovery with a new operation ID: sudo qaspa-operator \
             update --artifact qaspa-node-role-{to}.tar --expect-seal S --expect-commit {to}",
            node_bin.display()
        ));
    }
    let note = closed_note(record);
    if !is_recorded {
        return Err(format!(
            "not started: this unit starts {}, which is not the recorded artifact {commit} (node-bin {recorded}){note}. {}",
            node_bin.display(),
            repair(record)
        ));
    }
    // Review 4917516718: the bound is enforced whatever the transition says. During `switching`/`finalizing` it is
    // already raised to B's newer node DB, and the record cannot show whether B has opened (and migrated) the data, so
    // the recorded artifact is not started on it on the assumption that B never ran. This cross-version branch is
    // outside the qualified scope (README, support boundary of updates) and stays closed; the same-DB update never
    // raises the bound above the recorded artifact's.
    if db_bound(record).is_some() {
        let note = match stage {
            Some(s @ ("switching" | "finalizing" | "restoring")) => format!(
                " (the update to {} is unresolved at update.stage={s}; B may already have opened the data)",
                record["update"]["to"].as_str().unwrap_or("B")
            ),
            _ => note,
        };
        return Err(format!("not started{note}: {}", repair(record)));
    }
    Ok(())
}

/// What a node mutation observes on the host besides the record: the unit file's marker (`None`: no entry at the path;
/// `Some(None)`: unreadable or no marker line), the data directory's marker, and systemd's view of the unit.
struct NodeEvidence {
    unit_path: PathBuf,
    unit_marker: Option<Option<String>>,
    data_marker: Result<String, String>,
    unit: Result<BTreeMap<String, String>, String>,
}

/// Positive ownership evidence for a node mutation; every gap is listed.
fn positive_evidence(record: &Value, config: &Config, ev: &NodeEvidence) -> Result<(), Vec<String>> {
    let id = record["id"].as_str().unwrap_or_default();
    let unit_file = ev.unit_path.display();
    let mut missing = Vec::new();
    match &ev.unit_marker {
        Some(Some(m)) if !id.is_empty() && m == id => {}
        None => missing.push(format!("unit file {unit_file} is missing or unreadable")),
        Some(found) => missing.push(format!("unit file {unit_file} does not carry this installation's marker ({found:?})")),
    }
    let data_marker = config.appdir.join(MARKER);
    match &ev.data_marker {
        Ok(m) if !id.is_empty() && m == id => {}
        Ok(m) => missing.push(format!("data marker {} names {m:?}, not this installation", data_marker.display())),
        Err(e) => missing.push(format!(
            "data marker {} is missing or unreadable ({e}); the data directory is missing, empty or replaced",
            data_marker.display()
        )),
    }
    match &ev.unit {
        Err(e) => missing.push(format!("unit {} cannot be observed ({e})", config.unit)),
        Ok(props) => {
            let get = |k: &str| props.get(k).map(String::as_str).unwrap_or("");
            if get("LoadState") != "loaded" {
                missing.push(format!("systemd does not report unit {} loaded (LoadState {:?})", config.unit, get("LoadState")));
            } else if Path::new(get("FragmentPath")) != ev.unit_path {
                missing.push(format!("unit {} is loaded from {:?}, not {unit_file}", config.unit, get("FragmentPath")));
            }
        }
    }
    if missing.is_empty() { Ok(()) } else { Err(missing) }
}

/// The record names this configuration's instance, unit, profile and data directory, and has an installation ID.
pub fn canonical_target(record: &Value, config: &Config) -> Result<(), String> {
    if record["id"].as_str().is_none_or(str::is_empty) {
        return Err("the installation record has no installation ID; it is not adopted or changed".into());
    }
    let expected = [
        ("instance", json!(config.instance)),
        ("unit", json!(config.unit)),
        ("profile", json!(config.profile)),
        ("appdir", json!(config.appdir)),
    ];
    for (key, want) in expected {
        if record[key] != want {
            return Err(format!(
                "the installation record names {key} {} but this configuration names {want}; it is not adopted or changed",
                record[key]
            ));
        }
    }
    Ok(())
}

/// The executable a running unit actually runs: the path and SHA-256 of `/proc/<MainPID>/exe`, verified against the
/// SHA256SUMS of the node-bin it runs from. Reading another user's process image needs administrative access;
/// without it the observation is unavailable, never guessed.
pub fn running_exe(service: &Value, binary: &str, what: &str) -> Value {
    let Some(pid) = service["main_pid"].as_u64().filter(|_| service["state"] == "running") else {
        return unavailable(format!("the {what} unit is not running"));
    };
    let exe = PathBuf::from(format!("/proc/{pid}/exe"));
    let observed = fs::read_link(&exe).and_then(|path| settings::sha256_file(&exe).map(|sha| (path, sha)));
    let (path, sha) = match observed {
        Ok(v) => v,
        Err(e) => {
            return unavailable(format!("{}: {e} (observing the running executable needs administrative access)", exe.display()));
        }
    };
    let node_bin = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let listed = listed_sum(&node_bin, binary);
    json!({
        "status": "ok", "source": exe, "main_pid": pid, "invocation_id": service["invocation_id"], "path": path,
        "sha256": sha, "node_bin": node_bin, "verified": listed.as_deref() == Ok(sha.as_str()),
        "listed_sha256": listed.as_ref().ok(), "reason": listed.err(),
    })
}

/// `status.install.running` (review 4904932723): the node executable actually running, separate from the recorded
/// artifact. During an update at `switching` or `finalizing` the record still names A while B may run; `commit` is the
/// node-bin directory it runs from and `matches_record` says whether that is the recorded artifact's verified kaspad.
pub fn running_view(service: &Value, recorded: &Value) -> Value {
    let mut run = running_exe(service, "kaspad", "node");
    if run["status"] == "ok" {
        let node_bin = run["node_bin"].as_str().unwrap_or_default().to_owned();
        run["commit"] = Path::new(&node_bin).file_name().map(|n| n.to_string_lossy().into_owned()).into();
        run["matches_record"] = (run["verified"] == true && recorded["node_bin"].as_str() == Some(node_bin.as_str())).into();
    }
    run
}

/// TCP ports in LISTEN on this host. A table that cannot be read is an error, never "no ports in use" (#127). Only a
/// missing `/proc/net/tcp6` is empty: the kernel has no IPv6.
pub(crate) fn listening_ports() -> Result<Vec<u16>, String> {
    listening_ports_in(Path::new("/proc/net/tcp"), Path::new("/proc/net/tcp6"))
}

/// The same tables as `listening_ports`, with each listening socket's inode: `doctor` matches them against a process's
/// descriptors. One reader for both.
pub(crate) fn listening_sockets() -> Result<Vec<(u16, u64)>, String> {
    listening_sockets_in(Path::new("/proc/net/tcp"), Path::new("/proc/net/tcp6"))
}

fn listening_ports_in(tcp: &Path, tcp6: &Path) -> Result<Vec<u16>, String> {
    listening_sockets_in(tcp, tcp6).map(|sockets| sockets.into_iter().map(|(port, _)| port).collect())
}

fn listening_sockets_in(tcp: &Path, tcp6: &Path) -> Result<Vec<(u16, u64)>, String> {
    let unreadable = |path: &Path, e: std::io::Error| format!("the port table {} cannot be read: {e}", path.display());
    let mut text = fs::read_to_string(tcp).map_err(|e| unreadable(tcp, e))?;
    match fs::read_to_string(tcp6) {
        Ok(more) => text.extend(more.lines().skip(1).map(|l| format!("\n{l}"))),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(unreadable(tcp6, e)),
    }
    let mut lines = text.lines();
    if !lines.next().is_some_and(|header| header.trim_start().starts_with("sl")) {
        return Err(format!("the port table {} has no header", tcp.display()));
    }
    let mut sockets = Vec::new();
    for line in lines {
        let cols: Vec<&str> = line.split_whitespace().collect();
        if cols.get(3) == Some(&"0A")
            && let Some(port) = cols.get(1).and_then(|a| a.rsplit(':').next()).and_then(|p| u16::from_str_radix(p, 16).ok())
        {
            sockets.push((port, cols.get(9).and_then(|i| i.parse().ok()).unwrap_or(0)));
        }
    }
    Ok(sockets)
}

fn available_bytes(mut path: &Path) -> Option<u64> {
    while !path.exists() {
        path = path.parent()?;
    }
    observe::disk_view(path)["available_bytes"].as_u64()
}

/// Host checks before any change: ports, space for the data and the payload.
fn preflight(config: &Config, art: &Artifact, unit_running: bool) -> Vec<String> {
    let mut problems = Vec::new();
    if !unit_running {
        match listening_ports() {
            Ok(ports) => {
                for port in ports.into_iter().filter(|p| NODE_PORTS.contains(p)) {
                    problems.push(format!("port {port} is already in use by another process"));
                }
            }
            Err(e) => problems.push(format!("{e}; whether the node ports are free is not known")),
        }
    }
    if available_bytes(&config.appdir).is_none_or(|b| b < MIN_DATA_BYTES) {
        problems.push(format!("less than {} GiB free for {}", MIN_DATA_BYTES >> 30, config.appdir.display()));
    }
    let payload: u64 = art.sums.keys().filter_map(|f| fs::metadata(art.dir.join(f)).ok()).map(|m| m.len()).sum();
    if available_bytes(Path::new(NODE_BIN_ROOT)).is_none_or(|b| b < payload * 3) {
        problems.push(format!("less than {} MiB free for {NODE_BIN_ROOT}", (payload * 3) >> 20));
    }
    if !Path::new("/run/systemd/system").is_dir() {
        problems.push("systemd is not the running service manager".into());
    }
    problems
}

pub fn run_cmd(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program).args(args).output().map_err(|e| format!("{program}: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(format!("{program} {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()))
    }
}

fn io(context: impl std::fmt::Display) -> impl FnOnce(std::io::Error) -> String {
    move |e| format!("{context}: {e}")
}

/// The sum a placed node-bin's SHA256SUMS lists for NAME (written by `place_node_bin` from the artifact's seal).
pub fn listed_sum(node_bin: &Path, name: &str) -> Result<String, String> {
    let path = node_bin.join("SHA256SUMS");
    let sums = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    sums_entry(&sums, name).ok_or(format!("{} lists no {name}", path.display()))
}

fn sums_entry(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| l.strip_suffix(&format!("  {name}"))).filter(|s| hex(s, 64)).map(str::to_owned)
}

fn node_bin_sums(art: &Artifact) -> String {
    NODE_BIN_FILES.iter().map(|(name, path)| format!("{}  {name}\n", art.sums[*path])).collect()
}

/// Place the versioned read-only node-bin directory; an existing one is verified, never rewritten.
pub fn place_node_bin(art: &Artifact) -> Result<PathBuf, String> {
    let dst = Path::new(NODE_BIN_ROOT).join(&art.commit);
    let sums = node_bin_sums(art);
    let check = |dir: &Path| -> Result<(), String> {
        for (name, path) in NODE_BIN_FILES {
            if settings::sha256_file(&dir.join(name)).map_err(io(name))? != art.sums[path] {
                return Err(format!("{} differs from the sealed {path}", dir.join(name).display()));
            }
        }
        Ok(())
    };
    if dst.exists() {
        if fs::read_to_string(dst.join("SHA256SUMS")).ok().as_deref() != Some(sums.as_str()) {
            return Err(format!("{} exists with other content; placed binaries are never rewritten", dst.display()));
        }
        check(&dst)?;
        return Ok(dst);
    }
    fs::create_dir_all(NODE_BIN_ROOT).map_err(io(NODE_BIN_ROOT))?;
    let tmp = Path::new(NODE_BIN_ROOT).join(format!(".{}.partial", art.commit));
    if tmp.exists() {
        // Our own staging from an interrupted run: nothing outside it was changed.
        let _ = run_cmd("chmod", &["-R", "u+w", &tmp.to_string_lossy()]);
        fs::remove_dir_all(&tmp).map_err(io(tmp.display()))?;
    }
    fs::create_dir(&tmp).map_err(io(tmp.display()))?;
    for (name, path) in NODE_BIN_FILES {
        fs::copy(art.dir.join(path), tmp.join(name)).map_err(io(path))?;
        let mode = if name.ends_with(".json") { 0o444 } else { 0o555 };
        fs::set_permissions(tmp.join(name), fs::Permissions::from_mode(mode)).map_err(io(name))?;
        sync(&tmp.join(name))?;
    }
    // SHA256SUMS last: write_atomic also syncs the staging directory, so every entry above is durable with it.
    write_atomic(&tmp.join("SHA256SUMS"), sums.as_bytes(), 0o444).map_err(io("SHA256SUMS"))?;
    check(&tmp)?;
    fs::set_permissions(&tmp, fs::Permissions::from_mode(0o555)).map_err(io(tmp.display()))?;
    fs::rename(&tmp, &dst).map_err(io(dst.display()))?;
    sync(Path::new(NODE_BIN_ROOT))?;
    Ok(dst)
}

/// fsync a file or directory. Copied payload must be on disk before the rename that publishes it: otherwise a power
/// loss can keep the renamed directory with empty or short files (delayed allocation), which the next run then
/// refuses as "differs from the sealed" while the unit already points at it.
fn sync(path: &Path) -> Result<(), String> {
    fs::File::open(path).and_then(|f| f.sync_all()).map_err(io(format!("sync {}", path.display())))
}

fn ensure_user() -> Result<(u32, u32), String> {
    if run_cmd("id", &["-u", "qaspa"]).is_err() {
        run_cmd(
            "useradd",
            &["--system", "--home-dir", "/var/lib/qaspa", "--no-create-home", "--shell", "/usr/sbin/nologin", "qaspa"],
        )?;
    }
    let uid = run_cmd("id", &["-u", "qaspa"])?.parse().map_err(|e| format!("uid: {e}"))?;
    let gid = run_cmd("id", &["-g", "qaspa"])?.parse().map_err(|e| format!("gid: {e}"))?;
    Ok((uid, gid))
}

/// Whether the data directory still needs its owner and mode: a real (not symlinked) directory without the marker and
/// without entries, as `create_dir` leaves it when an install is interrupted before `chown` (review 4907401984). The
/// marker is written only after owner and mode, so a directory with the marker, or with any content, is never changed.
fn appdir_unprepared(appdir: &Path) -> bool {
    fs::symlink_metadata(appdir).is_ok_and(|m| m.is_dir()) && !appdir.join(MARKER).exists() && !dir_has_entries(appdir)
}

fn prepare_appdir(config: &Config, record: &Value) -> Result<(), String> {
    // Recheck after placement. A completed install must never enter the data directory preparation path.
    if record["stage"] == "final" {
        return completed_data(config, Some(record));
    }

    let (uid, gid) = ensure_user()?;
    if let Some(parent) = config.appdir.parent() {
        fs::create_dir_all(parent).map_err(io(parent.display()))?;
    }
    if !config.appdir.exists() {
        fs::create_dir(&config.appdir).map_err(io(config.appdir.display()))?;
    }
    if appdir_unprepared(&config.appdir) {
        std::os::unix::fs::chown(&config.appdir, Some(uid), Some(gid)).map_err(io("chown appdir"))?;
        fs::set_permissions(&config.appdir, fs::Permissions::from_mode(0o750)).map_err(io("appdir mode"))?;
    }
    let marker = config.appdir.join(MARKER);
    if marker.exists() {
        return owned_data(config, record);
    }
    let id = record["id"].as_str().unwrap_or_default();
    write_data_marker(&config.appdir, id).map_err(io(marker.display()))
}

fn write_data_marker(appdir: &Path, id: &str) -> std::io::Result<()> {
    let marker = appdir.join(MARKER);
    let tmp = atomic_tmp(&marker);
    // Preserve interrupted install recovery without opening the old staging entry for writing.
    if marker_staged(appdir, id) {
        fs::remove_file(&tmp)?;
    }
    // The service user owns this directory. Refuse occupied staging entries and use the descriptor for chmod.
    let mut file = fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
    writeln!(file, "{id}")?;
    file.set_permissions(fs::Permissions::from_mode(0o444))?;
    file.sync_all()?;
    fs::rename(&tmp, marker)?;
    fs::File::open(appdir)?.sync_all()?;
    Ok(())
}

fn same_tree(a: &Path, b: &Path) -> bool {
    let list = |d: &Path| {
        fs::read_dir(d).ok().map(|r| r.filter_map(|e| e.ok().map(|e| e.file_name())).collect::<std::collections::BTreeSet<_>>())
    };
    match (list(a), list(b)) {
        (Some(x), Some(y)) if x == y => x.iter().all(|n| fs::read(a.join(n)).ok() == fs::read(b.join(n)).ok()),
        _ => false,
    }
}

pub fn link_helper(node_bin: &Path) -> Result<(), String> {
    let link_tmp = Path::new(HELPER_LINK).with_extension("partial");
    let _ = fs::remove_file(&link_tmp);
    symlink(node_bin.join("qaspa-operator"), &link_tmp).map_err(io(link_tmp.display()))?;
    fs::rename(&link_tmp, HELPER_LINK).map_err(io(HELPER_LINK))?;
    // The rename must be durable before a record names this node-bin (review 6323590102).
    sync(Path::new(HELPER_LINK).parent().unwrap_or(Path::new("/")))
}

pub fn publish_cockpit(art: &Artifact) -> Result<(), String> {
    let src = art.dir.join("operator/cockpit/qaspa");
    let old = Path::new(COCKPIT_DIR).with_file_name(".qaspa.old");
    restore_interrupted_swap(Path::new(COCKPIT_DIR), &old)?;
    if same_tree(&src, Path::new(COCKPIT_DIR)) {
        return Ok(());
    }
    let stage = Path::new(COCKPIT_DIR).with_file_name(".qaspa.partial");
    for d in [&stage, &old] {
        if d.exists() {
            fs::remove_dir_all(d).map_err(io(d.display()))?;
        }
    }
    fs::create_dir_all(&stage).map_err(io(stage.display()))?;
    for entry in fs::read_dir(&src).map_err(io(src.display()))? {
        let name = entry.map_err(|e| e.to_string())?.file_name();
        fs::copy(src.join(&name), stage.join(&name)).map_err(io(stage.display()))?;
        fs::set_permissions(stage.join(&name), fs::Permissions::from_mode(0o644)).map_err(io("cockpit mode"))?;
        sync(&stage.join(&name))?;
    }
    fs::set_permissions(&stage, fs::Permissions::from_mode(0o755)).map_err(io("cockpit dir"))?;
    sync(&stage)?;
    swap_dir(&stage, Path::new(COCKPIT_DIR), &old)?;
    sync(Path::new(COCKPIT_DIR).parent().unwrap_or(Path::new("/")))
}

/// Review 4911462569: an interruption between `swap_dir`'s two renames leaves `old` as the only copy of the published
/// directory. Put it back before a new publication removes leftovers, so a failed copy or sync afterwards still leaves
/// the previous page in place.
fn restore_interrupted_swap(dst: &Path, old: &Path) -> Result<(), String> {
    if fs::symlink_metadata(dst).is_err() && fs::symlink_metadata(old).is_ok_and(|m| m.is_dir()) {
        fs::rename(old, dst).map_err(io(format!("restore {} from {}", dst.display(), old.display())))?;
    }
    Ok(())
}

/// Replace `dst` by `stage`, keeping the previous `dst` as `old` until the new one is in place. If the second rename
/// fails the previous directory is put back, so `dst` is never left missing.
pub fn swap_dir(stage: &Path, dst: &Path, old: &Path) -> Result<(), String> {
    let had = dst.exists();
    if had {
        fs::rename(dst, old).map_err(io(dst.display()))?;
    }
    if let Err(e) = fs::rename(stage, dst) {
        let restored =
            if had { fs::rename(old, dst).map(|_| "previous page restored").unwrap_or("previous page NOT restored") } else { "" };
        return Err(format!("{}: {e}; {restored}", dst.display()));
    }
    let _ = fs::remove_dir_all(old);
    Ok(())
}

/// Render the artifact's unit template for this node-bin and instance; unchanged content is not rewritten.
pub fn render_unit(config: &Config, art: &Artifact, node_bin: &Path, id: &str) -> Result<(), String> {
    let template = fs::read_to_string(art.dir.join("operator/systemd/qaspa-node.service")).map_err(io("unit template"))?;
    let unit = template.replace("@NODE_BIN@", &node_bin.to_string_lossy()).replace("@INSTANCE_ID@", id);
    if fs::read_to_string(unit_path(config)).ok().as_deref() != Some(unit.as_str()) {
        write_atomic(&unit_path(config), unit.as_bytes(), 0o644).map_err(io(unit_path(config).display()))?;
    }
    Ok(())
}

/// Helper link, Cockpit package, unit and default configs. Existing settings are never replaced.
fn publish(config: &Config, art: &Artifact, node_bin: &Path, id: &str) -> Result<(), String> {
    link_helper(node_bin)?;
    publish_cockpit(art)?;
    render_unit(config, art, node_bin, id)?;
    fs::create_dir_all("/etc/qaspa").map_err(io("/etc/qaspa"))?;
    service_readable_dir(Path::new("/etc/qaspa"))?;
    for (target, source) in [(OPERATOR_CONFIG, "operator/config/operator.json"), (settings::NODE_ENV, "operator/config/node.env")] {
        if !Path::new(target).exists() {
            let bytes = fs::read(art.dir.join(source)).map_err(io(source))?;
            write_atomic(Path::new(target), &bytes, 0o644).map_err(io(target))?;
        }
    }
    run_cmd("systemctl", &["daemon-reload"])?;
    Ok(())
}

/// Review 4917516718: the unit's activation check runs as the service user and fails closed without the record and
/// the configuration, so their directories must be readable and searchable by others whatever the installer's umask
/// (they hold no secrets; the files themselves are written 0644). Only the missing other/group read and search bits are
/// added; nothing else about the directory changes.
fn service_readable_dir(dir: &Path) -> Result<(), String> {
    let mode = fs::metadata(dir).map_err(io(dir.display()))?.permissions().mode() & 0o7777;
    if mode & 0o055 != 0o055 {
        fs::set_permissions(dir, fs::Permissions::from_mode(mode | 0o055)).map_err(io(dir.display()))?;
    }
    Ok(())
}

pub(crate) fn artifact_json(art: &Artifact, node_bin: &Path) -> Value {
    json!({ "commit": art.commit, "seal": art.seal, "node_bin": node_bin, "node_db_version": art.db_version,
            "admission_contract": art.admission_contract })
}

/// Review 4907402004: the durability step `write_atomic` ends with (fsync of the record file and of the state
/// directory), repeated for a record that was observed replaced after its write reported an error.
pub fn sync_record(config: &Config) -> Result<(), String> {
    sync(&record_path(&config.state_dir))?;
    sync(&config.state_dir)
}

pub fn save_record(config: &Config, record: &mut Value, stage: &str) -> Result<(), String> {
    record["stage"] = stage.into();
    record["updated_at"] = timestamp(now_ms()).into();
    let bytes = serde_json::to_string_pretty(record).expect("serializable record");
    write_atomic(&record_path(&config.state_dir), bytes.as_bytes(), 0o644).map_err(io("instance record"))
}

/// Bind an install to exactly one artifact. An existing record, at any stage, must carry the same profile,
/// commit and seal, and the data must not have seen a newer node DB. A different artifact is an update (or a
/// foreign state) and is never installed, resumed or published over the instance here.
pub fn admit(existing: Option<&Value>, art: &Artifact, profile: &str) -> Result<(), String> {
    let Some(r) = existing else { return Ok(()) };
    if r["profile"] != profile {
        return Err(format!("the instance has profile {}, not {profile}", r["profile"]));
    }
    let bound = &r["artifact"];
    if bound["commit"] != art.commit.as_str() || bound["seal"] != art.seal.as_str() {
        return Err(format!(
            "the instance (stage {}) is bound to artifact {} with seal {}; artifact {} is not installed over it \
             (finish or resume the same install, then use update)",
            r["stage"], bound["commit"], bound["seal"], art.commit
        ));
    }
    if let Some(max) = r["max_node_db_version"].as_u64()
        && art.db_version < max
    {
        return Err(format!("unsupported DB transition: the artifact supports node DB v{} but the data is v{max}", art.db_version));
    }
    // An unfinished update transition belongs to `update` (review 4900754771): a same-A reinstall would publish A's
    // unit under a running B and leave the record and the next start disagreeing.
    // `restoring` is a failed B whose recovery of A is not yet verified: the record keeps it until `update` to B
    // verifies A again (review 4904905199).
    if matches!(r["update"]["stage"].as_str(), Some("switching" | "finalizing" | "restoring")) {
        return Err(format!(
            "an update to {} is unfinished (stage {}); finish it with `update` to that artifact before reinstalling",
            r["update"]["to"], r["update"]["stage"]
        ));
    }
    Ok(())
}

/// A fresh instance record. The reservation already binds the artifact (commit, seal, DB version) and profile, so
/// an interrupted install can only be resumed with the same artifact.
fn new_record(config: &Config, art: &Artifact) -> Value {
    json!({
        "schema": "qaspa.operator.instance.v1", "id": uuid::Uuid::new_v4().to_string(), "instance": config.instance,
        "role": "node", "profile": config.profile, "unit": config.unit, "appdir": config.appdir,
        "created_at": timestamp(now_ms()),
        "artifact": artifact_json(art, &Path::new(NODE_BIN_ROOT).join(&art.commit)), "previous_artifact": Value::Null,
        "max_node_db_version": art.db_version,
    })
}

/// Test-only fault injection (deterministic interruption and race regressions). Inert unless the variable is set.
/// `QASPA_OPERATOR_FAULT=<stage>` ends the process right after that stage, like a crash;
/// `QASPA_OPERATOR_FAULT=pause:<stage>` stops there instead: one line on stderr, then the process sleeps (at most
/// 10 minutes, then exits like a crash) with everything written so far left as it is, so that a test can cut the
/// power at exactly that point;
/// `QASPA_OPERATOR_PAUSE_BEFORE_LOCK=<file>` creates FILE after the read-only checks and waits until it is removed.
/// Stages: install `reserved`, `placed`, `published`, `started`; update `switched` (record at `switching`, B's
/// node-bin placed and B's unit rendered and loaded, before the restart); config `settings-saved` (the settings file
/// written, before the restart or the final record); operations `worker-started` (a dispatched worker started, its
/// reservation not yet taken) and `op-running` (taken and recorded as running under the host lock, before the
/// systemctl call). A detached submission passes the variable on to its worker (`systemd-run --setenv`).
pub(crate) fn fault(stage: &str) {
    match fault_action(std::env::var("QASPA_OPERATOR_FAULT").ok().as_deref(), stage) {
        None => {}
        Some(Fault::Exit) => {
            eprintln!("qaspa-operator: injected fault after stage {stage}");
            std::process::exit(70);
        }
        Some(Fault::Pause) => {
            eprintln!("qaspa-operator: injected pause after stage {stage} (pid {})", std::process::id());
            std::thread::sleep(std::time::Duration::from_secs(600));
            eprintln!("qaspa-operator: injected pause after stage {stage} expired");
            std::process::exit(70);
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Fault {
    Exit,
    Pause,
}

/// What `QASPA_OPERATOR_FAULT=VALUE` does at STAGE: nothing unless VALUE names exactly this stage.
fn fault_action(value: Option<&str>, stage: &str) -> Option<Fault> {
    match value? {
        v if v == stage => Some(Fault::Exit),
        v if v.strip_prefix("pause:") == Some(stage) => Some(Fault::Pause),
        _ => None,
    }
}

async fn pause_before_lock() {
    let Ok(path) = std::env::var("QASPA_OPERATOR_PAUSE_BEFORE_LOCK") else { return };
    if fs::write(&path, b"paused\n").is_err() {
        return;
    }
    for _ in 0..3000 {
        if !Path::new(&path).exists() {
            return;
        }
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

/// Review 4911462582: a retained install operation ID answers with its original result (or a conflict for other
/// parameters) before the current host is admitted, as `update` and the detached actions do: after A's install and an
/// update to B, A's install ID returns A's receipt, not a refusal because the record now names B. The answer comes from
/// `begin` under the lock. An ID that expires between this read and the lock is admitted like a new install: nothing
/// was recorded, and dropping the run releases the lock.
async fn replay_retained(config: &Config, params: &Value, op: &OpArgs) -> Option<(Value, u8)> {
    let id = op.op_id.as_deref()?;
    if !crate::op_retained(config, id) {
        return None;
    }
    match begin(config, Action::Install, params.clone(), op).await {
        Begin::Done(value, code) => Some((value, code)),
        Begin::Run(_) => None,
    }
}

pub async fn install(from: &Path, expect_seal: &str, expect_commit: &str, op_id: Option<String>) -> (Value, u8) {
    let config = match load_config(&from.join("operator/config/operator.json")) {
        Ok(config) => config,
        Err(e) => return (response("invalid", format!("artifact helper config: {e}"), json!({})), 2),
    };
    // Everything up to `begin` only reads: a refused install leaves the host as it was.
    let art = match check_artifact(from, expect_seal, expect_commit, &config.profile) {
        Ok(art) => art,
        Err(e) => return (response("refused", format!("artifact rejected: {e}; nothing installed"), json!({})), 3),
    };
    let op = OpArgs { op_id, detach: false, worker: false };
    let params = json!({ "commit": art.commit, "seal": art.seal, "profile": config.profile, "node_db_version": art.db_version });
    if let Some(replayed) = replay_retained(&config, &params, &op).await {
        return replayed;
    }
    let existing = match inspect_host(&config) {
        Ok(existing) => existing,
        Err(foreign) => {
            let message = "a foreign or unrecognised installation is present; it is not adopted or changed";
            return (response("refused", message, json!({ "foreign": foreign })), 3);
        }
    };
    if let Err(e) = admit(existing.as_ref(), &art, &config.profile).and_then(|_| completed_data(&config, existing.as_ref())) {
        return (response("refused", format!("{e}; nothing changed"), json!({})), 3);
    }
    let running = observe::service_view(&config.unit)["state"] == "running";
    let problems = preflight(&config, &art, existing.is_some() && running);
    if !problems.is_empty() {
        return (response("refused", "host preflight failed; nothing changed", json!({ "problems": problems })), 3);
    }
    pause_before_lock().await;
    let mut run: Box<Running> = match begin(&config, Action::Install, params, &op).await {
        Begin::Done(value, code) => return (value, code),
        Begin::Run(run) => run,
    };
    // Re-inspect under the lock: another installer may have run in between.
    let existing = match inspect_host(&config) {
        Ok(existing) => existing,
        Err(foreign) => return run.finish("final", Some("refused"), format!("foreign installation appeared: {foreign:?}")),
    };
    // Authoritative re-check under the lock: the record may have been created or completed since the read above.
    if let Err(e) = admit(existing.as_ref(), &art, &config.profile).and_then(|_| completed_data(&config, existing.as_ref())) {
        return run.finish("final", Some("refused"), format!("{e}; nothing changed"));
    }
    if let Err(e) = run.persist() {
        return run.finish("final", Some("failed"), e);
    }
    let first = existing.as_ref().is_none_or(|r| r["stage"] != "final");
    let mut record = existing.unwrap_or_else(|| new_record(&config, &art));
    let id = record["id"].as_str().unwrap_or_default().to_owned();
    let steps = async {
        service_readable_dir(&config.state_dir)?;
        if record["stage"].is_null() {
            save_record(&config, &mut record, "reserved")?;
            fault("reserved");
        }
        let node_bin = place_node_bin(&art)?;
        prepare_appdir(&config, &record)?;
        record["artifact"] = artifact_json(&art, &node_bin);
        let max = record["max_node_db_version"].as_u64().unwrap_or(0).max(art.db_version);
        record["max_node_db_version"] = max.into();
        if first {
            save_record(&config, &mut record, "placed")?;
            fault("placed");
        }
        publish(&config, &art, &node_bin, &id)?;
        run_cmd("systemctl", &["enable", &config.unit])?;
        fault("published");
        Ok::<PathBuf, String>(node_bin)
    };
    let node_bin = match steps.await {
        Ok(node_bin) => node_bin,
        Err(e) => {
            let stage = record["stage"].as_str().unwrap_or("none").to_owned();
            let message = format!("install stopped at stage {stage}: {e}; data kept; rerun the same install to resume");
            return run.finish("final", Some("failed"), message);
        }
    };
    run.op.target["artifact_commit"] = art.commit.clone().into();
    let (state, outcome, mut message) = if first {
        let started = crate::transition(&config, &mut run, UnitAction::Start, crate::Service::Node).await;
        fault("started");
        started
    } else {
        let s = observe::service_view(&config.unit)["state"].as_str().unwrap_or("unknown").to_owned();
        ("final", Some("succeeded"), format!("existing owned instance kept; unit {s} left as it was"))
    };
    if outcome == Some("succeeded")
        && let Err(e) = save_record(&config, &mut record, "final")
    {
        return run.finish("uncertain", None, format!("installed, but the instance record could not be written: {e}"));
    }
    message =
        format!("{} artifact {} at {}: {message}", if first { "installed" } else { "reinstalled" }, art.commit, node_bin.display());
    run.finish(state, outcome, message)
}

#[cfg(test)]
mod tests {
    /// The boot ID a unit test runs the activation check in.
    const NOW: &str = "boot-now";
    use super::*;

    /// What `systemctl show` reports for a unit that does not exist.
    fn absent_unit() -> BTreeMap<String, String> {
        BTreeMap::from([("LoadState".to_owned(), "not-found".to_owned())])
    }

    /// #127: an unobservable unit is not an absent one. On an otherwise clean host the inspection refuses.
    #[test]
    fn an_unobservable_unit_is_not_a_clean_host() {
        let dir = std::env::temp_dir().join(format!("qaspa-op-unobservable-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("state")).unwrap();
        let mut config = test_config(&dir.join("state"));
        config.appdir = dir.join("node");
        config.unit = "qaspa-operator-test-absent.service".into();
        if [OPERATOR_CONFIG, settings::NODE_ENV, HELPER_LINK, COCKPIT_DIR].iter().any(|p| fs::symlink_metadata(p).is_ok())
            || unit_path(&config).exists()
        {
            eprintln!("skipped: this host has an installation");
            return;
        }
        assert!(matches!(inspect_host_with(&config, Ok(absent_unit())), Ok(None)), "an absent unit on a clean host");
        let foreign = inspect_host_with(&config, Err("systemctl show: timed out after 5000 ms".into())).unwrap_err();
        assert_eq!(foreign.len(), 1, "{foreign:?}");
        assert!(foreign[0].contains("cannot be observed") && foreign[0].contains("timed out"), "{foreign:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    fn port_table(dir: &Path, name: &str, rows: &[&str]) -> PathBuf {
        let path = dir.join(name);
        let mut text = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n".to_owned();
        for row in rows {
            text.push_str(row);
            text.push('\n');
        }
        fs::write(&path, text).unwrap();
        path
    }

    /// #127: the port reader returns what is listening, an empty list only for a table with no listener, and an error for
    /// a table it cannot read.
    #[test]
    fn the_port_reader_reports_errors_and_empty_tables() {
        let dir = std::env::temp_dir().join(format!("qaspa-op-ports-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let listen = "   0: 00000000:40E2 00000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 1 1 0 100 0 0 10 0";
        let established =
            "   1: 0100007F:40E2 0100007F:9C40 01 00000000:00000000 00:00000000 00000000  1000        0 2 1 0 20 4 30 10 -1";
        let listen6 = "   0: 00000000000000000000000000000000:42D2 00000000000000000000000000000000:0000 0A 00000000:00000000 00:00000000 00000000  1000        0 3 1 0 100 0 0 10 0";
        let tcp = port_table(&dir, "tcp", &[listen, established]);
        let tcp6 = port_table(&dir, "tcp6", &[listen6]);
        assert_eq!(listening_ports_in(&tcp, &tcp6), Ok(vec![0x40E2, 0x42D2]));
        assert_eq!(listening_sockets_in(&tcp, &tcp6), Ok(vec![(0x40E2, 1), (0x42D2, 3)]), "with each socket's inode");
        // no IPv6 in the kernel: only the IPv4 table
        assert_eq!(listening_ports_in(&tcp, &dir.join("absent6")), Ok(vec![0x40E2]));
        // tables with no listener: empty, and that is a real answer
        let quiet = port_table(&dir, "quiet", &[established]);
        let quiet6 = port_table(&dir, "quiet6", &[]);
        assert_eq!(listening_ports_in(&quiet, &quiet6), Ok(vec![]));
        // the IPv4 table missing, a table that is a directory, an empty file: errors, never "no ports in use"
        assert!(listening_ports_in(&dir.join("absent"), &tcp6).unwrap_err().contains("cannot be read"));
        assert!(listening_ports_in(&tcp, &dir).unwrap_err().contains("cannot be read"));
        fs::write(dir.join("empty"), "").unwrap();
        assert!(listening_ports_in(&dir.join("empty"), &tcp6).unwrap_err().contains("no header"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn node_bin_sums_use_the_pilot_format() {
        let sums = NODE_BIN_FILES.iter().map(|(_, p)| (p.to_string(), "a".repeat(64))).collect();
        let art =
            Artifact { dir: PathBuf::new(), commit: "c".repeat(40), seal: "s".into(), db_version: 6, admission_contract: 2, sums };
        let text = node_bin_sums(&art);
        assert_eq!(text.lines().count(), 6);
        assert!(text.lines().all(|l| l.len() > 66 && &l[64..66] == "  " && !l[66..].contains('/')));
        assert_eq!(sums_entry(&text, "kaspad"), Some("a".repeat(64)));
        assert_eq!(sums_entry(&text, "stratum-bridge"), Some("a".repeat(64)));
        assert_eq!(sums_entry(&text, "daspa"), None);
        assert_eq!(sums_entry(&format!("{}  kaspad\n", "z".repeat(64)), "kaspad"), None, "not a sum");
    }

    #[test]
    fn artifact_check_rejects_bad_inputs_before_reading() {
        let dir = std::env::temp_dir().join("qaspa-operator-no-artifact");
        assert!(check_artifact(&dir, "ABC", &"a".repeat(40), "pq-devnet").unwrap_err().contains("lowercase hex"));
        assert!(check_artifact(&dir, &"a".repeat(64), &"a".repeat(40), "pq-devnet").unwrap_err().contains(SEAL));
    }

    #[test]
    fn artifact_check_enforces_seal_closed_set_and_profile() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-art-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("built-cli")).unwrap();
        let (chain, genesis) = observe::expected_identity("pq-devnet").unwrap();
        let commit = "c".repeat(40);
        let manifest = json!({"schema": MANIFEST_SCHEMA, "role": "node", "source": {"commit": commit},
            "profile": {"operator_profile": "pq-devnet", "chain_id": chain.to_string(), "genesis_hash": genesis.to_string()},
            "platform": {"os": "linux", "arch": "x86_64"}, "node_db_version": 6});
        let write = |manifest: &Value| {
            fs::create_dir_all(dir.join("operator/release")).unwrap();
            fs::write(dir.join("release-manifest.json"), manifest.to_string()).unwrap();
            fs::write(dir.join("source.txt"), format!("{commit}\n")).unwrap();
            for (_, p) in NODE_BIN_FILES.iter().filter(|(n, _)| *n != "release-manifest.json") {
                fs::write(dir.join(p), p.as_bytes()).unwrap();
            }
            let mut names = Vec::new();
            files_under(&dir, &dir, &mut names).unwrap();
            names.retain(|n| n != SEAL);
            names.sort();
            let seal: String = names.iter().map(|n| format!("{}  {n}\n", settings::sha256_file(&dir.join(n)).unwrap())).collect();
            fs::write(dir.join(SEAL), &seal).unwrap();
            revision(seal.as_bytes())
        };
        let seal = write(&manifest);
        let arch_ok = std::env::consts::ARCH == "x86_64";
        let result = check_artifact(&dir, &seal, &commit, "pq-devnet");
        assert_eq!(result.is_ok(), arch_ok, "{:?}", result.err());
        assert!(check_artifact(&dir, &"0".repeat(64), &commit, "pq-devnet").unwrap_err().contains("seal mismatch"));
        assert!(check_artifact(&dir, &seal, &"d".repeat(40), "pq-devnet").unwrap_err().contains("not the expected"));
        fs::write(dir.join("extra"), b"x").unwrap();
        assert!(check_artifact(&dir, &seal, &commit, "pq-devnet").unwrap_err().contains("sealed set"));
        fs::remove_file(dir.join("extra")).unwrap();
        fs::write(dir.join("built-cli/kaspad"), b"tampered").unwrap();
        assert!(check_artifact(&dir, &seal, &commit, "pq-devnet").unwrap_err().contains("SHA-256 mismatch"));
        let mut wrong = manifest.clone();
        wrong["profile"]["chain_id"] = "00".repeat(32).into();
        let seal = write(&wrong);
        assert!(check_artifact(&dir, &seal, &commit, "pq-devnet").unwrap_err().contains("wrong profile"));
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review of ddad64ba, P2-5: a failed swap must not leave the page directory missing.
    #[test]
    fn failed_swap_restores_the_previous_directory() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-swap-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (stage, dst, old) = (dir.join("stage"), dir.join("dst"), dir.join("old"));
        fs::create_dir_all(&dst).unwrap();
        fs::write(dst.join("index.html"), b"A").unwrap();
        // The stage does not exist: the second rename fails and A's page must come back.
        let err = swap_dir(&stage, &dst, &old).unwrap_err();
        assert!(err.contains("previous page restored"), "{err}");
        assert_eq!(fs::read(dst.join("index.html")).unwrap(), b"A");
        fs::create_dir_all(&stage).unwrap();
        fs::write(stage.join("index.html"), b"B").unwrap();
        swap_dir(&stage, &dst, &old).unwrap();
        assert_eq!(fs::read(dst.join("index.html")).unwrap(), b"B");
        assert!(!old.exists() && !stage.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review 4911462569: only the backup is left (interrupted between the renames); it is restored, not deleted.
    #[test]
    fn an_interrupted_swap_keeps_the_previous_directory() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-swap-cut-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let (dst, old) = (dir.join("dst"), dir.join("old"));
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("index.html"), b"A").unwrap();
        restore_interrupted_swap(&dst, &old).unwrap();
        assert_eq!(fs::read(dst.join("index.html")).unwrap(), b"A");
        assert!(!old.exists());
        // With the published directory present a leftover backup is not moved over it.
        fs::create_dir_all(&old).unwrap();
        fs::write(old.join("index.html"), b"stale").unwrap();
        restore_interrupted_swap(&dst, &old).unwrap();
        assert_eq!(fs::read(dst.join("index.html")).unwrap(), b"A");
        assert!(old.exists());
        let _ = fs::remove_dir_all(&dir);
    }

    fn art(commit: char, seal: char, db: u64) -> Artifact {
        Artifact {
            dir: PathBuf::new(),
            commit: commit.to_string().repeat(40),
            seal: seal.to_string().repeat(64),
            db_version: db,
            admission_contract: 2,
            sums: BTreeMap::new(),
        }
    }

    fn test_config(state_dir: &Path) -> Config {
        let mut c: Config = serde_json::from_str(include_str!("../../config/operator.json")).unwrap();
        c.state_dir = state_dir.to_owned();
        c
    }

    /// Review 4917516718: the activation check fails closed without a readable record, which the first start already
    /// has: the install saves the record (`reserved`, then `placed` with the placed node-bin) before it publishes the
    /// unit and enables and starts it. Each record the install leaves before the unit can start, read back as the
    /// service user would, admits the recorded node-bin and nothing else; the state directory is made searchable and
    /// readable whatever the installer's umask.
    #[test]
    fn the_first_start_already_has_a_record_that_admits_it() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-first-start-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
        let config = test_config(&dir);
        let a = art('a', '1', 6);
        let node_bin = Path::new(NODE_BIN_ROOT).join(&a.commit);
        let mut record = new_record(&config, &a);
        service_readable_dir(&config.state_dir).unwrap();
        assert_eq!(fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o755, "umask 077 state directory");
        save_record(&config, &mut record, "reserved").unwrap();
        record["artifact"] = artifact_json(&a, &node_bin);
        save_record(&config, &mut record, "placed").unwrap();
        // Here the install publishes the unit and enables and starts it: the unit's next start reads this record.
        assert_eq!(fs::metadata(record_path(&dir)).unwrap().permissions().mode() & 0o777, 0o644);
        let read = read_record(&dir).unwrap();
        assert_eq!(read["stage"], "placed");
        assert_eq!(activation_allowed(&read, &node_bin, NOW), Ok(()), "the first start");
        assert!(activation_allowed(&read, &Path::new(NODE_BIN_ROOT).join("b".repeat(40)), NOW).is_err());
        service_readable_dir(&dir).unwrap();
        assert_eq!(fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o755, "already readable: unchanged");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn reservation_binds_the_artifact_and_profile() {
        let config = test_config(Path::new("/var/lib/qaspa-operator"));
        let r = new_record(&config, &art('a', '1', 6));
        assert_eq!(r["artifact"]["commit"], "a".repeat(40));
        assert_eq!(r["artifact"]["seal"], "1".repeat(64));
        assert_eq!(r["artifact"]["node_db_version"], 6);
        assert_eq!(r["profile"], "pq-devnet");
        assert!(r["stage"].is_null());
    }

    #[test]
    fn a_bound_instance_admits_only_its_own_artifact_at_every_stage() {
        let config = test_config(Path::new("/var/lib/qaspa-operator"));
        let a = art('a', '1', 6);
        assert!(admit(None, &a, "pq-devnet").is_ok());
        for stage in ["reserved", "placed", "published", "enabled", "final"] {
            let mut r = new_record(&config, &a);
            r["stage"] = stage.into();
            assert!(admit(Some(&r), &a, "pq-devnet").is_ok(), "same-A resume at {stage}");
            let other_commit = admit(Some(&r), &art('b', '2', 6), "pq-devnet").unwrap_err();
            assert!(other_commit.contains("bound to artifact"), "{stage}: {other_commit}");
            assert!(admit(Some(&r), &art('a', '2', 6), "pq-devnet").is_err(), "{stage}: same commit, other seal");
            assert!(admit(Some(&r), &art('b', '2', 5), "pq-devnet").is_err(), "{stage}: lower DB B");
            assert!(admit(Some(&r), &a, "pq-testnet").unwrap_err().contains("profile"), "{stage}");
            // Review 4900754771: no same-A reinstall while an update transition remains.
            for transition in ["switching", "finalizing", "restoring"] {
                let mut u = r.clone();
                u["update"] = json!({ "to": "b".repeat(40), "stage": transition });
                assert!(admit(Some(&u), &a, "pq-devnet").unwrap_err().contains("unfinished"), "{stage}/{transition}");
            }
            let mut failed = r.clone();
            failed["update"] = json!({ "to": "b".repeat(40), "stage": "failed" });
            assert!(admit(Some(&failed), &a, "pq-devnet").is_ok(), "{stage}: a closed failed update does not block");
        }
        let mut legacy = new_record(&config, &a);
        legacy["artifact"] = Value::Null;
        assert!(admit(Some(&legacy), &a, "pq-devnet").is_err(), "a record without a bound artifact is never resumed");
        let mut migrated = new_record(&config, &a);
        migrated["max_node_db_version"] = 7.into();
        assert!(admit(Some(&migrated), &a, "pq-devnet").unwrap_err().contains("unsupported DB transition"));
    }

    #[test]
    fn a_completes_between_preflight_and_lock_then_b_is_refused_under_the_lock() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-race-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let config = test_config(&dir);
        let (a, b) = (art('a', '1', 6), art('b', '2', 6));
        // B's preflight: no record yet.
        let preflight = read_record(&dir).ok();
        assert!(admit(preflight.as_ref(), &b, "pq-devnet").is_ok());
        // A reserves and completes before B takes the lock.
        let mut record = new_record(&config, &a);
        save_record(&config, &mut record, "reserved").unwrap();
        save_record(&config, &mut record, "final").unwrap();
        let before = fs::read(record_path(&dir)).unwrap();
        // B under the lock: the authoritative re-read refuses it and leaves A's record untouched.
        let authoritative = read_record(&dir).ok();
        assert!(admit(authoritative.as_ref(), &b, "pq-devnet").unwrap_err().contains("bound to artifact"));
        assert_eq!(fs::read(record_path(&dir)).unwrap(), before);
        // The same A resumes or reinstalls.
        assert!(admit(authoritative.as_ref(), &a, "pq-devnet").is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    /// The test-only fault hook is inert unless its variable names exactly this stage; `pause:` pauses instead of exiting.
    #[test]
    fn fault_hook_is_inert_unless_it_names_the_stage() {
        for stage in ["reserved", "placed", "published", "started", "switched", "settings-saved", "worker-started", "op-running"] {
            assert_eq!(fault_action(None, stage), None, "unset");
            assert_eq!(fault_action(Some(""), stage), None, "empty");
            assert_eq!(fault_action(Some("publish-cockpit"), stage), None, "an update publication fault");
            assert_eq!(fault_action(Some(&format!("{stage}x")), stage), None, "a longer name");
            assert_eq!(fault_action(Some(&format!("pause:{stage}x")), stage), None);
            assert_eq!(fault_action(Some(&format!("pause:{stage}:")), stage), None);
            assert_eq!(fault_action(Some(&format!("PAUSE:{stage}")), stage), None, "case-sensitive");
            assert_eq!(fault_action(Some(stage), stage), Some(Fault::Exit));
            assert_eq!(fault_action(Some(&format!("pause:{stage}")), stage), Some(Fault::Pause));
        }
        assert_eq!(fault_action(Some("pause:placed"), "published"), None, "another stage");
        // Without the variable the hook returns at once (the unit tests run without QASPA_OPERATOR_FAULT).
        if std::env::var_os("QASPA_OPERATOR_FAULT").is_none() {
            fault("published");
        }
    }

    /// Power loss after placement: copied payload is synced before it is published, and a missing path is an error.
    #[test]
    fn sync_covers_files_and_directories() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-sync-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("kaspad"), b"payload").unwrap();
        fs::set_permissions(dir.join("kaspad"), fs::Permissions::from_mode(0o555)).unwrap();
        sync(&dir.join("kaspad")).unwrap();
        sync(&dir).unwrap();
        assert!(sync(&dir.join("missing")).unwrap_err().contains("sync "));
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review 4911462582: a retained install ID is answered from the store whatever the host now holds; another
    /// request under it conflicts; an unknown ID is left to admission and leaves the lock free.
    #[tokio::test]
    async fn a_retained_install_id_replays_before_admission() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-install-replay-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let config = test_config(&dir);
        let params = json!({ "commit": "a".repeat(40), "seal": "1".repeat(64), "profile": "pq-devnet", "node_db_version": 6 });
        let done = crate::Operation {
            id: "op-install-0001".into(),
            action: Action::Install,
            params: params.clone(),
            target: json!({}),
            instance: config.instance.clone(),
            unit: config.unit.clone(),
            state: "final".into(),
            outcome: Some("succeeded".into()),
            message: "installed artifact A".into(),
            requested_at: String::new(),
            updated_at: String::new(),
            boot_id: String::new(),
            submitted: false,
            worker_unit: None,
            before: Value::Null,
            after: Value::Null,
            rpc_ready_after_ms: None,
        };
        let paths = crate::Paths::new(&config);
        crate::save_store(&paths, &mut crate::Store { schema: String::new(), recent: vec![done] }).unwrap();
        // The record now names B: admission would refuse A, but the retained ID answers first.
        let mut record = new_record(&config, &art('b', '2', 6));
        save_record(&config, &mut record, "final").unwrap();
        let before = fs::read(&paths.store).unwrap();
        // Under parallel tests the host lock was seen briefly unavailable right after a release (macOS); retry only that.
        async fn replay(config: &Config, params: &Value, op: &OpArgs) -> Option<(Value, u8)> {
            for _ in 0..100 {
                let r = replay_retained(config, params, op).await;
                if !r.as_ref().is_some_and(|(v, _)| v["message"] == "another Qaspa operation is running") {
                    return r;
                }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            panic!("lock not released")
        }
        let op = OpArgs { op_id: Some("op-install-0001".into()), detach: false, worker: false };
        let (value, code) = replay(&config, &params, &op).await.expect("retained");
        assert_eq!((code, value["result"].as_str()), (0, Some("existing")), "{value}");
        assert_eq!(value["operation"]["message"], "installed artifact A");
        let mut other = params.clone();
        other["commit"] = "b".repeat(40).into();
        let (value, code) = replay(&config, &other, &op).await.expect("retained");
        assert_eq!((code, value["result"].as_str()), (4, Some("conflict")), "{value}");
        assert_eq!(fs::read(&paths.store).unwrap(), before, "nothing recorded");
        let new = OpArgs { op_id: Some("op-install-0002".into()), detach: false, worker: false };
        assert!(replay(&config, &params, &new).await.is_none());
        assert!(replay(&config, &params, &OpArgs { op_id: None, detach: false, worker: false }).await.is_none());
        assert!(crate::lock_waiting(&paths, std::time::Duration::from_secs(2)).await.unwrap().is_some(), "the lock is free again");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review 4911462556: an empty data directory is admitted for an interrupted first install, never for a completed one.
    #[test]
    fn a_completed_install_needs_its_data_marker() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-completed-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("state")).unwrap();
        fs::create_dir_all(dir.join("node")).unwrap();
        let mut config = test_config(&dir.join("state"));
        config.appdir = dir.join("node");
        config.unit = "qaspa-operator-test-absent.service".into();
        let mut record = new_record(&config, &art('a', '1', 6));
        save_record(&config, &mut record, "placed").unwrap();
        // The empty mountpoint passes inspect_host (recovery admission) at every stage ...
        assert!(matches!(inspect_host_with(&config, Ok(absent_unit())), Ok(Some(_))));
        // ... and an interrupted first install may still resume onto it.
        assert!(completed_data(&config, Some(&record)).is_ok());
        assert!(completed_data(&config, None).is_ok());
        save_record(&config, &mut record, "final").unwrap();
        assert!(matches!(inspect_host_with(&config, Ok(absent_unit())), Ok(Some(_))));
        let refused = completed_data(&config, Some(&record)).unwrap_err();
        assert!(refused.contains("no marker") && refused.contains("complete"), "{refused}");
        assert!(dir_has_entries(&dir.join("state")) && !dir_has_entries(&config.appdir), "nothing written");
        fs::write(config.appdir.join(MARKER), format!("{}\n", record["id"].as_str().unwrap())).unwrap();
        assert!(completed_data(&config, Some(&record)).is_ok());
        assert_eq!(prepare_appdir(&config, &record), Ok(()));
        fs::remove_file(config.appdir.join(MARKER)).unwrap();
        assert!(prepare_appdir(&config, &record).unwrap_err().contains("no marker"));
        assert!(!dir_has_entries(&config.appdir), "reinstall did not recreate the marker");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn data_marker_writer_refuses_unrecognized_staging_and_resumes_its_own() {
        let appdir = std::env::temp_dir().join(format!("qaspa-operator-marker-write-{}", std::process::id()));
        let _ = fs::remove_dir_all(&appdir);
        fs::create_dir(&appdir).unwrap();
        let marker = appdir.join(MARKER);
        let tmp = atomic_tmp(&marker);
        fs::write(&tmp, b"existing entry").unwrap();
        let mode = fs::metadata(&tmp).unwrap().permissions().mode();
        assert_eq!(write_data_marker(&appdir, "id-1").unwrap_err().kind(), std::io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&tmp).unwrap(), b"existing entry");
        assert_eq!(fs::metadata(&tmp).unwrap().permissions().mode(), mode);
        assert!(!marker.exists());

        fs::write(&tmp, b"id-").unwrap();
        write_data_marker(&appdir, "id-1").unwrap();
        assert_eq!(fs::read(&marker).unwrap(), b"id-1\n");
        assert_eq!(fs::metadata(&marker).unwrap().permissions().mode() & 0o777, 0o444);
        assert!(!tmp.exists());
        let _ = fs::remove_dir_all(&appdir);
    }

    /// Review 4911462545: a dangling symlink (or any unreadable entry) at the unit path is an existing entry without the
    /// marker, not a missing unit; only a missing entry reads as absent.
    #[test]
    fn an_unreadable_unit_entry_is_not_absent() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-unit-entry-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let unit = dir.join("qaspa-node.service");
        assert_eq!(marker_at(&unit), None, "no entry");
        symlink(dir.join("nowhere"), &unit).unwrap();
        assert_eq!(marker_at(&unit), Some(None), "a dangling symlink is present without the marker");
        fs::remove_file(&unit).unwrap();
        fs::write(&unit, format!("{UNIT_MARKER}inst-1\n[Service]\n")).unwrap();
        assert_eq!(marker_at(&unit), Some(Some("inst-1".into())));
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review 4904932718: node lifecycle and settings act only on this package's installation. A missing record, a data
    /// marker of another installation or a record naming another target is refused; the files are left as they were.
    /// Review 4907222094: install's recovery admission is not enough. Without the unit file actually present, marked and
    /// observed loaded from the canonical path, a node mutation is refused and points to install.
    #[test]
    fn node_mutations_require_the_owned_installation() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-owned-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("state")).unwrap();
        fs::create_dir_all(dir.join("node")).unwrap();
        let mut config = test_config(&dir.join("state"));
        config.appdir = dir.join("node");
        config.unit = "qaspa-operator-test-absent.service".into();
        assert!(node_owned(&config).is_err(), "no installation record");
        let mut record = new_record(&config, &art('a', '1', 6));
        let id = record["id"].as_str().unwrap().to_owned();
        save_record(&config, &mut record, "final").unwrap();
        fs::write(config.appdir.join(MARKER), format!("{id}\n")).unwrap();
        // Install's recovery admission accepts this host (record and data marker, no unit file yet) ...
        assert!(matches!(inspect_host_with(&config, Ok(absent_unit())), Ok(Some(_))), "inspect_host keeps its recovery semantics");
        // ... but a node mutation needs the unit too: it is missing here, so it is refused and points to install.
        let missing = node_owned(&config).unwrap_err();
        assert!(missing.contains("not verifiably") && missing.contains("missing or unreadable"), "{missing}");
        assert!(missing.contains("qaspa-operator install") && missing.contains(&"a".repeat(40)), "{missing}");
        // A replaced data directory: the marker names another installation.
        fs::write(config.appdir.join(MARKER), "another-installation\n").unwrap();
        let foreign = node_owned(&config).unwrap_err();
        assert!(foreign.contains("foreign") && foreign.contains("data directory"), "{foreign}");
        assert_eq!(fs::read_to_string(config.appdir.join(MARKER)).unwrap(), "another-installation\n", "left as it was");
        fs::write(config.appdir.join(MARKER), format!("{id}\n")).unwrap();
        // The record names another target than this configuration.
        for (key, value) in [("unit", json!("qaspa-other.service")), ("appdir", json!("/var/lib/other")), ("profile", json!("x"))] {
            let mut other = record.clone();
            other[key] = value;
            assert!(canonical_target(&other, &config).unwrap_err().contains(&format!("names {key}")), "{key}");
        }
        let mut no_id = record.clone();
        no_id["id"] = Value::Null;
        assert!(canonical_target(&no_id, &config).is_err());
        assert!(canonical_target(&record, &config).is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review 4907222094: the positive evidence a node mutation needs, one gap at a time. The owned case passes; a
    /// missing or unmarked unit file, a missing data marker, an empty replacement data directory, an unloaded unit, a
    /// unit loaded from elsewhere and an unobservable unit are each refused.
    #[test]
    fn node_mutations_require_positive_unit_data_and_systemd_evidence() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-evidence-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("node")).unwrap();
        let mut config = test_config(&dir.join("state"));
        config.appdir = dir.join("node");
        let record = new_record(&config, &art('a', '1', 6));
        let id = record["id"].as_str().unwrap().to_owned();
        let canonical = Path::new(UNIT_DIR).join(&config.unit);
        let loaded = |path: &Path| -> Result<BTreeMap<String, String>, String> {
            Ok(BTreeMap::from([
                ("LoadState".to_owned(), "loaded".to_owned()),
                ("FragmentPath".to_owned(), path.display().to_string()),
            ]))
        };
        let data_marker = |path: &Path| fs::read_to_string(path.join(MARKER)).map(|s| s.trim().to_owned()).map_err(|e| e.to_string());
        let owned = || NodeEvidence {
            unit_path: canonical.clone(),
            unit_marker: Some(Some(id.clone())),
            data_marker: Ok(id.clone()),
            unit: loaded(&canonical),
        };
        assert_eq!(positive_evidence(&record, &config, &owned()), Ok(()), "the owned installation");
        let refused = |ev: NodeEvidence, expect: &str| {
            let gaps = positive_evidence(&record, &config, &ev).unwrap_err();
            assert!(gaps.len() == 1 && gaps[0].contains(expect), "{expect}: {gaps:?}");
        };
        refused(NodeEvidence { unit_marker: None, ..owned() }, "unit file");
        refused(NodeEvidence { unit_marker: Some(None), ..owned() }, "does not carry this installation's marker");
        refused(NodeEvidence { unit_marker: Some(Some("another".into())), ..owned() }, "does not carry");
        // The data directory without its marker, and the data directory replaced by an empty one (read from disk).
        fs::write(config.appdir.join(MARKER), format!("{id}\n")).unwrap();
        assert_eq!(positive_evidence(&record, &config, &NodeEvidence { data_marker: data_marker(&config.appdir), ..owned() }), Ok(()));
        fs::remove_file(config.appdir.join(MARKER)).unwrap();
        fs::write(config.appdir.join("kept"), b"data").unwrap();
        refused(NodeEvidence { data_marker: data_marker(&config.appdir), ..owned() }, "data marker");
        fs::remove_dir_all(&config.appdir).unwrap();
        fs::create_dir_all(&config.appdir).unwrap();
        refused(NodeEvidence { data_marker: data_marker(&config.appdir), ..owned() }, "empty or replaced");
        fs::remove_dir_all(&config.appdir).unwrap();
        refused(NodeEvidence { data_marker: data_marker(&config.appdir), ..owned() }, "missing or unreadable");
        refused(NodeEvidence { data_marker: Ok("another".into()), ..owned() }, "not this installation");
        // systemd's view: not loaded (unit file removed and daemon-reload), loaded from elsewhere, unobservable.
        let not_found = BTreeMap::from([("LoadState".to_owned(), "not-found".to_owned()), ("FragmentPath".to_owned(), String::new())]);
        refused(NodeEvidence { unit: Ok(not_found), ..owned() }, "does not report unit");
        refused(NodeEvidence { unit: Ok(BTreeMap::new()), ..owned() }, "does not report unit");
        refused(NodeEvidence { unit: loaded(Path::new("/run/systemd/system/qaspa-node.service")), ..owned() }, "is loaded from");
        refused(NodeEvidence { unit: Err("systemctl unavailable: not found".into()), ..owned() }, "cannot be observed");
        // A record without an ID matches nothing.
        let mut no_id = record.clone();
        no_id["id"] = Value::Null;
        assert_eq!(positive_evidence(&no_id, &config, &owned()).unwrap_err().len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn running_view_compares_the_running_node_bin_with_the_record() {
        assert_eq!(running_view(&json!({ "state": "stopped", "main_pid": null }), &json!({}))["status"], "unavailable");
        let own = running_view(&json!({ "state": "running", "main_pid": std::process::id() }), &json!({ "node_bin": "/x" }));
        if own["status"] == "ok" {
            assert_eq!(own["matches_record"], false, "the test binary is not a sealed kaspad of the recorded node-bin");
            assert!(own["commit"].is_string());
        }
    }

    /// Review 4915053575: which recorded transitions refuse an ordinary start/restart/settings change, and the guidance.
    #[test]
    fn an_unresolved_transition_refuses_with_the_same_artifact_to_resume() {
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        let settled = json!({ "id": "i", "stage": "final", "artifact": { "commit": a } });
        assert_eq!(unresolved_transition(&settled, "start"), Ok(()));
        for stage in ["reserved", "placed"] {
            let mut r = settled.clone();
            r["stage"] = stage.into();
            let e = unresolved_transition(&r, "restart").unwrap_err();
            assert!(
                e.contains("installation of artifact")
                    && e.contains("install --from DIR")
                    && e.contains(&format!("--expect-commit {a}")),
                "{e}"
            );
            assert!(e.contains("restart is refused") && e.ends_with("nothing changed"), "{e}");
        }
        let mut no_stage = settled.clone();
        no_stage.as_object_mut().unwrap().remove("stage");
        assert!(unresolved_transition(&no_stage, "start").is_err(), "a record without a stage is not settled");
        for (stage, says) in [
            ("switching", "has not verified"),
            ("finalizing", "publication is incomplete"),
            ("restoring", "recovery of"),
            ("something-new", "update.stage=something-new"),
        ] {
            let mut r = settled.clone();
            // A switch of this boot (review of 980e75e2: one from an earlier boot names the recovery instead).
            observe::BOOT_ID.with(|boot| *boot.borrow_mut() = Some("boot-now".into()));
            r["update"] = json!({ "to": b, "stage": stage, "boot_id": "boot-now" });
            let e = unresolved_transition(&r, "a settings change").unwrap_err();
            assert!(
                e.contains(says) && e.contains(&format!("--expect-commit {b}")) && e.contains("a settings change is refused"),
                "{stage}: {e}"
            );
            assert!(e.contains("stop, status, journal and config show stay available"), "{e}");
        }
        observe::BOOT_ID.with(|boot| *boot.borrow_mut() = None);
        let mut closed = settled.clone();
        closed["update"] = json!({ "to": b, "stage": "failed", "reason": "node_db_version_changed" });
        assert_eq!(unresolved_transition(&closed, "start"), Ok(()), "a closed failed update is not a pending transition");
        let mut odd = settled.clone();
        odd["update"] = json!({ "to": b });
        assert!(unresolved_transition(&odd, "start").is_err(), "an update without a stage is not settled");
    }

    /// Reviews 6329495519, 4915559692: the activation check admits the recorded artifact's node-bin (not on data bound
    /// to a newer node DB), and during an unfinished switch also the in-flight target; anything else is skipped.
    #[test]
    fn activation_admits_the_recorded_artifact_or_the_in_flight_target() {
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        let bin = |c: &str| Path::new(NODE_BIN_ROOT).join(c);
        let other = bin(&"c".repeat(40));
        let mut r = json!({ "id": "i", "stage": "final", "max_node_db_version": 6,
                            "artifact": { "commit": a, "node_bin": bin(&a), "node_db_version": 6 } });
        assert!(activation_allowed(&r, &bin(&a), NOW).is_ok(), "settled, recorded");
        assert!(activation_allowed(&r, &bin(&format!("{a}/")), NOW).is_ok(), "same path");
        let e = activation_allowed(&r, &bin(&b), NOW).unwrap_err();
        assert!(e.contains("not the recorded artifact") && e.contains("install --from DIR") && e.contains(&a), "{e}");
        for stage in ["switching", "finalizing"] {
            r["update"] = json!({ "to": b, "stage": stage, "boot_id": NOW });
            assert!(activation_allowed(&r, &bin(&a), NOW).is_ok(), "{stage}: recorded");
            assert!(activation_allowed(&r, &bin(&b), NOW).is_ok(), "{stage}: in-flight target");
            assert!(activation_allowed(&r, &other, NOW).is_err(), "{stage}: a third artifact");
        }
        r["update"] = json!({ "to": b, "stage": "restoring" });
        assert!(activation_allowed(&r, &bin(&a), NOW).is_ok());
        let e = activation_allowed(&r, &bin(&b), NOW).unwrap_err();
        assert!(e.contains("update.stage=restoring") && e.contains(&format!("--expect-commit {b}")), "{e}");
        // A closed failed update: B's unit is skipped, A's (consistent) unit starts as before.
        for reason in ["a_unit_not_restorable", "node_db_version_changed"] {
            r["update"] = json!({ "to": b, "stage": "failed", "reason": reason });
            assert!(activation_allowed(&r, &bin(&a), NOW).is_ok(), "{reason}: consistent failed record");
            let e = activation_allowed(&r, &bin(&b), NOW).unwrap_err();
            assert!(e.contains("update.stage=failed") && e.contains(reason), "{e}");
        }
        // Possibly migrated data (bound to a newer node DB): A is not started on it, failed or settled.
        r["max_node_db_version"] = 7.into();
        let e = activation_allowed(&r, &bin(&a), NOW).unwrap_err();
        assert!(e.contains("node DB v7") && e.contains("backup") && !e.contains("install --from"), "{e}");
        r.as_object_mut().unwrap().remove("update");
        assert!(activation_allowed(&r, &bin(&a), NOW).is_err(), "settled record over newer-bound data");
        // Review 4917516718: while switching (or later) the bound is already raised to B's and B may have opened the
        // data; A's unit is not started on the assumption that B never ran (the unqualified cross-version branch stays
        // closed). The in-flight B itself, which supports that node DB, is still admitted.
        for stage in ["switching", "finalizing", "restoring"] {
            r["update"] = json!({ "to": b, "stage": stage });
            let e = activation_allowed(&r, &bin(&a), NOW).unwrap_err();
            assert!(e.contains(&format!("update.stage={stage}")) && e.contains("node DB v7") && e.contains("backup"), "{e}");
        }
        for stage in ["switching", "finalizing"] {
            r["update"] = json!({ "to": b, "stage": stage, "boot_id": NOW });
            assert!(activation_allowed(&r, &bin(&b), NOW).is_ok(), "{stage}: the in-flight target");
        }
        // The same-DB update never raises the bound: A's unit starts while switching, as before.
        r["max_node_db_version"] = 6.into();
        r["update"] = json!({ "to": b, "stage": "switching" });
        assert!(activation_allowed(&r, &bin(&a), NOW).is_ok());
        // Not a commit: no in-flight target. No recorded node-bin: only nothing.
        r["update"] = json!({ "to": "../b", "stage": "switching" });
        assert!(activation_allowed(&r, Path::new("/opt/qaspa/b"), NOW).is_err());
        r["artifact"]["node_bin"] = Value::Null;
        r.as_object_mut().unwrap().remove("update");
        assert!(activation_allowed(&r, &bin(&a), NOW).is_err(), "no recorded node-bin");
    }

    /// Review of 980e75e2 (C/N, option 2): after a reboot that interrupted `switching`, the unconfirmed target is not
    /// started. A `switching` record from an earlier boot, without a boot ID (an older helper) or read while this boot's
    /// ID is unknown counts as interrupted. On the same node DB A's own unit still starts and the refusal names the
    /// durable recovery (`update` to B, restoring first); on possibly migrated data (bound above A's, or a version not
    /// recorded) neither starts, the data is kept and the explicit recovery is named. A verified `finalizing` target is
    /// admitted after a reboot as before; `restoring` is unchanged; a switch of this boot admits its target.
    #[test]
    fn a_reboot_during_switching_does_not_start_the_unconfirmed_target() {
        let (a, b) = ("a".repeat(40), "b".repeat(40));
        let bin = |c: &str| Path::new(NODE_BIN_ROOT).join(c);
        let base = json!({ "id": "i", "stage": "final", "max_node_db_version": 6,
                           "artifact": { "commit": a, "node_bin": bin(&a), "node_db_version": 6 } });
        let with = |update: Value| {
            let mut r = base.clone();
            r["update"] = update;
            r
        };
        let this_boot = with(json!({ "to": b, "stage": "switching", "boot_id": NOW, "was_running": true }));
        assert!(!switch_interrupted_by_reboot(&this_boot, NOW));
        assert_eq!(activation_allowed(&this_boot, &bin(&b), NOW), Ok(()), "the update's own restart in this boot");
        assert_eq!(activation_allowed(&this_boot, &bin(&a), NOW), Ok(()));
        let interrupted = [
            (with(json!({ "to": b, "stage": "switching", "boot_id": "boot-earlier" })), NOW, "an earlier boot"),
            (with(json!({ "to": b, "stage": "switching" })), NOW, "no recorded boot (an older helper)"),
            (this_boot.clone(), "", "this boot's ID unreadable"),
        ];
        for (r, boot, case) in &interrupted {
            assert!(switch_interrupted_by_reboot(r, boot), "{case}");
            let e = activation_allowed(r, &bin(b.as_str()), boot).unwrap_err();
            assert!(e.starts_with("not started") && e.contains("interrupted by a reboot"), "{case}: {e}");
            assert!(e.contains("update.stage=switching") && e.contains("never verified"), "{case}: {e}");
            assert!(e.contains(&format!("--expect-commit {b}")) && e.contains("update.stage=restoring durably"), "{case}: {e}");
            assert!(e.contains("only if the node ran before the switch and the unit is enabled"), "{case}: {e}");
            assert_eq!(activation_allowed(r, &bin(&a), boot), Ok(()), "{case}: A's own unit on the same node DB");
            assert!(activation_allowed(r, &bin(&"c".repeat(40)), boot).is_err(), "{case}: a third artifact");
            // The gate (ordinary start, restart, config set) reads the host's boot ID: the same recovery is named.
            observe::BOOT_ID.with(|b| *b.borrow_mut() = Some(boot.to_string()));
            let gate = unresolved_transition(r, "start").unwrap_err();
            observe::BOOT_ID.with(|b| *b.borrow_mut() = None);
            assert!(gate.contains("start is refused") && gate.contains("interrupted by a reboot"), "{case}: {gate}");
            assert!(gate.contains(&format!("--expect-commit {b}")) && gate.ends_with("nothing changed"), "{case}: {gate}");
        }
        observe::BOOT_ID.with(|b| *b.borrow_mut() = Some(NOW.into()));
        let gate = unresolved_transition(&this_boot, "start").unwrap_err();
        observe::BOOT_ID.with(|b| *b.borrow_mut() = None);
        assert!(
            gate.contains("has not verified") && !gate.contains("interrupted by a reboot"),
            "this boot: finish the switch: {gate}"
        );
        // Possibly migrated data: the bound above A's, or A's version not recorded. Neither B nor A starts.
        let mut migrated = with(json!({ "to": b, "stage": "switching", "boot_id": "boot-earlier" }));
        migrated["max_node_db_version"] = 7.into();
        let mut unknown = with(json!({ "to": b, "stage": "switching", "boot_id": "boot-earlier" }));
        unknown["artifact"].as_object_mut().unwrap().remove("node_db_version");
        for (r, case) in [(&migrated, "bound v7 over A's v6"), (&unknown, "A's node DB not recorded")] {
            assert!(!same_node_db(r), "{case}");
            let e = activation_allowed(r, &bin(&b), NOW).unwrap_err();
            assert!(e.contains("interrupted by a reboot") && e.contains("is not started on the data either"), "{case}: {e}");
            assert!(e.contains("data is kept") && e.contains("nothing is downgraded") && e.contains("backup"), "{case}: {e}");
            assert!(e.contains(&format!("--expect-commit {b}")) && e.contains("act start"), "{case}: {e}");
            assert!(!e.contains("update.stage=restoring durably"), "{case}: no recovery onto A: {e}");
        }
        let e = activation_allowed(&migrated, &bin(&a), NOW).unwrap_err();
        assert!(e.contains("node DB v7") && e.contains("update.stage=switching") && !e.contains("install --from"), "{e}");
        assert!(same_node_db(&base));
        // Verified `finalizing` is admitted after a reboot, also without a boot ID; `restoring` is unchanged.
        for update in [json!({ "to": b, "stage": "finalizing", "boot_id": "boot-earlier" }), json!({ "to": b, "stage": "finalizing" })]
        {
            let r = with(update);
            assert!(!switch_interrupted_by_reboot(&r, NOW));
            assert_eq!(activation_allowed(&r, &bin(&b), NOW), Ok(()), "finalizing: B already ran verified");
        }
        let restoring = with(json!({ "to": b, "stage": "restoring", "boot_id": "boot-earlier" }));
        assert!(activation_allowed(&restoring, &bin(&b), NOW).unwrap_err().contains("update.stage=restoring"));
        assert_eq!(activation_allowed(&restoring, &bin(&a), NOW), Ok(()));
    }

    /// Review 4915559692: the next start must be the recorded artifact in the unit file and in systemd's loaded unit;
    /// a mismatch, an unreadable source or newer-bound data refuses with the documented recovery.
    #[test]
    fn the_next_start_must_be_the_recorded_artifact() {
        let (a, b) = ("/opt/qaspa/node-bin/a", "/opt/qaspa/node-bin/b");
        let next = |f: &str, l: &str| NextStart { unit_file: Ok(f.into()), loaded: Ok(l.into()) };
        let mut r = json!({ "id": "i", "stage": "final", "max_node_db_version": 6,
                            "artifact": { "commit": "a", "node_bin": a, "node_db_version": 6 } });
        assert_eq!(settled_artifact(&r, &next(a, a), "start"), Ok(()));
        r["update"] = json!({ "to": "b", "stage": "failed", "reason": "a_unit_not_restorable" });
        assert_eq!(settled_artifact(&r, &next(a, a), "start"), Ok(()), "a consistent failed record");
        for (f, l) in [(b, b), (a, b), (b, a)] {
            let e = settled_artifact(&r, &next(f, l), "restart").unwrap_err();
            assert!(e.starts_with("restart is refused") && e.contains("not the recorded artifact a"), "{e}");
            assert!(e.contains("update.stage=failed, reason a_unit_not_restorable"), "{e}");
            assert!(e.contains("install --from DIR --expect-seal S --expect-commit a") && e.ends_with("nothing changed"), "{e}");
        }
        let unread = NextStart { unit_file: Ok(a.into()), loaded: Err("systemctl unavailable".into()) };
        assert!(settled_artifact(&r, &unread, "start").unwrap_err().contains("loaded unit cannot be read"));
        r["max_node_db_version"] = 7.into();
        r["update"]["reason"] = "node_db_version_changed".into();
        let e = settled_artifact(&r, &next(a, a), "a settings change").unwrap_err();
        assert!(e.contains("node DB v7") && e.contains("--expect-commit <C>") && e.contains("b again") && e.contains("backup"), "{e}");
        assert!(!e.contains("install --from"), "no same-A reinstall on possibly migrated data: {e}");
        r["artifact"]["node_bin"] = Value::Null;
        r["max_node_db_version"] = 6.into();
        assert!(settled_artifact(&r, &next(a, a), "start").is_err(), "no recorded node-bin");
    }

    /// Review 4915559692: the activation check does not admit a unit whose ExecCondition argument and ExecStart differ.
    #[test]
    fn the_activation_check_and_execstart_must_agree() {
        let unit = |cond: &str, start: &str| {
            format!(
                "[Service]\nExecCondition={cond}/qaspa-operator activation-check --node-bin {cond}\nExecStart={start}/kaspad --pq-devnet\n"
            )
        };
        let (a, b) = ("/opt/qaspa/node-bin/a", "/opt/qaspa/node-bin/b");
        assert_eq!(unit_text_agrees(Some(&unit(a, a)), Path::new(a)), Ok(()));
        assert_eq!(unit_text_agrees(None, Path::new(a)), Ok(()), "no second observation");
        let e = unit_text_agrees(Some(&unit(a, b)), Path::new(a)).unwrap_err();
        assert!(e.contains("names node-bin /opt/qaspa/node-bin/a") && e.contains("starts /opt/qaspa/node-bin/b/kaspad"), "{e}");
        assert!(unit_text_agrees(Some("[Service]\n"), Path::new(a)).is_err());
    }

    /// Review 4915559692: the node-bin of a unit file's and of systemd's reported ExecStart.
    #[test]
    fn next_start_is_read_from_execstart() {
        let unit = "[Service]\nExecCondition=/opt/qaspa/node-bin/x/qaspa-operator activation-check\n\
                    ExecStart=/opt/qaspa/node-bin/b/kaspad --pq-devnet \\\n    --appdir=/x\n";
        assert_eq!(unit_file_node_bin(unit), Ok(PathBuf::from("/opt/qaspa/node-bin/b")));
        assert!(unit_file_node_bin("[Service]\nExecStart=/opt/qaspa/node-bin/b/other\n").is_err());
        assert!(unit_file_node_bin("[Service]\n").is_err());
        let show = "{ path=/opt/qaspa/node-bin/a/kaspad ; argv[]=/opt/qaspa/node-bin/a/kaspad --pq-devnet --appdir=/x ; \
                    ignore_errors=no ; start_time=[n/a] ; stop_time=[n/a] ; pid=0 ; code=(null) ; status=0/0 }\n";
        assert_eq!(loaded_node_bin(show), Ok(PathBuf::from("/opt/qaspa/node-bin/a")));
        assert!(loaded_node_bin("").is_err());
        assert!(loaded_node_bin(&format!("{show}{show}")).is_err(), "two ExecStart");
        assert!(loaded_node_bin("{ path=kaspad ; argv[]=kaspad }").is_err(), "relative");
    }

    /// Review 4915559692: a start of a running unit needs the running process to be the recorded artifact's kaspad.
    #[test]
    fn a_running_process_must_be_the_recorded_artifact() {
        let r = json!({ "artifact": { "commit": "a", "node_bin": "/opt/qaspa/node-bin/a" },
                        "update": { "to": "b", "stage": "failed", "reason": "a_unit_not_restorable" } });
        assert_eq!(runs_recorded(&r, &json!({ "status": "ok", "matches_record": true }), "start"), Ok(()));
        let b = json!({ "status": "ok", "matches_record": false, "verified": true, "path": "/opt/qaspa/node-bin/b/kaspad" });
        let e = runs_recorded(&r, &b, "start").unwrap_err();
        assert!(e.contains("/opt/qaspa/node-bin/b/kaspad") && e.contains("act restart") && e.contains("update.stage=failed"), "{e}");
        assert!(runs_recorded(&r, &unavailable("no access"), "start").unwrap_err().contains("cannot be observed"));
    }

    /// Status shows an unfinished update: the record names A while the unit may already run B.
    #[test]
    fn status_shows_the_unfinished_update() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-status-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut record = json!({"id": "i", "stage": "final", "artifact": {"commit": "a".repeat(40)}});
        fs::write(record_path(&dir), record.to_string()).unwrap();
        assert_eq!(status_view(&dir)["update"], Value::Null);
        for stage in ["switching", "finalizing", "restoring"] {
            record["update"] = json!({"to": "b".repeat(40), "stage": stage});
            fs::write(record_path(&dir), record.to_string()).unwrap();
            let view = status_view(&dir);
            assert_eq!(view["update"]["stage"], stage);
            assert_eq!(view["update"]["to"], "b".repeat(40));
            assert_eq!(view["artifact"]["commit"], "a".repeat(40));
        }
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review 4907401984: an empty data directory left by an interrupted install (created, not yet chowned) still gets
    /// its owner and mode on resume; one with the marker or with content is never changed.
    #[test]
    fn only_an_empty_unmarked_real_appdir_is_prepared_again() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-appdir-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let appdir = dir.join("node");
        assert!(!appdir_unprepared(&appdir), "absent: created first");
        fs::create_dir_all(&appdir).unwrap();
        assert!(appdir_unprepared(&appdir), "created, interrupted before chown");
        fs::write(appdir.join(MARKER), "id\n").unwrap();
        assert!(!appdir_unprepared(&appdir), "marker written only after owner and mode");
        fs::remove_file(appdir.join(MARKER)).unwrap();
        fs::write(appdir.join("data"), b"x").unwrap();
        assert!(!appdir_unprepared(&appdir), "content is never re-owned");
        let target = dir.join("elsewhere");
        fs::create_dir_all(&target).unwrap();
        symlink(&target, dir.join("link")).unwrap();
        assert!(!appdir_unprepared(&dir.join("link")), "a symlinked directory is not followed");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review 4907728792: only the marker's own staging file, alone and naming this installation, is resumable.
    #[test]
    fn only_the_markers_staging_file_is_resumable() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-marker-staged-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let appdir = dir.join("node");
        fs::create_dir_all(&appdir).unwrap();
        let tmp = atomic_tmp(&appdir.join(MARKER));
        assert!(!marker_staged(&appdir, "id-1"), "empty: handled by the empty-directory rule");
        fs::write(&tmp, b"").unwrap();
        assert!(marker_staged(&appdir, "id-1"), "created, interrupted before the write");
        fs::write(&tmp, b"id-1\n").unwrap();
        assert!(marker_staged(&appdir, "id-1"), "written, interrupted before the rename");
        assert!(!marker_staged(&appdir, "id-2"), "another installation's marker");
        fs::write(&tmp, b"id-1\nx").unwrap();
        assert!(!marker_staged(&appdir, "id-1"), "more than the marker");
        fs::write(&tmp, b"id-1\n").unwrap();
        fs::write(appdir.join("data"), b"x").unwrap();
        assert!(!marker_staged(&appdir, "id-1"), "any other entry stays foreign");
        fs::remove_file(appdir.join("data")).unwrap();
        fs::remove_file(&tmp).unwrap();
        symlink(dir.join("elsewhere"), &tmp).unwrap();
        assert!(!marker_staged(&appdir, "id-1"), "a symlink is not a staging file");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review 4907401999: the data marker must name the record's installation.
    #[test]
    fn owned_data_requires_the_records_marker() {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-owned-data-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let mut config = test_config(&dir.join("state"));
        config.appdir = dir.clone();
        let record = json!({ "id": "inst-1" });
        assert!(owned_data(&config, &record).unwrap_err().contains("no marker"));
        fs::write(dir.join(MARKER), "other\n").unwrap();
        assert!(owned_data(&config, &record).unwrap_err().contains("not this installation"));
        fs::write(dir.join(MARKER), "inst-1\n").unwrap();
        assert_eq!(owned_data(&config, &record), Ok(()));
        assert!(owned_data(&config, &json!({})).is_err(), "a record without an id owns nothing");
        let _ = fs::remove_dir_all(&dir);
    }
}
