//! The one place for the helper's `next_action` texts (doctor plan §4). A check names a key; the text and the section
//! of the operator runbook live here. The runbook is the one of the same commit as the installed node-bin.

pub const RUNBOOK: &str = "operator/RUNBOOK.md";

/// (key, next action, runbook section)
pub const ACTIONS: &[(&str, &str, &str)] = &[
    ("start_node", "Start the node: sudo qaspa-operator act start (or the Start button on the page).", "§5"),
    ("wait_restart", "systemd is starting or stopping the node; run doctor again in a minute.", "§5"),
    ("inspect_journal", "Read why the node stopped: qaspa-operator journal --lines 100, then start it again.", "§6"),
    ("install_node", "No node unit is installed: install the node as the runbook describes.", "§3"),
    ("check_systemd", "systemd did not answer: check `systemctl status qaspa-node.service`, then run doctor again.", "§6"),
    ("see_node_unit", "The node is not running; follow the action of node.unit first.", "§5"),
    ("wait_start", "The node started less than two minutes ago and its RPC is not up yet; run doctor again shortly.", "§5"),
    ("check_rpc", "The node does not answer on its RPC port: read qaspa-operator journal --lines 100.", "§6"),
    (
        "wrong_chain_check_profile",
        "The node serves another chain than this installation's profile: check the profile in operator.json and the \
         node-bin, do not mine or pay against it.",
        "§6",
    ),
    ("wait_for_sync", "The node is still syncing; wait until chain.state is synced before relying on it.", "§6"),
    ("check_peers", "The node has no peers: check outbound network access and the peer settings (qaspa-operator config show).", "§7"),
    ("rerun_with_sudo", "Run sudo qaspa-operator doctor for the checks that need administrative access.", "§6"),
    ("check_ports", "The port table could not be read; run doctor again, then check `ss -ltnp`.", "§6"),
    ("node_port_closed", "The node runs but does not listen on all its ports: restart it and read its journal.", "§5"),
    ("check_disk", "The free space of the data directory could not be read; check that the directory exists.", "§6"),
    ("free_disk_appdir", "Free space on the node's data directory (below 2 GiB the node must not run).", "§6"),
    ("recover_binary", "The running node executable is not the recorded one: follow the recovery section.", "§9"),
    (
        "no_install_record",
        "No readable installation record: install the node as the runbook describes, or resume an unfinished install.",
        "§3",
    ),
    ("resume_install", "The installation is not complete: resume it with the same artifact as the runbook says.", "§3"),
    ("wait_update", "An update is in progress; let it finish (qaspa-operator op) before acting.", "§8"),
    ("recover_update", "The update failed or is restoring: follow the recovery section.", "§9"),
    ("wait_operation", "An operation is still pending; check it with qaspa-operator op.", "§6"),
    ("see_operation", "The last operation's outcome is uncertain: read qaspa-operator op and follow its message.", "§9"),
    ("check_operation_store", "The operation record could not be read: check the state directory of the helper.", "§9"),
    (
        "check_bridge_unit",
        "systemd did not answer for the Bridge: check `systemctl status qaspa-bridge.service`, then run doctor again.",
        "§6",
    ),
    (
        "bridge_foreign",
        "qaspa-bridge.service is not this installation's unit and the helper will not manage it: remove the foreign unit \
         yourself, then run sudo qaspa-operator bridge setup.",
        "§9",
    ),
    ("see_bridge_ownership", "The Bridge unit is not this installation's; follow the action of bridge.ownership first.", "§9"),
    ("setup_bridge", "The Bridge unit is missing: run sudo qaspa-operator bridge setup (or Set up Bridge on the page).", "§9"),
    ("start_bridge", "Start the Bridge: sudo qaspa-operator act start --service bridge (or Start Bridge on the page).", "§5"),
    ("wait_bridge", "systemd is starting or stopping the Bridge; run doctor again in a minute.", "§5"),
    (
        "inspect_bridge_journal",
        "Read why the Bridge stopped: qaspa-operator journal --service bridge --lines 100, then start it again.",
        "§6",
    ),
    ("see_bridge_unit", "The Bridge is not running; follow the action of bridge.unit first.", "§5"),
    (
        "restart_bridge",
        "The Bridge will start another verified binary next time: restart it when convenient \
         (sudo qaspa-operator act restart --service bridge).",
        "§5",
    ),
    (
        "recover_bridge_binary",
        "The Bridge's binary is not a verified stratum-bridge of a node-bin: run sudo qaspa-operator bridge setup to render \
         the unit for the installed node-bin, then restart the Bridge.",
        "§9",
    ),
    (
        "stratum_closed",
        "The node is synced but the Bridge does not listen for miners: read qaspa-operator journal --service bridge \
         --lines 100, then restart the Bridge.",
        "§5",
    ),
    ("check_bridge_config", "The Stratum listen address could not be read: check qaspa-operator config show --service bridge.", "§7"),
    (
        "check_bridge_stats",
        "The Bridge runs but its stats on 127.0.0.1:3030 did not answer: read qaspa-operator journal --service bridge \
         --lines 100.",
        "§6",
    ),
];

/// The texts of `host.clock`, shared with the services bundle through the contract fixtures.
pub const HOST_CLOCK: &str = include_str!("../../../../docs/product/contracts/doctor.v1/host_clock.json");

pub fn action(key: &str) -> Option<(String, String)> {
    if let Some(text) = clock_action(key) {
        return Some((text, format!("{RUNBOOK} §6")));
    }
    ACTIONS.iter().find(|(k, ..)| *k == key).map(|(_, text, section)| ((*text).to_owned(), format!("{RUNBOOK} {section}")))
}

fn clock_action(key: &str) -> Option<String> {
    let shared: serde_json::Value = serde_json::from_str(HOST_CLOCK).ok()?;
    shared["next_action"][key].as_str().map(str::to_owned)
}
