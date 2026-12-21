//! Update A -> B of an owned node-role instance from a sealed artifact.
//!
//! The installed (trusted) A runs the update: its own sealed `verify-node-role.sh` checks B's tar against the
//! out-of-band seal and commit before anything from B is used; A's helper then checks B's profile against its
//! compiled identity and refuses a DB downgrade. B is placed in its own node-bin directory, the unit is
//! re-rendered and a running unit is restarted (a stopped unit stays stopped). B succeeds only when it is active,
//! verifies the expected identity and runs B's sealed kaspad. If B fails, the previous unit is restored and A
//! restarted only when both artifacts declare the same node DB version; the record keeps `update.stage=restoring`
//! until A's unit, A's running sealed kaspad and the identity are verified, and `update` to the same B retries that
//! recovery. Otherwise data and diagnostics are kept for the existing restore path. Data directories and settings are
//! never reset.
//!
//! Order: the inputs are validated before they become paths; the operation ID is resolved and the host lock taken
//! before the installation record is read; every refusal is recorded under that ID.

use crate::install::{self, Artifact, check_artifact, hex, inspect_host, place_node_bin, publish_cockpit, render_unit, run_cmd};
use crate::observe;
use crate::{Action, Begin, Config, OpArgs, Running, Service, UnitAction, begin, response, settled_unit, transition, write_atomic};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

/// The expected seal and commit become a staging path and a node-bin name: check them before anything else. The
/// artifact path is recorded in the operation's JSON parameters, so it must be UTF-8 (review 4911462715); it is
/// refused, never converted lossily into another file name.
pub fn valid_inputs(tar: &Path, expect_seal: &str, expect_commit: &str) -> Result<(), String> {
    if !(hex(expect_commit, 40) && hex(expect_seal, 64)) {
        return Err("expected seal must be 64 and commit 40 lowercase hex characters; nothing changed".into());
    }
    if tar.to_str().is_none() {
        return Err(format!("the artifact path {} is not valid UTF-8; nothing changed", tar.display()));
    }
    Ok(())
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
/// so a later downgrade is refused even if B then fails or the worker dies. `boot_id` binds the switch to this boot
/// (review of 980e75e2): after a reboot its target is not started and the switch is not resumed
/// (`install::switch_interrupted_by_reboot`); `was_running` is the operator's run intent before the switch, which a
/// recovery after that reboot keeps (a stopped node is not started).
pub fn switching_record(record: &Value, art_commit: &str, art_db: u64, unit_backup: &Path, boot: &str, was_running: bool) -> Value {
    let mut next = record.clone();
    next["update"] = json!({ "to": art_commit, "stage": "switching", "unit_backup": unit_backup, "boot_id": boot,
                             "was_running": was_running });
    let max = record["max_node_db_version"].as_u64().unwrap_or(0).max(art_db);
    next["max_node_db_version"] = max.into();
    next
}

/// The run intent an update resumed in the same boot keeps (review 17 December 2026). The interrupted attempt recorded
/// `update.was_running` before it changed the unit; when the node has stopped meanwhile (it failed, or `act stop`,
/// which an unfinished switch does not gate), the retry observes it stopped. That observation must not replace the
/// recorded requirement: B is then started and verified, never reported switched while stopped. Only the switch of
/// this boot to this artifact carries over; a switch interrupted by a reboot is recovered instead (`interrupted_switch`).
pub fn resumed_run_intent(record: &Value, art_commit: &str, boot: &str) -> bool {
    let u = &record["update"];
    u["stage"] == "switching" && u["to"] == art_commit && u["boot_id"] == boot && u["was_running"] == true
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
    if let Err(e) = valid_inputs(tar, expect_seal, expect_commit) {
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
    // A completed installation has its data marker: an update never switches onto (or restores A on) a data
    // directory it cannot attribute to this installation, such as an empty replacement (review 4907401999).
    if let Err(e) = install::owned_data(config, &record) {
        return run.finish("final", Some("refused"), format!("{e}; an update needs this installation's data; nothing changed"));
    }
    let current = record["artifact"]["commit"].as_str().unwrap_or_default().to_owned();
    if current == expect_commit {
        return run.finish("final", Some("refused"), format!("artifact {expect_commit} is already installed; nothing changed"));
    }
    let a_node_bin = record["artifact"]["node_bin"].as_str().unwrap_or_default().to_owned();
    let unit_backup_path = config.state_dir.join("unit.prev");
    // An unresolved recovery of A after a failed B (review 4904905199): only `update` to that B continues it, and it
    // only retries restoring A; nothing from B is used again.
    match unresolved_recovery(&record, expect_commit) {
        Some(Err(e)) => return run.finish("final", Some("refused"), e),
        Some(Ok(())) => {
            run.op.before = observe::service_view(&config.unit);
            if let Err(e) = run.persist() {
                return run.finish("final", Some("failed"), e);
            }
            let failed = format!("B {expect_commit} was not installed (an earlier attempt failed and left A's recovery unresolved)");
            return recover_a(config, run, record.clone(), &unit_backup_path, &a_node_bin, &failed).await;
        }
        None => {}
    }
    // Review of 980e75e2 (C/N, option 2): a switch interrupted by a reboot is not resumed onto the unverified B. On
    // the same node DB, `update` to that B recovers A through the same durable recovery as a failed B (restoring
    // recorded before the unit changes), keeping the operator's stopped or disabled intent; any other artifact is
    // refused until then. On possibly migrated data nothing is downgraded: the explicit update continues below.
    match interrupted_switch(&record, expect_commit, &observe::boot_id()) {
        Some(Err(e)) => return run.finish("final", Some("refused"), e),
        Some(Ok(())) => {
            run.op.before = observe::service_view(&config.unit);
            if let Err(e) = run.persist() {
                return run.finish("final", Some("failed"), e);
            }
            let mut next = record.clone();
            let (start, intent) = recovery_starts_a(&record, unit_enabled(&config.unit));
            next["update"]["start_a"] = start.into();
            let failed = format!(
                "B {expect_commit} was not installed: the switch was interrupted by a reboot and B never verified, so B is not \
                 started; {intent}"
            );
            return recover_a(config, run, next, &unit_backup_path, &a_node_bin, &failed).await;
        }
        None => {}
    }
    run.op.before = observe::service_view(&config.unit);
    if let Err(e) = switch_mode(&run.op.before) {
        return run.finish("final", Some("refused"), e);
    }
    // Trust: A's sealed verifier from A's node-bin, never anything from B.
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
    // The data directory belongs to the installed A's admission contract (records before the field: 1). B of another
    // contract refuses that directory by design (PR 93), so the update would switch to a node that cannot start.
    if let Some(message) = admission_refusal(&record, &art) {
        remove_own_staging(&staging);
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
        let running = switch_mode(&before)?;
        let was_running = running || resumed_run_intent(&record, &art.commit, &observe::boot_id());
        let mut next = switching_record(&record, &art.commit, art.db_version, &unit_backup_path, &observe::boot_id(), was_running);
        install::save_record(config, &mut next, "final")?;
        render_unit(config, &art, &node_bin, &id)?;
        run_cmd("systemctl", &["daemon-reload"])?;
        install::fault("switched");
        Ok::<(PathBuf, Value, Value, bool, bool), String>((node_bin, next, before, was_running, running))
    };
    let (node_bin, mut next, before, was_running, running) = match staged.await {
        Ok(v) => v,
        // The installed unit, not the failed step, says what changed (review 6323590102): once the unit no longer starts
        // A's node-bin a later reload in this boot can start B, so the switch is unresolved (`update.stage=switching`);
        // after a reboot the activation check does not start B and `update` to B recovers A instead.
        Err(e) if !unit_runs(&fs::read_to_string(install::unit_path(config)).unwrap_or_default(), &a_node_bin) => {
            let message = format!(
                "update stopped while switching: {e}; the installed unit no longer starts A (B's unit is not confirmed loaded), the running \
                 process is unchanged and the record keeps update.stage=switching; a later reload in this boot can start B unverified \
                 (after a reboot B is not started); run `update` to {} again with a new operation ID: in this boot it finishes the \
                 switch, after a reboot it recovers A",
                art.commit
            );
            return run.finish("uncertain", None, message);
        }
        Err(e) => return run.finish("final", Some("failed"), format!("update stopped before switching: {e}; A's unit unchanged")),
    };
    run.op.before = before;
    run.op.target["artifact_commit"] = art.commit.clone().into();
    let (state, outcome, message) = if was_running {
        // A node that ran when the switch began but is stopped now is started onto B, not restarted (a restart never
        // starts a stopped unit): either way B must come up verified.
        let action = if running { UnitAction::Restart } else { UnitAction::Start };
        let (s, o, m) = transition(config, &mut run, action, Service::Node).await;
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
        // Test-only: A's kept unit counts as unusable (QASPA_OPERATOR_FAULT=a-unit-not-restorable).
        if let Err(e) = injected("a-unit-not-restorable").and_then(|_| restorable_a(&unit_backup_path, &a_node_bin)) {
            // No restorable A unit: nothing to retry with, so the transition is closed as `failed` and the result is
            // uncertain. B's unit stays installed; the record names A, so ordinary starts and the unit's activation
            // check refuse it (review 4915559692) until a same-A install re-renders A's unit.
            next["update"]["stage"] = "failed".into();
            next["update"]["reason"] = "a_unit_not_restorable".into();
            next["update"]["error"] = e.clone().into();
            let unsaved = unsaved(install::save_record(config, &mut next, "final"));
            return run.finish(
                "uncertain",
                None,
                format!("B {} failed ({state}: {message}); A cannot be restored: {e}{unsaved}", art.commit),
            );
        }
        let failed = format!("B {} failed ({state}: {message}); same node DB v{}", art.commit, art.db_version);
        return recover_a(config, run, next, &unit_backup_path, &a_node_bin, &failed).await;
    }
    next["update"]["stage"] = "failed".into();
    next["update"]["reason"] = "node_db_version_changed".into();
    let unsaved = unsaved(install::save_record(config, &mut next, "final"));
    let message = format!(
        "B {} failed ({state}: {message}); B declares node DB v{} and A v{:?}, so A is not restarted on possibly migrated data; data kept, \
         see `journal`; restore A's data from backup before pointing the unit back{unsaved}",
        art.commit, art.db_version, a_db
    );
    if unsaved.is_empty() { run.finish("final", Some("failed"), message) } else { run.finish("uncertain", None, message) }
}

fn unsaved(saved: Result<(), String>) -> String {
    saved.err().map(|e| format!(" (the instance record could not be written: {e})")).unwrap_or_default()
}

/// What an update to EXPECT_COMMIT does about an unresolved recovery of A (`update.stage=restoring`): `None` there is
/// none; `Some(Ok)` it is the same B, so the update only retries restoring A; `Some(Err)` any other artifact is refused.
pub fn unresolved_recovery(record: &Value, expect_commit: &str) -> Option<Result<(), String>> {
    if record["update"]["stage"] != "restoring" {
        return None;
    }
    if record["update"]["to"] == expect_commit {
        return Some(Ok(()));
    }
    let to = record["update"]["to"].as_str().unwrap_or("unknown");
    Some(Err(format!(
        "B {to} failed and the recovery of A is unresolved (update.stage=restoring); run `update` to {to} again to finish \
         restoring A before another update; nothing changed"
    )))
}

/// What an update to EXPECT_COMMIT does about a switch interrupted by a reboot (`install::switch_interrupted_by_reboot`
/// with BOOT): `None` there is none, or the data may have been migrated (no downgrade: the explicit update proceeds as
/// usual); `Some(Ok)` it is that switch's B on the same node DB, so the update only recovers A; `Some(Err)` any other
/// artifact is refused until A is recovered.
pub fn interrupted_switch(record: &Value, expect_commit: &str, boot: &str) -> Option<Result<(), String>> {
    if !install::switch_interrupted_by_reboot(record, boot) || !install::same_node_db(record) {
        return None;
    }
    if record["update"]["to"] == expect_commit {
        return Some(Ok(()));
    }
    Some(Err(format!("{}; nothing changed", install::interrupted_switch_recovery(record))))
}

/// Whether the recovery after a switch interrupted by a reboot starts A, and why: only when the node ran before the switch
/// (`update.was_running`) and the unit is ENABLED at boot. A node the operator had stopped, a disabled unit, or a record
/// without the run state is restored but not started (`act start` then starts A through the ordinary checks).
pub fn recovery_starts_a(record: &Value, enabled: bool) -> (bool, &'static str) {
    match (record["update"]["was_running"] == true, enabled) {
        (true, true) => (true, "the node ran before the switch and the unit is enabled, so A is started"),
        (true, false) => (false, "the unit is not enabled at boot, so A is restored but not started"),
        (false, _) => {
            (false, "the node was stopped before the switch (or its run state was not recorded), so A is restored but not started")
        }
    }
}

/// Whether systemd starts the unit at boot (`systemctl is-enabled` says `enabled`); anything else, also an error, is not.
fn unit_enabled(unit: &str) -> bool {
    std::process::Command::new("systemctl")
        .args(["is-enabled", unit])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "enabled")
}

/// A's kept unit, only if it starts A's node-bin.
fn restorable_a(unit_backup_path: &Path, a_node_bin: &str) -> Result<String, String> {
    let unit = fs::read_to_string(unit_backup_path).map_err(|e| format!("{}: {e}", unit_backup_path.display()))?;
    if unit_runs(&unit, a_node_bin) {
        Ok(unit)
    } else {
        Err(format!("{} does not start A's {a_node_bin}/kaspad", unit_backup_path.display()))
    }
}

/// A counts as recovered only when the installed unit is A's kept unit, its running executable is A's sealed kaspad
/// (`/proc/<pid>/exe` against A's node-bin SHA256SUMS) and the node verifies the expected identity.
async fn a_verified(config: &Config, unit_a: &str, a_kaspad: &str) -> Result<(), String> {
    let installed = fs::read_to_string(install::unit_path(config)).map_err(|e| format!("installed unit: {e}"))?;
    if installed != unit_a {
        return Err("the installed unit is not A's kept unit".into());
    }
    let service = observe::service_view(&config.unit);
    let chain = observe::chain_view(&config.rpc_url, &config.profile).await;
    if runs_sealed(&chain, &service, a_kaspad) {
        Ok(())
    } else {
        Err(format!(
            "the unit is {} (pid {}), identity match {}; it does not run A's sealed kaspad with the expected identity",
            service["state"], service["main_pid"], chain["identity"]["match"]
        ))
    }
}

/// Restore A's unit, stop whatever runs, start A, then verify A (see `a_verified`) for up to the RPC readiness wait.
/// Without START (the operator's stopped or disabled intent, after a switch interrupted by a reboot) A is not started:
/// A counts as restored when its kept unit is installed and systemd has loaded it, and nothing runs.
/// Ok: how A came back and what was verified; Err: why A's recovery cannot be confirmed.
async fn restore_a(
    config: &Config,
    run: &mut Running,
    unit_backup_path: &Path,
    a_node_bin: &str,
    start: bool,
) -> Result<(String, &'static str), String> {
    const RUNNING: &str = "A's unit installed, A's sealed kaspad running, identity match";
    let unit_a = restorable_a(unit_backup_path, a_node_bin)?;
    let a_kaspad = install::listed_sum(Path::new(a_node_bin), "kaspad")?;
    if fs::read_to_string(install::unit_path(config)).ok().as_deref() != Some(unit_a.as_str()) {
        write_atomic(&install::unit_path(config), unit_a.as_bytes(), 0o644).map_err(|e| format!("restoring A's unit: {e}"))?;
    }
    // Reload on every attempt, also when the file already is A's (review 4907402002): an earlier attempt may have
    // written it and then failed to reload, leaving systemd with B's definition.
    run_cmd("systemctl", &["daemon-reload"]).map_err(|e| format!("reloading A's unit: {e}"))?;
    if a_verified(config, &unit_a, &a_kaspad).await.is_ok() {
        return Ok(("A already runs verified; nothing restarted".into(), RUNNING));
    }
    // Stop B (or its restart loop) first, then start A: a plain restart could race systemd's auto-restart job.
    run_cmd("systemctl", &["stop", &config.unit]).map_err(|e| format!("A's unit restored but stopping the unit failed: {e}"))?;
    if !start {
        return a_restored_stopped(config, &unit_a, Path::new(a_node_bin)).map(|()| {
            ("A's unit restored and loaded; the unit left stopped".into(), "A's unit installed and loaded, nothing running")
        });
    }
    // Test-only: A's start fails (QASPA_OPERATOR_FAULT=restore-a-start); A's unit is then installed and stopped.
    injected("restore-a-start").map_err(|e| format!("starting A did not succeed ({e}); the unit is stopped"))?;
    let (state, outcome, message) = transition(config, run, UnitAction::Start, Service::Node).await;
    if outcome != Some("succeeded") {
        return Err(format!("starting A did not succeed ({state}: {message})"));
    }
    let mut last = String::new();
    for _ in 0..60 {
        match a_verified(config, &unit_a, &a_kaspad).await {
            Ok(()) => return Ok((message, RUNNING)),
            Err(e) => last = e,
        }
        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
    }
    Err(format!("A was started ({message}) but is not verified: {last}"))
}

/// A restored without a start: the installed unit is A's kept unit, the unit file's and systemd's loaded `ExecStart`
/// both start A's node-bin, and the unit runs nothing.
fn a_restored_stopped(config: &Config, unit_a: &str, a_node_bin: &Path) -> Result<(), String> {
    let installed = fs::read_to_string(install::unit_path(config)).map_err(|e| format!("installed unit: {e}"))?;
    if installed != unit_a {
        return Err("the installed unit is not A's kept unit".into());
    }
    let next = install::observe_next_start(config);
    for (source, observed) in [("the unit file", next.unit_file), ("systemd's loaded unit", next.loaded)] {
        match observed {
            Ok(dir) if dir == a_node_bin => {}
            Ok(dir) => return Err(format!("{source} starts {}/kaspad, not A's", dir.display())),
            Err(e) => return Err(format!("{source} cannot be read ({e})")),
        }
    }
    let service = observe::service_view(&config.unit);
    if service["state"] != "stopped" && service["state"] != "fault" {
        return Err(format!("the unit is {} after the stop, not stopped", service["state"]));
    }
    Ok(())
}

/// Recover A after a failed B with the same node DB version. The record says `update.stage=restoring` before anything
/// is touched and keeps it until A is verified; only then is the transition removed (review 4904905199). An
/// unconfirmed recovery, or a record that cannot be written, is `uncertain` (exit 5); `update` to the same B with a
/// new operation ID retries the recovery. A verified recovery is `final`/`failed`: B was not installed.
async fn recover_a(
    config: &Config,
    mut run: Box<Running>,
    mut next: Value,
    unit_backup_path: &Path,
    a_node_bin: &str,
    failed: &str,
) -> (Value, u8) {
    // Review 4907402004: nothing is rolled back before the `restoring` decision is durable. Until then the durable
    // record may still say `switching`, under which the activation check admits B and a retry switches to B again.
    let fault = std::env::var("QASPA_OPERATOR_FAULT").ok();
    if let Err((why, observed)) = publish_restoring(config, &mut next, fault.as_deref()) {
        let to = next["update"]["to"].as_str().unwrap_or("B").to_owned();
        let retry = if observed.as_deref() == Some("restoring") {
            format!("the record names the recovery: run `update` to {to} again with a new operation ID to retry restoring A")
        } else {
            format!(
                "once the record can be written, run `update` to {to} again with a new operation ID: it resumes from the \
                 recorded stage and records restoring before it changes the unit"
            )
        };
        return run.finish(
            "uncertain",
            None,
            format!(
                "{failed}; A's recovery was not started: the restoring decision is not durably recorded ({why}); nothing was \
                 rolled back (installed unit, unit.prev and the running process unchanged); {retry}"
            ),
        );
    }
    // `update.start_a` false: the operator's stopped or disabled intent (after a switch interrupted by a reboot); a
    // record without it (a failed B, which only a running unit reaches) restarts A as before.
    let start = next["update"]["start_a"].as_bool().unwrap_or(true);
    match restore_a(config, &mut run, unit_backup_path, a_node_bin, start).await {
        Ok((how, verified)) => {
            if let Some(m) = next.as_object_mut() {
                m.remove("update");
            }
            match install::save_record(config, &mut next, "final") {
                Ok(()) => run.finish(
                    "final",
                    Some("failed"),
                    format!("{failed}; A restored (succeeded: {how}); verified: {verified}; update transition cleared"),
                ),
                Err(e) => run.finish(
                    "uncertain",
                    None,
                    format!("{failed}; A restored and verified ({how}), but the record could not be cleared: {e}"),
                ),
            }
        }
        Err(e) => {
            next["update"]["error"] = e.clone().into();
            let record = match install::save_record(config, &mut next, "final") {
                Ok(()) => "the record keeps update.stage=restoring".to_owned(),
                Err(s) => format!("the record keeps update.stage=restoring (the error could not be added: {s})"),
            };
            run.finish(
                "uncertain",
                None,
                format!(
                    "{failed}; A's recovery is unresolved: {e}; {record}; run `update` to {} again with a new operation ID \
                     to retry restoring A",
                    next["update"]["to"].as_str().unwrap_or("B")
                ),
            )
        }
    }
}

/// Review 4907402004: publish the `restoring` decision durably; only then may the recovery change the unit. `Ok`: the
/// record says `restoring` and is durable (written by `write_atomic`, which ends with fsync of the file and the
/// directory). A write that reports an error is not guessed about: the record is read back under the host lock and
/// acted on as observed. Replaced by exactly this record, it counts only after the durability step succeeds again
/// (`sync_record`); not replaced, unreadable or not durable, `Err((why, observed update.stage))` and nothing may be
/// rolled back. FAULT (test-only `QASPA_OPERATOR_FAULT`): `restoring-unpublished` fails before the record is replaced,
/// `restoring-unconfirmed` reports an error after it was replaced, `restoring-unsynced` also fails the durability step.
fn publish_restoring(config: &Config, next: &mut Value, fault: Option<&str>) -> Result<(), (String, Option<String>)> {
    next["update"]["stage"] = "restoring".into();
    let written = injected_by(fault, "restoring-unpublished")
        .and_then(|_| install::save_record(config, next, "final"))
        .and_then(|_| injected_by(fault, "restoring-unconfirmed"))
        .and_then(|_| injected_by(fault, "restoring-unsynced"));
    let Err(e) = written else { return Ok(()) };
    let observed = match install::read_record(&config.state_dir) {
        Ok(observed) => observed,
        Err(r) => return Err((format!("{e}; the record cannot be read back ({r})"), None)),
    };
    let stage = observed["update"]["stage"].as_str().map(str::to_owned);
    if observed != *next {
        let shown = stage.as_deref().unwrap_or("none");
        return Err((format!("{e}; the record was not replaced and still reads update.stage={shown}"), stage));
    }
    injected_by(fault, "restoring-unsynced")
        .and_then(|_| install::sync_record(config))
        .map_err(|s| (format!("{e}; the record reads update.stage=restoring, but its durability cannot be established ({s})"), stage))
}

/// Test-only fault injection, inert unless `QASPA_OPERATOR_FAULT` names the step exactly: the publication steps
/// `publish-cockpit` and `link-helper`, `restore-a-start` (starting A during the recovery after a failed B), and
/// `a-unit-not-restorable` (A's kept unit treated as unusable after a failed B with the same node DB); the
/// `restoring-*` steps are `publish_restoring`'s.
fn injected(step: &str) -> Result<(), String> {
    injected_by(std::env::var("QASPA_OPERATOR_FAULT").ok().as_deref(), step)
}

fn injected_by(value: Option<&str>, step: &str) -> Result<(), String> {
    if value == Some(step) { Err(format!("injected fault at {step}")) } else { Ok(()) }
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
    advance_record(&mut next, &record, art, Path::new(&node_bin));
    next.as_object_mut().map(|m| m.remove("update"));
    if let Err(e) = install::save_record(config, &mut next, "final") {
        return run.finish("uncertain", None, format!("B is running but the instance record could not be written: {e}"));
    }
    remove_own_staging(staging);
    run.finish("final", Some("succeeded"), format!("updated {current} -> {}: {message}", art.commit))
}

/// The record after a successful update: A becomes the previous artifact and B the artifact, in the one record shape
/// (install::artifact_json), which keeps B's admission contract for the next update's check.
fn advance_record(next: &mut Value, record: &Value, art: &Artifact, node_bin: &Path) {
    next["previous_artifact"] = record["artifact"].clone();
    next["artifact"] = install::artifact_json(art, node_bin);
}

/// Refusal of an update whose B serves another admission contract than the installed artifact and its data (records
/// written before the field: contract 1). B refuses that node directory by design (PR 93).
pub(crate) fn admission_refusal(record: &Value, art: &Artifact) -> Option<String> {
    let data_contract = record["artifact"]["admission_contract"].as_u64().unwrap_or(1);
    (art.admission_contract != data_contract).then(|| {
        format!(
            "unsupported admission transition: B serves admission contract {} but A and its data serve {data_contract}; \
             install B on a new data directory instead; A unchanged",
            art.admission_contract
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn artifact(commit: char, contract: u64) -> Artifact {
        Artifact {
            dir: PathBuf::new(),
            commit: commit.to_string().repeat(40),
            seal: "s".repeat(64),
            db_version: 6,
            admission_contract: contract,
            sums: Default::default(),
        }
    }

    /// Review of #154: every successful update records B's admission contract, so v2 -> v2 -> v2 keeps passing and a
    /// later v1 is still refused; a record from before the field counts as contract 1.
    #[test]
    fn the_admission_contract_survives_each_update_record() {
        let a = artifact('a', 2);
        let mut record = json!({ "artifact": install::artifact_json(&a, Path::new("/opt/qaspa/node-bin/a")) });
        for next in [artifact('b', 2), artifact('c', 2)] {
            assert_eq!(admission_refusal(&record, &next), None, "v2 -> v2");
            let mut after = record.clone();
            advance_record(&mut after, &record, &next, Path::new("/opt/qaspa/node-bin/next"));
            assert_eq!(
                (after["artifact"]["admission_contract"].clone(), after["previous_artifact"].clone()),
                (json!(2), record["artifact"].clone())
            );
            record = after;
        }
        let refusal = admission_refusal(&record, &artifact('d', 1)).expect("v2 -> v1 is refused");
        assert!(refusal.contains("unsupported admission transition") && refusal.contains("A unchanged"), "{refusal}");
        let legacy = json!({ "artifact": { "commit": "e".repeat(40), "node_db_version": 6 } });
        assert!(admission_refusal(&legacy, &artifact('f', 2)).is_some(), "a record before the field serves contract 1");
        assert_eq!(admission_refusal(&legacy, &artifact('g', 1)), None);
    }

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
            let (value, code) = crate::unlocked(|| update(&config, Path::new("/nonexistent.tar"), s, c, &op)).await;
            assert_eq!((code, value["result"].as_str()), (2, Some("invalid")), "{c}");
        }
        assert_eq!(fs::read(config.state_dir.join("instance.json")).unwrap(), b"sentinel");
        assert!(config.state_dir.join("staging").is_dir());
        assert!(!config.state_dir.join("operations.json").exists(), "nothing is recorded for invalid input");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review 4911462715: a non-UTF-8 artifact path is invalid input (exit 2), not a panic, and records nothing.
    #[tokio::test]
    async fn a_non_utf8_artifact_path_is_invalid() {
        use std::os::unix::ffi::OsStrExt;
        let dir = scratch("update-utf8");
        let config = test_config(&dir.join("state"));
        let tar = Path::new(std::ffi::OsStr::from_bytes(b"/var/tmp/qaspa-\xff.tar"));
        let op = OpArgs { op_id: Some("op-utf8-0001".into()), detach: false, worker: false };
        let (seal, commit) = ("a".repeat(64), "c".repeat(40));
        let (value, code) = crate::unlocked(|| update(&config, tar, &seal, &commit, &op)).await;
        assert_eq!((code, value["result"].as_str()), (2, Some("invalid")), "{value}");
        assert!(value["message"].as_str().unwrap().contains("not valid UTF-8"), "{value}");
        assert!(!config.state_dir.join("operations.json").exists(), "nothing is recorded for invalid input");
        assert!(valid_inputs(Path::new("/var/tmp/b.tar"), &"a".repeat(64), &"c".repeat(40)).is_ok());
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
        let (first, code) = crate::unlocked(|| update(&config, Path::new("/nonexistent.tar"), &seal, &commit, &op)).await;
        assert_eq!(code, 3, "{first}");
        assert_eq!(first["operation"]["outcome"], "refused");
        assert_eq!(first["operation"]["state"], "final");
        let (again, code) = crate::unlocked(|| update(&config, Path::new("/nonexistent.tar"), &seal, &commit, &op)).await;
        assert_eq!((code, again["result"].as_str()), (3, Some("existing")), "{again}");
        assert_eq!(again["operation"]["message"], first["operation"]["message"]);
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review 4907401999: a completed installation whose data directory lost its marker (an empty replacement) is not
    /// updated; the refusal is recorded and the record is unchanged.
    #[tokio::test]
    async fn update_refuses_data_without_the_installations_marker() {
        let dir = scratch("update-marker");
        let mut config = test_config(&dir.join("state"));
        config.appdir = dir.join("node");
        config.unit = "qaspa-operator-test-absent.service".into();
        fs::create_dir_all(&config.appdir).unwrap();
        fs::create_dir_all(&config.state_dir).unwrap();
        let record = json!({ "id": "inst-marker", "stage": "final", "max_node_db_version": 1,
                             "artifact": { "commit": "a".repeat(40), "node_bin": "/nonexistent/node-bin" } });
        let text = serde_json::to_string(&record).unwrap();
        fs::write(install::record_path(&config.state_dir), &text).unwrap();
        let (seal, commit) = ("b".repeat(64), "c".repeat(40));
        let op = OpArgs { op_id: Some("op-marker-0001".into()), detach: false, worker: false };
        let (value, code) = crate::unlocked(|| update(&config, Path::new("/nonexistent.tar"), &seal, &commit, &op)).await;
        assert_eq!((code, value["operation"]["outcome"].as_str()), (3, Some("refused")), "{value}");
        assert!(value["operation"]["message"].as_str().unwrap().contains("no marker of this installation"), "{value}");
        assert_eq!(fs::read_to_string(install::record_path(&config.state_dir)).unwrap(), text, "record unchanged");
        // With the marker the same request gets past this check (and is refused later, for the absent unit).
        fs::write(config.appdir.join(".qaspa-instance"), "inst-marker\n").unwrap();
        let op = OpArgs { op_id: Some("op-marker-0002".into()), detach: false, worker: false };
        let (value, _) = crate::unlocked(|| update(&config, Path::new("/nonexistent.tar"), &seal, &commit, &op)).await;
        assert!(!value["operation"]["message"].as_str().unwrap().contains("marker"), "{value}");
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review P1-2: the DB guard is raised in the record written before B can touch the data.
    #[test]
    fn switching_record_raises_the_db_guard_before_the_restart() {
        let record = json!({ "max_node_db_version": 6, "artifact": { "commit": "a" } });
        let next = switching_record(&record, "b", 7, Path::new("/s/unit.prev"), "boot-1", true);
        assert_eq!(next["max_node_db_version"], 7);
        assert_eq!(next["update"]["stage"], "switching");
        assert_eq!(switching_record(&record, "b", 5, Path::new("/s/unit.prev"), "boot-1", true)["max_node_db_version"], 6);
    }

    /// Review of 980e75e2: the switching record binds the switch to its boot and keeps the operator's run intent, so a
    /// later boot can tell an interrupted switch and its recovery can keep a stopped node stopped.
    #[test]
    fn switching_record_binds_the_boot_and_the_run_intent() {
        let record = json!({ "max_node_db_version": 6, "artifact": { "commit": "a", "node_db_version": 6 } });
        for running in [true, false] {
            let next = switching_record(&record, "b", 6, Path::new("/s/unit.prev"), "boot-1", running);
            assert_eq!((next["update"]["boot_id"].as_str(), next["update"]["was_running"].as_bool()), (Some("boot-1"), Some(running)));
            assert!(!install::switch_interrupted_by_reboot(&next, "boot-1"), "the same boot");
            assert!(install::switch_interrupted_by_reboot(&next, "boot-2"), "a later boot");
        }
    }

    /// Review of 17 December 2026: an update resumed in the same boot keeps the interrupted attempt's requirement that
    /// the node runs, even when the node is found stopped now. A recorded stopped intent, another target, another boot or
    /// another stage carries nothing over.
    #[test]
    fn a_switch_resumed_in_the_same_boot_keeps_its_recorded_run_intent() {
        let (b, c) = ("b".repeat(40), "c".repeat(40));
        let with = |stage: &str, was_running: Value| json!({ "update": { "to": b, "stage": stage, "boot_id": "boot-now", "was_running": was_running } });
        assert!(resumed_run_intent(&with("switching", true.into()), &b, "boot-now"));
        assert!(!resumed_run_intent(&with("switching", false.into()), &b, "boot-now"), "stopped before the switch");
        assert!(!resumed_run_intent(&with("switching", Value::Null), &b, "boot-now"), "run state not recorded");
        assert!(!resumed_run_intent(&with("switching", true.into()), &c, "boot-now"), "another target");
        assert!(!resumed_run_intent(&with("switching", true.into()), &b, "boot-later"), "after a reboot: recovered instead");
        for stage in ["finalizing", "restoring", "failed"] {
            assert!(!resumed_run_intent(&with(stage, true.into()), &b, "boot-now"), "{stage}");
        }
        assert!(!resumed_run_intent(&json!({ "stage": "final" }), &b, "boot-now"), "no transition");
        // The new switching record keeps the requirement for a further interruption.
        let record = with("switching", true.into());
        let next =
            switching_record(&record, &b, 6, Path::new("/s/unit.prev"), "boot-now", resumed_run_intent(&record, &b, "boot-now"));
        assert_eq!(next["update"]["was_running"], true);
    }

    /// Review of 980e75e2: what `update` does about a switch interrupted by a reboot. Same node DB: only the update to
    /// that B is admitted, and only to recover A; any other artifact is refused with the recovery. Possibly migrated
    /// data, a switch of this boot, or another stage: nothing special (the explicit update proceeds as usual).
    #[test]
    fn an_interrupted_switch_admits_only_the_recovery_through_the_same_b() {
        let (b, c) = ("b".repeat(40), "c".repeat(40));
        let with = |boot: Option<&str>, stage: &str, max: u64| {
            let mut r = json!({ "stage": "final", "max_node_db_version": max,
                                "artifact": { "commit": "a".repeat(40), "node_db_version": 6 },
                                "update": { "to": b, "stage": stage, "was_running": true } });
            if let Some(boot) = boot {
                r["update"]["boot_id"] = boot.into();
            }
            r
        };
        for boot in [Some("boot-earlier"), None] {
            let r = with(boot, "switching", 6);
            assert_eq!(interrupted_switch(&r, &b, "boot-now"), Some(Ok(())), "{boot:?}");
            let e = interrupted_switch(&r, &c, "boot-now").unwrap().unwrap_err();
            assert!(e.contains("interrupted by a reboot") && e.contains(&format!("--expect-commit {b}")), "{e}");
            assert!(e.ends_with("nothing changed"), "{e}");
        }
        assert_eq!(interrupted_switch(&with(Some("boot-now"), "switching", 6), &b, "boot-now"), None, "this boot: resume");
        assert_eq!(interrupted_switch(&with(Some("boot-earlier"), "switching", 7), &b, "boot-now"), None, "migrated: no downgrade");
        assert_eq!(interrupted_switch(&with(Some("boot-earlier"), "switching", 7), &c, "boot-now"), None);
        for stage in ["finalizing", "restoring", "failed"] {
            assert_eq!(interrupted_switch(&with(Some("boot-earlier"), stage, 6), &b, "boot-now"), None, "{stage}");
        }
    }

    /// Review of 980e75e2: the operator's stopped or disabled intent is kept by the recovery after a reboot.
    #[test]
    fn the_recovery_after_a_reboot_keeps_a_stopped_or_disabled_node_stopped() {
        let r = |ran: Option<bool>| json!({ "update": { "stage": "switching", "was_running": ran } });
        assert!(recovery_starts_a(&r(Some(true)), true).0, "ran, enabled: A started");
        assert!(!recovery_starts_a(&r(Some(true)), false).0, "disabled");
        assert!(!recovery_starts_a(&r(Some(false)), true).0, "stopped by the operator");
        assert!(!recovery_starts_a(&r(Some(false)), false).0);
        assert!(!recovery_starts_a(&r(None), true).0, "run state not recorded");
        assert!(recovery_starts_a(&r(Some(false)), true).1.contains("restored but not started"));
    }

    /// Review of 980e75e2, at the update: after a reboot that interrupted `switching` on the same node DB, `update` to
    /// that B does not switch again. It takes the existing durable recovery: the record says `update.stage=restoring`
    /// (durable) before anything else, with `start_a` false here (the unit is not enabled: no systemd unit in a unit
    /// test), and the recovery that cannot be confirmed stays `uncertain` with the record at restoring. Another artifact is
    /// refused with the record unchanged; on possibly migrated data the explicit update proceeds as before (refused
    /// later, for the absent unit) and the record is unchanged.
    #[tokio::test]
    async fn an_update_after_an_interrupted_switch_recovers_a_durably() {
        let dir = scratch("update-interrupted");
        let mut config = test_config(&dir.join("state"));
        config.appdir = dir.join("node");
        config.unit = "qaspa-operator-test-absent.service".into();
        fs::create_dir_all(&config.appdir).unwrap();
        fs::create_dir_all(&config.state_dir).unwrap();
        fs::write(config.appdir.join(".qaspa-instance"), "inst-int\n").unwrap();
        let (a, b, c) = ("a".repeat(40), "b".repeat(40), "c".repeat(40));
        let a_bin = dir.join("node-bin-a");
        fs::write(config.state_dir.join("unit.prev"), format!("[Service]\nExecStart={}/kaspad --pq-devnet\n", a_bin.display()))
            .unwrap();
        let record = |max: u64| {
            json!({ "id": "inst-int", "stage": "final", "max_node_db_version": max,
                    "artifact": { "commit": a, "node_bin": a_bin, "node_db_version": 6 },
                    "update": { "to": b, "stage": "switching", "unit_backup": config.state_dir.join("unit.prev"),
                                "boot_id": "boot-before-the-reboot", "was_running": true } })
        };
        let path = install::record_path(&config.state_dir);
        let seal = "5".repeat(64);
        let mut n = 0;
        let mut next_op = || {
            n += 1;
            OpArgs { op_id: Some(format!("op-interrupted-{n:04}")), detach: false, worker: false }
        };
        // Another artifact: refused, nothing changed.
        let text = serde_json::to_string(&record(6)).unwrap();
        fs::write(&path, &text).unwrap();
        let op = next_op();
        let (value, code) = crate::unlocked(|| update(&config, Path::new("/nonexistent.tar"), &seal, &c, &op)).await;
        assert_eq!((code, value["operation"]["outcome"].as_str()), (3, Some("refused")), "{value}");
        assert!(value["operation"]["message"].as_str().unwrap().contains("interrupted by a reboot"), "{value}");
        assert_eq!(fs::read_to_string(&path).unwrap(), text, "record unchanged");
        // Possibly migrated data: no recovery onto A; the explicit update goes on (here refused for the absent unit).
        let text = serde_json::to_string(&record(7)).unwrap();
        fs::write(&path, &text).unwrap();
        let op = next_op();
        let (value, code) = crate::unlocked(|| update(&config, Path::new("/nonexistent.tar"), &seal, &b, &op)).await;
        let msg = value["operation"]["message"].as_str().unwrap_or_default();
        assert_eq!(code, 3, "{value}");
        assert!(!msg.contains("interrupted by a reboot") && !msg.contains("restor"), "{msg}");
        assert_eq!(fs::read_to_string(&path).unwrap(), text, "record unchanged: nothing downgraded");
        // Same node DB, the same B: the recovery of A, restoring durable first; B is never verified or switched to.
        fs::write(&path, serde_json::to_string(&record(6)).unwrap()).unwrap();
        let op = next_op();
        let (value, code) = crate::unlocked(|| update(&config, Path::new("/nonexistent.tar"), &seal, &b, &op)).await;
        let msg = value["operation"]["message"].as_str().unwrap_or_default();
        assert_eq!((code, value["operation"]["state"].as_str()), (5, Some("uncertain")), "{value}");
        assert!(msg.contains(&format!("B {b} was not installed")) && msg.contains("interrupted by a reboot"), "{msg}");
        assert!(msg.contains("restored but not started") && msg.contains("recovery is unresolved"), "{msg}");
        assert!(!msg.contains("artifact rejected"), "B's artifact is not read: {msg}");
        let saved = install::read_record(&config.state_dir).unwrap();
        assert_eq!(saved["update"]["stage"], "restoring", "{saved}");
        assert_eq!(saved["update"]["start_a"], false, "stopped or disabled intent kept: {saved}");
        assert_eq!(saved["artifact"]["commit"], a.as_str());
        assert!(saved["update"]["error"].is_string(), "{saved}");
        // The retry continues that recovery (update.stage=restoring), with the same intent.
        let op = next_op();
        let (value, code) = crate::unlocked(|| update(&config, Path::new("/nonexistent.tar"), &seal, &b, &op)).await;
        assert_eq!(code, 5, "{value}");
        assert_eq!(install::read_record(&config.state_dir).unwrap()["update"]["start_a"], false);
        let _ = fs::remove_dir_all(&dir);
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

    /// Review 4904905199: an unresolved recovery of A admits only the retry to the same B; everything else is refused.
    #[test]
    fn unresolved_recovery_admits_only_the_retry_to_the_same_b() {
        let (b, c) = ("b".repeat(40), "c".repeat(40));
        let with = |stage: &str| json!({ "artifact": { "commit": "a".repeat(40) }, "update": { "to": b, "stage": stage } });
        assert_eq!(unresolved_recovery(&with("restoring"), &b), Some(Ok(())));
        let refused = unresolved_recovery(&with("restoring"), &c).unwrap().unwrap_err();
        assert!(refused.contains("unresolved") && refused.contains(&b), "{refused}");
        for stage in ["switching", "finalizing", "failed"] {
            assert_eq!(unresolved_recovery(&with(stage), &c), None, "{stage}");
        }
        assert_eq!(unresolved_recovery(&json!({ "artifact": {} }), &b), None);
    }

    fn switching_fixture(name: &str) -> (PathBuf, Config, Value, Vec<u8>) {
        let dir = scratch(name);
        let config = test_config(&dir.join("state"));
        fs::create_dir_all(&config.state_dir).unwrap();
        let record = json!({ "id": "i", "stage": "final", "max_node_db_version": 6,
                             "artifact": { "commit": "a".repeat(40), "node_bin": "/opt/qaspa/node-bin/a", "node_db_version": 6 },
                             "update": { "to": "b".repeat(40), "stage": "switching", "unit_backup": "/x/unit.prev" } });
        let bytes = serde_json::to_vec_pretty(&record).unwrap();
        fs::write(install::record_path(&config.state_dir), &bytes).unwrap();
        (dir, config, record, bytes)
    }

    /// Review 4907402004: `restoring` counts only once it is durably published; a failure before the record is
    /// replaced (injected, or real: the staging file cannot be created) leaves `switching` byte-identical and refuses
    /// the rollback; an error reported after the replacement is resolved from the record read back, and only a
    /// successful durability step lets the recovery proceed.
    #[test]
    fn restoring_is_durable_before_any_rollback() {
        let (dir, config, record, bytes) = switching_fixture("restoring-publish");
        let path = install::record_path(&config.state_dir);
        for fault in ["restoring-unpublished", "real"] {
            let tmp = crate::atomic_tmp(&path);
            if fault == "real" {
                fs::create_dir(&tmp).unwrap();
            }
            let mut next = record.clone();
            let (why, observed) = publish_restoring(&config, &mut next, Some(fault)).unwrap_err();
            assert_eq!(observed.as_deref(), Some("switching"), "{fault}: {why}");
            assert!(why.contains("not replaced and still reads update.stage=switching"), "{fault}: {why}");
            assert_eq!(fs::read(&path).unwrap(), bytes, "{fault}: the switching record is unchanged");
            let _ = fs::remove_dir(&tmp);
        }
        let mut next = record.clone();
        assert_eq!(publish_restoring(&config, &mut next, Some("restoring-unconfirmed")), Ok(()), "observed and made durable");
        assert_eq!(install::read_record(&config.state_dir).unwrap()["update"]["stage"], "restoring");
        fs::write(&path, &bytes).unwrap();
        let mut next = record.clone();
        let (why, observed) = publish_restoring(&config, &mut next, Some("restoring-unsynced")).unwrap_err();
        assert_eq!(observed.as_deref(), Some("restoring"), "{why}");
        assert!(why.contains("durability cannot be established"), "{why}");
        fs::write(&path, &bytes).unwrap();
        let mut next = record.clone();
        assert_eq!(publish_restoring(&config, &mut next, None), Ok(()));
        let saved = install::read_record(&config.state_dir).unwrap();
        assert_eq!((saved["update"]["stage"].as_str(), saved["update"]["to"].as_str()), (Some("restoring"), Some(&*"b".repeat(40))));
        let _ = fs::remove_dir_all(&dir);
    }

    /// Review 4907402004, at the recovery: when `restoring` cannot be published (a real failure before the record is
    /// replaced), the update is `uncertain` with no rollback: A's kept unit is not read or installed (unit.prev is
    /// unchanged and the recovery's own errors never appear), and the record still says `switching`.
    #[tokio::test]
    async fn no_rollback_before_restoring_is_durable() {
        let (dir, mut config, record, bytes) = switching_fixture("restoring-recover");
        config.unit = "qaspa-operator-test-absent.service".into();
        let path = install::record_path(&config.state_dir);
        fs::create_dir(crate::atomic_tmp(&path)).unwrap();
        let unit_prev = config.state_dir.join("unit.prev");
        fs::write(&unit_prev, "[Service]\nExecStart=/opt/qaspa/node-bin/a/kaspad --pq-devnet\n").unwrap();
        let params = params(Path::new("/x/b.tar"), &"5".repeat(64), &"b".repeat(40));
        let op = OpArgs { op_id: Some("op-restoring-0001".into()), detach: false, worker: false };
        let run = loop {
            match begin(&config, Action::Update, params.clone(), &op).await {
                Begin::Run(run) => break run,
                Begin::Done(value, _) if value["result"] == "conflict" => {
                    tokio::time::sleep(std::time::Duration::from_millis(20)).await
                }
                Begin::Done(value, code) => panic!("{code} {value}"),
            }
        };
        let (value, code) = recover_a(&config, run, record.clone(), &unit_prev, "/opt/qaspa/node-bin/a", "B b failed").await;
        let msg = value["operation"]["message"].as_str().unwrap_or_default();
        assert_eq!((code, value["operation"]["state"].as_str()), (5, Some("uncertain")), "{value}");
        assert!(msg.contains("A's recovery was not started") && msg.contains("nothing was rolled back"), "{msg}");
        assert!(msg.contains("update.stage=switching") && msg.contains("records restoring before it changes the unit"), "{msg}");
        assert!(!msg.contains("restoring A's unit") && !msg.contains("reloading"), "no rollback step ran: {msg}");
        assert_eq!(fs::read(&path).unwrap(), bytes, "the record still says switching");
        assert!(fs::read_to_string(&unit_prev).unwrap().contains("node-bin/a/kaspad"), "unit.prev unchanged");
        let _ = fs::remove_dir_all(&dir);
    }

    /// The update fault hook is inert unless its variable names exactly that step.
    #[test]
    fn update_fault_hook_is_inert_unless_it_names_the_step() {
        for step in [
            "publish-cockpit",
            "link-helper",
            "restore-a-start",
            "a-unit-not-restorable",
            "restoring-unpublished",
            "restoring-unconfirmed",
            "restoring-unsynced",
        ] {
            assert_eq!(injected_by(None, step), Ok(()), "unset");
            assert_eq!(injected_by(Some(""), step), Ok(()), "empty");
            assert_eq!(injected_by(Some(&format!("{step}x")), step), Ok(()), "a longer name");
            assert_eq!(injected_by(Some(&format!("pause:{step}")), step), Ok(()), "pause is the install hook's form");
            assert_eq!(injected_by(Some(&step.to_uppercase()), step), Ok(()), "case-sensitive");
            assert_eq!(injected_by(Some(step), step), Err(format!("injected fault at {step}")));
        }
        assert_eq!(injected_by(Some("switched"), "restore-a-start"), Ok(()), "another stage");
    }

    /// Only a kept unit that starts A's node-bin is restored.
    #[test]
    fn only_a_kept_unit_starting_a_is_restorable() {
        let dir = scratch("restorable");
        let (a, b) = ("/opt/qaspa/node-bin/aaaa", "/opt/qaspa/node-bin/bbbb");
        let path = dir.join("unit.prev");
        assert!(restorable_a(&path, a).is_err(), "missing");
        fs::write(&path, format!("[Service]\nExecStart={b}/kaspad --pq-devnet\n")).unwrap();
        assert!(restorable_a(&path, a).unwrap_err().contains("does not start A"));
        fs::write(&path, format!("[Service]\nExecStart={a}/kaspad --pq-devnet\n")).unwrap();
        assert!(restorable_a(&path, a).is_ok());
        let _ = fs::remove_dir_all(&dir);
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
