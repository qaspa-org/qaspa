//! Update A -> B of an owned node-role instance from a sealed artifact.
//!
//! The installed (trusted) A runs the update: its own sealed `verify-node-role.sh` checks B's tar against the
//! out-of-band seal and commit before anything from B is used; A's helper then checks B's profile against its
//! compiled identity and refuses a DB downgrade. B is placed in its own node-bin directory, the unit is
//! re-rendered and a running unit is restarted (a stopped unit stays stopped). B succeeds only when it is active,
//! verifies the expected identity and runs B's sealed kaspad. If B fails, the previous unit is restored and A
//! restarted only when both artifacts declare the same node DB version; otherwise data and diagnostics are kept for
//! the existing restore path. Data directories and settings are never reset.
//!
//! Order: the inputs are validated before they become paths; the operation ID is resolved and the host lock taken
//! before the installation record is read; every refusal is recorded under that ID.

use crate::install::{self, Artifact, check_artifact, hex, inspect_host, place_node_bin, publish_cockpit, render_unit, run_cmd};
use crate::observe;
use crate::{Action, Begin, Config, OpArgs, Running, Service, UnitAction, begin, response, settled_unit, transition, write_atomic};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

/// The expected seal and commit become a staging path and a node-bin name: check them before anything else.
pub fn valid_inputs(expect_seal: &str, expect_commit: &str) -> Result<(), String> {
    if hex(expect_commit, 40) && hex(expect_seal, 64) {
        Ok(())
    } else {
        Err("expected seal must be 64 and commit 40 lowercase hex characters; nothing changed".into())
    }
}

fn staging_dir(config: &Config, commit: &str) -> PathBuf {
    assert!(hex(commit, 40), "staging path from an unvalidated commit");
    config.state_dir.join("staging").join(commit)
}

fn remove_own_staging(dir: &Path) {
    if dir.exists() {
        let _ = run_cmd("chmod", &["-R", "u+w", &dir.to_string_lossy()]);
        let _ = fs::remove_dir_all(dir);
    }
}

/// B runs only if the node verifies the expected identity and the running executable is B's sealed kaspad
/// (the RPC server_version carries no commit, so the process image is the observation).
fn runs_sealed(chain: &Value, service: &Value, sealed_kaspad: &str) -> bool {
    let exe = service["main_pid"].as_u64().and_then(|pid| crate::settings::sha256_file(Path::new(&format!("/proc/{pid}/exe"))).ok());
    chain["identity"]["match"] == true && exe.as_deref() == Some(sealed_kaspad)
}

/// The validated request, computed identically for a reservation and its worker.
pub fn params(tar: &Path, expect_seal: &str, expect_commit: &str) -> Value {
    json!({ "artifact": tar, "commit": expect_commit, "seal": expect_seal })
}

/// Whether a unit file starts kaspad from the given node-bin directory.
fn unit_runs(unit_text: &str, node_bin: &str) -> bool {
    !node_bin.is_empty()
        && unit_text.lines().any(|l| l.trim_start().starts_with("ExecStart=") && l.contains(&format!("{node_bin}/kaspad ")))
}

/// What to keep as A's restorable unit. The current unit is A's backup only while it still runs A's node-bin; after an
/// interrupted update it may already be B's, and then the backup written by that earlier attempt is kept.
/// `Ok(Some(text))`: write this backup; `Ok(None)`: keep the existing one; `Err`: no restorable A unit exists.
pub fn unit_backup(current: &str, existing: Option<&str>, a_node_bin: &str) -> Result<Option<String>, String> {
    if unit_runs(current, a_node_bin) {
        Ok(Some(current.to_owned()))
    } else if existing.is_some_and(|b| unit_runs(b, a_node_bin)) {
        Ok(None)
    } else {
        Err(format!(
            "neither the current unit nor the kept backup starts A's {a_node_bin}/kaspad; nothing is switched without a restorable A"
        ))
    }
}

/// The record saved before the switch. The DB guard is raised here, before B can open (and migrate) the data,
/// so a later downgrade is refused even if B then fails or the worker dies.
pub fn switching_record(record: &Value, art_commit: &str, art_db: u64, unit_backup: &Path) -> Value {
    let mut next = record.clone();
    next["update"] = json!({ "to": art_commit, "stage": "switching", "unit_backup": unit_backup });
    let max = record["max_node_db_version"].as_u64().unwrap_or(0).max(art_db);
    next["max_node_db_version"] = max.into();
    next
}

/// The unit must be settled: running (restart onto B) or stopped/fault (switch only). A unit in an automatic
/// restart, or with a job queued, is neither: refused, because systemd would start B unverified.
pub fn switch_mode(before: &Value) -> Result<bool, String> {
    if !settled_unit(before) {
        return Err(format!(
            "the unit is {} ({}), not settled; an automatic restart or queued job would start B unverified; nothing switched",
            before["state"], before["sub_state"]
        ));
    }
    match before["state"].as_str() {
        Some("running") => Ok(true),
        Some("stopped" | "fault") => Ok(false),
        other => Err(format!("the unit state {other:?} is not running or stopped; nothing switched")),
    }
}

pub async fn update(config: &Config, tar: &Path, expect_seal: &str, expect_commit: &str, op: &OpArgs) -> (Value, u8) {
    if let Err(e) = valid_inputs(expect_seal, expect_commit) {
        return (response("invalid", e, json!({})), 2);
    }
    let params = params(tar, expect_seal, expect_commit);
    // The operation ID first: a replayed ID returns its original result before anything is inspected.
    let mut run = match begin(config, Action::Update, params, op).await {
        Begin::Done(value, code) => return (value, code),
        Begin::Run(run) => run,
    };
    // The installation record is read under the host lock only.
    let record = match inspect_host(config) {
        Ok(Some(r)) if r["stage"] == "final" => r,
        Ok(_) => {
            return run.finish("final", Some("refused"), "no completed owned installation to update; use install; nothing changed");
        }
        Err(foreign) => {
            return run.finish("final", Some("refused"), format!("foreign installation present ({foreign:?}); nothing changed"));
        }
    };
    let current = record["artifact"]["commit"].as_str().unwrap_or_default().to_owned();
    if current == expect_commit {
        return run.finish("final", Some("refused"), format!("artifact {expect_commit} is already installed; nothing changed"));
    }
    run.op.before = observe::service_view(&config.unit);
    if let Err(e) = switch_mode(&run.op.before) {
        return run.finish("final", Some("refused"), e);
    }
    // Trust: A's sealed verifier from A's node-bin, never anything from B.
    let a_node_bin = record["artifact"]["node_bin"].as_str().unwrap_or_default().to_owned();
    let verifier = Path::new(&a_node_bin).join("verify-node-role.sh");
    let staging = staging_dir(config, expect_commit);
    remove_own_staging(&staging);
    let verified = run_cmd(
        "bash",
        &[
            &verifier.to_string_lossy(),
            &tar.to_string_lossy(),
            &staging.to_string_lossy(),
            expect_seal,
            expect_commit,
            &config.profile,
        ],
    );
    let art: Artifact = match verified.and_then(|_| check_artifact(&staging, expect_seal, expect_commit, &config.profile)) {
        Ok(art) => art,
        Err(e) => {
            remove_own_staging(&staging);
            return run.finish("final", Some("refused"), format!("artifact rejected: {e}; A unchanged"));
        }
    };
    let data_db = record["max_node_db_version"].as_u64().unwrap_or(0);
    if art.db_version < data_db {
        remove_own_staging(&staging);
        let message =
            format!("unsupported DB transition: B supports node DB v{} but the data is v{data_db}; A unchanged", art.db_version);
        return run.finish("final", Some("refused"), message);
    }
    // A verified B whose publication failed earlier: finish the publication without restarting a healthy B.
    if record["update"]["stage"] == "finalizing" && record["update"]["to"] == expect_commit {
        let chain = observe::chain_view(&config.rpc_url, &config.profile).await;
        if runs_sealed(&chain, &observe::service_view(&config.unit), &art.sums["built-cli/kaspad"]) {
            if let Err(e) = run.persist() {
                return run.finish("final", Some("failed"), e);
            }
            let node_bin = match place_node_bin(&art) {
                Ok(node_bin) => node_bin,
                Err(e) => return run.finish("final", Some("failed"), format!("B's node-bin cannot be verified: {e}")),
            };
            // The installed next-start unit must also be B's (review 4900754771): re-render it from the sealed B and
            // reload, without restarting the verified B, before the record says B.
            let id = record["id"].as_str().unwrap_or_default().to_owned();
            if let Err(e) =
                render_unit(config, &art, &node_bin, &id).and_then(|_| run_cmd("systemctl", &["daemon-reload"]).map(|_| ()))
            {
                return run.finish("final", Some("failed"), format!("B's unit cannot be restored: {e}; record stays on A"));
            }
            if let Err(e) = unit_starts(config, &node_bin) {
                return run.finish("final", Some("failed"), format!("{e}; record stays on A"));
            }
            let next = record.clone();
            let message = "B was already running verified; publication completed without a restart";
            return complete(config, run, &record, next, &art, &node_bin, &staging, &current, message);
        }
    }
    let unit_backup_path = config.state_dir.join("unit.prev");
    let unit_now = fs::read_to_string(install::unit_path(config)).unwrap_or_default();
    let kept = fs::read_to_string(&unit_backup_path).ok();
    let backup = match unit_backup(&unit_now, kept.as_deref(), &a_node_bin) {
        Ok(backup) => backup,
        Err(e) => {
            remove_own_staging(&staging);
            return run.finish("final", Some("refused"), e);
        }
    };
    if let Err(e) = run.persist() {
        return run.finish("final", Some("failed"), e);
    }
    let id = record["id"].as_str().unwrap_or_default().to_owned();
    let staged = async {
        let node_bin = place_node_bin(&art)?;
        if let Some(text) = &backup {
            write_atomic(&unit_backup_path, text.as_bytes(), 0o644).map_err(|e| e.to_string())?;
        }
        // Re-observe right before the switch: verification took time and the unit may have changed meanwhile.
        let before = observe::service_view(&config.unit);
        let was_running = switch_mode(&before)?;
        let mut next = switching_record(&record, &art.commit, art.db_version, &unit_backup_path);
        install::save_record(config, &mut next, "final")?;
        render_unit(config, &art, &node_bin, &id)?;
        run_cmd("systemctl", &["daemon-reload"])?;
        install::fault("switched");
        Ok::<(PathBuf, Value, Value, bool), String>((node_bin, next, before, was_running))
    };
    let (node_bin, mut next, before, was_running) = match staged.await {
        Ok(v) => v,
        Err(e) => return run.finish("final", Some("failed"), format!("update stopped before switching: {e}; A's unit unchanged")),
    };
    run.op.before = before;
    run.op.target["artifact_commit"] = art.commit.clone().into();
    let (state, outcome, message) = if was_running {
        let (s, o, m) = transition(config, &mut run, UnitAction::Restart, Service::Node).await;
        let chain = observe::chain_view(&config.rpc_url, &config.profile).await;
        let service = observe::service_view(&config.unit);
        if o == Some("succeeded") && !runs_sealed(&chain, &service, &art.sums["built-cli/kaspad"]) {
            ("final", Some("failed"), format!("B started but the node did not verify identity running B's sealed kaspad ({m})"))
        } else {
            (s, o, m)
        }
    } else {
        ("final", Some("succeeded"), "switched while stopped; B runs at the next start".to_owned())
    };
    if outcome == Some("succeeded") {
        next["update"]["stage"] = "finalizing".into();
        return complete(config, run, &record, next, &art, &node_bin, &staging, &current, &message);
    }
    // B did not come up. Restore A only when the DB version is unchanged (no migration could have happened).
    let a_db = record["artifact"]["node_db_version"].as_u64();
    if a_db == Some(art.db_version) {
        let restorable = fs::read_to_string(&unit_backup_path).map_err(|e| e.to_string()).and_then(|b| {
            if unit_runs(&b, &a_node_bin) {
                Ok(b)
            } else {
                Err(format!("{} does not start A's {a_node_bin}/kaspad", unit_backup_path.display()))
            }
        });
        let unit_a = match restorable {
            Ok(unit_a) => unit_a,
            Err(e) => {
                next["update"]["stage"] = "failed".into();
                let _ = install::save_record(config, &mut next, "final");
                return run.finish(
                    "uncertain",
                    None,
                    format!("B {} failed ({state}: {message}); A cannot be restored: {e}", art.commit),
                );
            }
        };
        let restored = write_atomic(&install::unit_path(config), unit_a.as_bytes(), 0o644)
            .map_err(|e| e.to_string())
            .and_then(|_| run_cmd("systemctl", &["daemon-reload"]).map(|_| ()));
        let restart = match restored {
            // Stop B's restart loop first, then start A: a plain restart could race systemd's auto-restart job.
            Ok(()) => match run_cmd("systemctl", &["stop", &config.unit]) {
                Ok(_) => {
                    let (_, o, m) = transition(config, &mut run, UnitAction::Start, Service::Node).await;
                    format!("A restored ({}: {m})", o.unwrap_or("uncertain"))
                }
                Err(e) => format!("A's unit restored but stopping B failed: {e}"),
            },
            Err(e) => format!("restoring A's unit failed: {e}"),
        };
        next.as_object_mut().map(|m| m.remove("update"));
        let _ = install::save_record(config, &mut next, "final");
        return run.finish(
            "final",
            Some("failed"),
            format!("B {} failed ({state}: {message}); same node DB v{}; {restart}", art.commit, art.db_version),
        );
    }
    next["update"]["stage"] = "failed".into();
    let _ = install::save_record(config, &mut next, "final");
    let message = format!(
        "B {} failed ({state}: {message}); B declares node DB v{} and A v{:?}, so A is not restarted on possibly migrated data; data kept, \
         see `journal`; restore A's data from backup before pointing the unit back",
        art.commit, art.db_version, a_db
    );
    run.finish("final", Some("failed"), message)
}

/// Test-only fault injection for the publication steps, inert unless `QASPA_OPERATOR_FAULT` names the step.
fn injected(step: &str) -> Result<(), String> {
    if std::env::var("QASPA_OPERATOR_FAULT").is_ok_and(|v| v == step) { Err(format!("injected fault at {step}")) } else { Ok(()) }
}

/// B is verified: the Cockpit page and the helper link must follow it, or the update is not complete. A failure keeps
/// the record on A with `update.stage=finalizing`; the same update with a new ID then finishes without a restart.
#[allow(clippy::too_many_arguments)]
/// The installed unit's start command uses NODE_BIN's kaspad.
fn unit_starts(config: &Config, node_bin: &Path) -> Result<(), String> {
    let unit = fs::read_to_string(install::unit_path(config)).map_err(|e| format!("installed unit: {e}"))?;
    let kaspad = node_bin.join("kaspad");
    if unit.lines().any(|l| l.starts_with("ExecStart=") && l.contains(&*kaspad.to_string_lossy())) {
        Ok(())
    } else {
        Err(format!("the installed unit does not start {}", kaspad.display()))
    }
}

fn complete(
    config: &Config,
    run: Box<Running>,
    record: &Value,
    mut next: Value,
    art: &Artifact,
    node_bin: &Path,
    staging: &Path,
    current: &str,
    message: &str,
) -> (Value, u8) {
    let published = injected("publish-cockpit")
        .and_then(|_| publish_cockpit(art))
        .and_then(|_| injected("link-helper"))
        .and_then(|_| install::link_helper(node_bin));
    if let Err(e) = published {
        next["update"]["stage"] = "finalizing".into();
        next["update"]["error"] = e.clone().into();
        let saved = install::save_record(config, &mut next, "final");
        return run.finish(
            "final",
            Some("failed"),
            format!(
                "B {} runs verified ({message}), but moving the Cockpit page or the helper link failed: {e}; the record still \
                 names A{}; run the update to B again with a new operation ID to finish",
                art.commit,
                saved.err().map(|s| format!(" (record not written: {s})")).unwrap_or_default()
            ),
        );
    }
    next["previous_artifact"] = record["artifact"].clone();
    next["artifact"] = json!({ "commit": art.commit, "seal": art.seal, "node_bin": node_bin, "node_db_version": art.db_version });
    next.as_object_mut().map(|m| m.remove("update"));
    if let Err(e) = install::save_record(config, &mut next, "final") {
        return run.finish("uncertain", None, format!("B is running but the instance record could not be written: {e}"));
    }
    remove_own_staging(staging);
    run.finish("final", Some("succeeded"), format!("updated {current} -> {}: {message}", art.commit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn b_must_verify_identity_and_run_the_sealed_executable() {
        let chain = |m: bool| json!({ "identity": { "match": m } });
        let own = crate::settings::sha256_file(Path::new("/proc/self/exe"));
        let service = json!({ "main_pid": std::process::id() });
        if let Ok(own) = own {
            assert!(runs_sealed(&chain(true), &service, &own));
            assert!(!runs_sealed(&chain(false), &service, &own));
            assert!(!runs_sealed(&chain(true), &service, &"0".repeat(64)));
        }
        assert!(!runs_sealed(&chain(true), &json!({ "main_pid": null }), &"0".repeat(64)));
    }

    fn test_config(state_dir: &Path) -> Config {
        let mut c: Config = serde_json::from_str(include_str!("../../config/operator.json")).unwrap();
        c.state_dir = state_dir.to_owned();
        c
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("qaspa-operator-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Review of ddad64ba, P1-1: `--expect-commit ..` became `staging/..` and was deleted before any check.
    #[tokio::test]
    async fn path_like_commit_or_seal_is_invalid_before_anything_is_touched() {
        let dir = scratch("update-inputs");
        let config = test_config(&dir.join("state"));
        fs::create_dir_all(config.state_dir.join("staging")).unwrap();
        fs::write(config.state_dir.join("instance.json"), b"sentinel").unwrap();
        let (seal, upper) = ("a".repeat(64), "A".repeat(40));
        let op = OpArgs { op_id: Some("op-inputs-0001".into()), detach: false, worker: false };
        for (s, c) in [(seal.as_str(), ".."), (seal.as_str(), "../../../.."), (seal.as_str(), upper.as_str()), ("..", &"c".repeat(40))]
        {
            let (value, code) = update(&config, Path::new("/nonexistent.tar"), s, c, &op).await;
            assert_eq!((code, value["result"].as_str()), (2, Some("invalid")), "{c}");
        }
        assert_eq!(fs::read(config.state_dir.join("instance.json")).unwrap(), b"sentinel");
        assert!(config.state_dir.join("staging").is_dir());
        assert!(!config.state_dir.join("operations.json").exists(), "nothing is recorded for invalid input");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review P2-2: a refusal is recorded under the operation ID, and the same ID then replays that result.
    #[tokio::test]
    async fn refusal_is_recorded_and_the_same_id_replays_it() {
        let dir = scratch("update-replay");
        let mut config = test_config(&dir.join("state"));
        config.appdir = dir.join("absent-appdir");
        config.unit = "qaspa-operator-test-absent.service".into();
        let op = OpArgs { op_id: Some("op-replay-0001".into()), detach: false, worker: false };
        let (seal, commit) = ("b".repeat(64), "c".repeat(40));
        let (first, code) = update(&config, Path::new("/nonexistent.tar"), &seal, &commit, &op).await;
        assert_eq!(code, 3, "{first}");
        assert_eq!(first["operation"]["outcome"], "refused");
        assert_eq!(first["operation"]["state"], "final");
        let (again, code) = update(&config, Path::new("/nonexistent.tar"), &seal, &commit, &op).await;
        assert_eq!((code, again["result"].as_str()), (3, Some("existing")), "{again}");
        assert_eq!(again["operation"]["message"], first["operation"]["message"]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review P1-2: the DB guard is raised in the record written before B can touch the data.
    #[test]
    fn switching_record_raises_the_db_guard_before_the_restart() {
        let record = json!({ "max_node_db_version": 6, "artifact": { "commit": "a" } });
        let next = switching_record(&record, "b", 7, Path::new("/s/unit.prev"));
        assert_eq!(next["max_node_db_version"], 7);
        assert_eq!(next["update"]["stage"], "switching");
        assert_eq!(switching_record(&record, "b", 5, Path::new("/s/unit.prev"))["max_node_db_version"], 6);
    }

    /// Review P1-3: after an interrupted update the current unit is B's; it must never become A's backup.
    #[test]
    fn unit_backup_keeps_a_and_never_records_b() {
        let a = "/opt/qaspa/node-bin/aaaa";
        let unit = |bin: &str| format!("[Service]\nExecStart={bin}/kaspad --pq-devnet \\\n    --appdir=/x\n");
        assert_eq!(unit_backup(&unit(a), None, a).unwrap(), Some(unit(a)));
        let b = "/opt/qaspa/node-bin/bbbb";
        assert_eq!(unit_backup(&unit(b), Some(&unit(a)), a).unwrap(), None, "keep A's backup");
        assert!(unit_backup(&unit(b), Some(&unit(b)), a).is_err(), "B's unit is never A's backup");
        assert!(unit_backup(&unit(b), None, a).is_err());
        assert!(!unit_runs(&unit("/opt/qaspa/node-bin/aaaa-other"), a));
    }

    /// Review P2-1: an auto-restarting (activating) unit is not "stopped"; nothing is switched.
    #[test]
    fn only_a_settled_running_or_stopped_unit_is_switched() {
        let s = |state: &str, active: &str, job: bool| json!({ "state": state, "active_state": active, "sub_state": "x", "job_active": job });
        assert_eq!(switch_mode(&s("running", "active", false)), Ok(true));
        assert_eq!(switch_mode(&s("stopped", "inactive", false)), Ok(false));
        assert_eq!(switch_mode(&s("fault", "failed", false)), Ok(false));
        assert!(switch_mode(&s("starting", "activating", false)).is_err(), "auto-restart");
        assert!(switch_mode(&s("running", "active", true)).is_err(), "queued job");
        assert!(switch_mode(&json!({ "status": "unavailable" })).is_err());
    }
}
