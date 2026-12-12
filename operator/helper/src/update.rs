//! Update A -> B of an owned node-role instance from a sealed artifact.
//!
//! The installed (trusted) A runs the update: its own sealed `verify-node-role.sh` checks B's tar against the
//! out-of-band seal and commit before anything from B is used; A's helper then checks B's profile against its
//! compiled identity and refuses a DB downgrade. B is placed in its own node-bin directory, the unit is
//! re-rendered and a running unit is restarted (a stopped unit stays stopped). B succeeds only when it is active,
//! verifies the expected identity and reports B's version. If B fails, the previous unit is restored and A restarted
//! only when both artifacts declare the same node DB version; otherwise data and diagnostics are kept for the
//! existing restore path. Data directories and settings are never reset.

use crate::install::{self, Artifact, check_artifact, inspect_host, place_node_bin, publish_cockpit, render_unit, run_cmd};
use crate::observe;
use crate::{Action, Begin, Config, OpArgs, UnitAction, begin, response, transition, write_atomic};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn staging_dir(config: &Config, commit: &str) -> PathBuf {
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

pub async fn update(config: &Config, tar: &Path, expect_seal: &str, expect_commit: &str, op: &OpArgs) -> (Value, u8) {
    let record = match inspect_host(config) {
        Ok(Some(r)) if r["stage"] == "final" => r,
        Ok(_) => return (response("refused", "no completed owned installation to update; use install", json!({})), 3),
        Err(foreign) => {
            return (response("refused", "foreign installation present; nothing changed", json!({ "foreign": foreign })), 3);
        }
    };
    let current = record["artifact"]["commit"].as_str().unwrap_or_default().to_owned();
    if current == expect_commit {
        return (response("refused", format!("artifact {expect_commit} is already installed; nothing changed"), json!({})), 3);
    }
    let params = params(tar, expect_seal, expect_commit);
    let mut run = match begin(config, Action::Update, params, op).await {
        Begin::Done(value, code) => return (value, code),
        Begin::Run(run) => run,
    };
    // Trust: A's sealed verifier from A's node-bin, never anything from B.
    let verifier = Path::new(record["artifact"]["node_bin"].as_str().unwrap_or_default()).join("verify-node-role.sh");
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
    if let Err(e) = run.persist() {
        return run.finish("final", Some("failed"), e);
    }
    let id = record["id"].as_str().unwrap_or_default().to_owned();
    let unit_backup = config.state_dir.join("unit.prev");
    let staged = async {
        let node_bin = place_node_bin(&art)?;
        let unit_now = fs::read(install::unit_path(config)).map_err(|e| e.to_string())?;
        write_atomic(&unit_backup, &unit_now, 0o644).map_err(|e| e.to_string())?;
        let mut next = record.clone();
        next["update"] = json!({ "to": art.commit, "stage": "switching", "unit_backup": unit_backup });
        install::save_record(config, &mut next, "final")?;
        render_unit(config, &art, &node_bin, &id)?;
        run_cmd("systemctl", &["daemon-reload"])?;
        Ok::<(PathBuf, Value), String>((node_bin, next))
    };
    let (node_bin, mut next) = match staged.await {
        Ok(v) => v,
        Err(e) => return run.finish("final", Some("failed"), format!("update stopped before switching: {e}; A unchanged")),
    };
    run.op.target["artifact_commit"] = art.commit.clone().into();
    let was_running = run.op.before["state"] == "running";
    let (state, outcome, message) = if was_running {
        let (s, o, m) = transition(config, &mut run, UnitAction::Restart).await;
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
        let _ = publish_cockpit(&art);
        let _ = install::link_helper(&node_bin);
        next["previous_artifact"] = record["artifact"].clone();
        next["artifact"] = json!({ "commit": art.commit, "seal": art.seal, "node_bin": node_bin, "node_db_version": art.db_version });
        next["max_node_db_version"] = data_db.max(art.db_version).into();
        next.as_object_mut().map(|m| m.remove("update"));
        if let Err(e) = install::save_record(config, &mut next, "final") {
            return run.finish("uncertain", None, format!("B is running but the instance record could not be written: {e}"));
        }
        remove_own_staging(&staging);
        return run.finish("final", Some("succeeded"), format!("updated {current} -> {}: {message}", art.commit));
    }
    // B did not come up. Restore A only when the DB version is unchanged (no migration could have happened).
    let a_db = record["artifact"]["node_db_version"].as_u64();
    if a_db == Some(art.db_version) {
        let restored = fs::read(&unit_backup)
            .map_err(|e| e.to_string())
            .and_then(|b| write_atomic(&install::unit_path(config), &b, 0o644).map_err(|e| e.to_string()))
            .and_then(|_| run_cmd("systemctl", &["daemon-reload"]).map(|_| ()));
        let restart = match restored {
            // Stop B's restart loop first, then start A: a plain restart could race systemd's auto-restart job.
            Ok(()) => match run_cmd("systemctl", &["stop", &config.unit]) {
                Ok(_) => {
                    let (_, o, m) = transition(config, &mut run, UnitAction::Start).await;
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
}
