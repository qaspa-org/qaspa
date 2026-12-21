/* Qaspa node page. Every value comes from the host helper over Cockpit's process channel;
 * the browser never talks to node RPC. The helper owns validation, locking and results. */
"use strict";

const HELPER = "/usr/local/bin/qaspa-operator";
const POLL_MS = 5000;
const OP_KEY = "qaspa-operator-pending-op";

let lastStatus = null;
let lastStatusRequestStartedAt = null;
let pollingOp = null;
let holdLocal = false; /* keep a local rejection visible until the next action */
let receiptSettledAt = -Infinity; /* status requests started before a followed receipt settled never replace it */
let superuser = null; /* Cockpit's session access: "none", "init" or the active superuser bridge */

/* The only keys the page can ever send, per settings table; the helper rejects everything else as well.
 * `shown` is the config view whose saved values prefill the inputs; its revision is the base of a change. */
const TABLES = {
    node: {
        prefix: "settings", row: "setting", label: "node", argv: [], shown: null, rows: {}, lastState: null,
        editable: {
            outpeers: { min: 0, max: 32, step: 1 },
            maxinpeers: { min: 0, max: 128, step: 1 },
            ram_scale: { min: 0.1, max: 4, step: 0.01 },
            log_level: { options: ["off", "error", "warn", "info", "debug", "trace"] },
        },
    },
    bridge: {
        prefix: "bridge-settings", row: "bridge-setting", label: "Bridge", argv: ["--service", "bridge"], shown: null, rows: {},
        lastState: null,
        editable: {
            stratum_listen: { pattern: "(127\\.0\\.0\\.1|0\\.0\\.0\\.0):[1-9][0-9]{3,4}" },
            min_share_diff: { min: 1, max: 1048576, step: 1 },
            var_diff: { options: ["true", "false"] },
            shares_per_min: { min: 1, max: 120, step: 1 },
        },
    },
};
let lastBridge = null;

function adminSession() {
    return Boolean(superuser) && superuser !== "none" && superuser !== "init";
}

function $(name) {
    return document.querySelector(`[data-qa="${name}"]`);
}

function setText(name, text) {
    $(name).textContent = text === undefined || text === null || text === "" ? "-" : String(text);
}

function setBadge(name, text, tone) {
    const el = $(name);
    el.textContent = text;
    el.className = "badge" + (tone ? " " + tone : "");
}

function unavailableText(section) {
    return "unavailable" + (section && section.reason ? ": " + section.reason : "");
}

/* Run the helper; a non-zero exit with JSON output is still a structured result. */
function helper(args, superuser) {
    let output = "";
    const proc = cockpit.spawn([HELPER, ...args], { superuser, err: "message" });
    proc.stream(chunk => { output += chunk });
    const parse = () => {
        try {
            return JSON.parse(output.trim().split("\n").pop());
        } catch (e) {
            return null;
        }
    };
    return proc.then(parse, ex => {
        const parsed = parse();
        if (parsed)
            return parsed;
        throw ex;
    });
}

function bytes(n) {
    if (typeof n !== "number")
        return "unavailable";
    const units = ["B", "KiB", "MiB", "GiB", "TiB"];
    let v = n;
    let i = 0;
    while (v >= 1024 && i < units.length - 1) {
        v /= 1024;
        i++;
    }
    return `${v.toFixed(i ? 1 : 0)} ${units[i]} (${n} bytes)`;
}

function renderFreshness() {
    if (!lastStatus)
        return;
    // Server wall time is useful for display, not for measuring local elapsed time.
    const age = performance.now() - lastStatusRequestStartedAt;
    setText("observed-at", `${lastStatus.observed_at} (request age ${Math.max(0, Math.round(age / 1000))}s)`);
    if (age > lastStatus.stale_after_ms)
        setBadge("freshness", "stale", "bad");
    else
        setBadge("freshness", "fresh", "good");
}

function renderService(s) {
    if (s.status !== "ok") {
        setBadge("service-state", unavailableText(s), "bad");
        ["service-detail", "service-boot", "service-since", "service-invocation"].forEach(n => setText(n, "unavailable"));
        return;
    }
    const tone = { running: "good", starting: "warn", stopping: "warn", stopped: "warn" }[s.state] || "bad";
    setBadge("service-state", s.state, tone);
    setText("service-detail", `${s.active_state} (${s.sub_state}), result ${s.result}, pid ${s.main_pid ?? "none"}`);
    setText("service-boot", s.boot_enablement ?? "unavailable");
    setText("service-since", s.active_since ?? "not active");
    setText("service-invocation", s.invocation_id ?? "none");
}

function renderChain(c) {
    const fields = ["chain-identity", "chain-network", "chain-version", "chain-daa", "chain-blocks", "chain-peers"];
    if (c.status !== "ok") {
        setBadge("chain-state", "unavailable", "bad");
        setText("chain-identity", unavailableText(c));
        fields.slice(1).forEach(n => setText(n, "unavailable"));
        return;
    }
    const tone = { synced: "good", syncing: "warn" }[c.state] || "bad";
    setBadge("chain-state", c.state === "synced" ? "synced (observed)" : c.state, tone);
    const id = c.identity;
    setText("chain-identity", id.match ? `matches expected (chain ${id.pq_chain_id.slice(0, 16)}...)` : `MISMATCH: ${id.error}`);
    setText("chain-network", id.network_id);
    setText("chain-version", id.server_version);
    setText("chain-daa", c.virtual_daa_score);
    setText("chain-blocks", c.dag.status === "ok" ? `${c.dag.block_count} / ${c.dag.header_count}` : unavailableText(c.dag));
    setText("chain-peers", c.peers.status === "ok" ? `${c.peers.connected} connected (${c.peers.outbound} outbound)` : unavailableText(c.peers));
}

function renderDisk(d) {
    setText("disk-path", d.path ?? lastStatus.target.appdir);
    if (d.status !== "ok") {
        setText("disk-available", unavailableText(d));
        setText("disk-used", "unavailable");
        return;
    }
    setText("disk-available", bytes(d.available_bytes));
    setText("disk-used", `${bytes(d.used_bytes)} / ${bytes(d.total_bytes)}`);
}

function renderOperation(op) {
    if (!op || op.status === "unavailable") {
        ["op-id", "op-action", "op-outcome", "op-message", "op-times"].forEach(n => setText(n, op ? "unavailable" : "none"));
        setBadge("op-state", op ? "unavailable" : "none");
        return;
    }
    setText("op-id", op.id);
    setText("op-action", actionText(op));
    const tone = { final: op.outcome === "succeeded" ? "good" : "bad", pending: "warn", uncertain: "bad" }[op.state];
    setBadge("op-state", op.state, tone);
    setText("op-outcome", op.outcome ?? "");
    setText("op-message", op.message);
    setText("op-times", `${op.requested_at} / ${op.updated_at}`);
}

function actionText(op) {
    const p = op.params || {};
    if (op.action === "config") {
        const set = Object.entries(p.set || {}).map(([k, v]) => `${k}=${v}`).join(", ");
        const restart = p.restart === undefined ? "" : p.restart ? "; then restart" : "; no restart";
        return `config: change settings${set ? " " + set : ""}${restart}`;
    }
    if (op.action === "install" || op.action === "update")
        return `${op.action}: artifact ${p.commit || op.target?.artifact_commit || "unknown"}`;
    if (op.action === "bridge_setup")
        return "Bridge setup: owned unit and settings";
    return p.service === "bridge" ? `Bridge ${op.action}` : op.action;
}

function tableFor(op) {
    return op?.params?.service === "bridge" ? TABLES.bridge : TABLES.node;
}

function sameValue(t, key, a, b) {
    if (a === null || a === undefined || b === null || b === undefined)
        return a === b;
    const spec = t.editable[key];
    const numeric = spec && !spec.options && !spec.pattern;
    return numeric && String(a).trim() !== "" && String(b).trim() !== "" ? Number(a) === Number(b) : String(a) === String(b);
}

function effectiveText(cfg, f) {
    const eff = cfg.effective || {};
    if (eff.status !== "ok")
        return "unavailable" + (eff.status && eff.status !== "unavailable" ? ` (${eff.status})` : "") +
            ": " + (eff.reason || "not reported");
    if (f.effective === null || f.effective === undefined || f.effective === "")
        return cfg.service === "bridge" ? "unavailable: not in the running copy" : "unavailable: not in the running command line";
    return String(f.effective);
}

function cell(row, text, qa) {
    const td = document.createElement("td");
    td.textContent = text === null || text === undefined || text === "" ? "unavailable" : String(text);
    if (qa)
        td.setAttribute("data-qa", qa);
    row.appendChild(td);
    return td;
}

function settingInput(t, f) {
    const spec = t.editable[f.key];
    let input;
    if (spec.options) {
        input = document.createElement("select");
        spec.options.forEach(v => {
            const o = document.createElement("option");
            o.value = v;
            o.textContent = v;
            input.appendChild(o);
        });
    } else if (spec.pattern) {
        input = document.createElement("input");
        input.type = "text";
        input.pattern = spec.pattern;
        input.required = true;
    } else {
        input = document.createElement("input");
        input.type = "number";
        input.min = String(spec.min);
        input.max = String(spec.max);
        input.step = String(spec.step);
    }
    input.value = f.saved ?? "";
    input.setAttribute("data-qa", `${t.row}-${f.key}-input`);
    return input;
}

/* Rows are rebuilt (inputs prefilled from saved) only when the saved revision changes, so polling
 * never discards an operator's unsent edits; effective values and markers update on every poll. */
function renderConfig(t, cfg) {
    const q = name => `${t.prefix}-${name}`;
    const ok = cfg && Array.isArray(cfg.fields);
    const unitConflict = ok && cfg.status === "ok" && cfg.unit_status;
    $(q("status")).hidden = ok && cfg.status === "ok" && !unitConflict;
    if (unitConflict)
        $(q("status")).textContent = `${t.label} unit does not take these settings from the settings file: ` +
            `${cfg.unit_status.reason || "no reason given"}. Saved values may not apply at the next restart.`;
    if (!ok) {
        $(q("status")).textContent = `${t.label} settings ` + (cfg ? unavailableText(cfg) : "unavailable: not reported by the helper");
        ["revision", "effective-status", "restart-required"].forEach(n => setText(q(n), "unavailable"));
        $(q("rows")).textContent = "";
        t.shown = null;
        t.rows = {};
        updateButtons();
        return;
    }
    if (cfg.status !== "ok")
        $(q("status")).textContent = `${t.label} settings file ${cfg.file || ""} is ${cfg.status}: ${cfg.reason || "no reason given"}. Apply is disabled.`;
    setText(q("revision"), cfg.revision ? cfg.revision.slice(0, 12) : "unavailable");
    $(q("revision")).title = cfg.revision || "";
    const eff = cfg.effective || {};
    setText(q("effective-status"), eff.status === "ok" ? "ok" : `${eff.status || "unavailable"}: ${eff.reason || "not reported"}`);
    setText(q("restart-required"), { true: "yes — restart to apply", false: "no" }[cfg.restart_required] || "unknown");
    const keys = cfg.fields.map(f => f.key).join(",");
    if (!t.shown || t.shown.revision !== cfg.revision || t.shown.status !== cfg.status ||
        t.shown.fields.map(f => f.key).join(",") !== keys) {
        const body = $(q("rows"));
        body.textContent = "";
        t.rows = {};
        cfg.fields.forEach(f => {
            const tr = document.createElement("tr");
            const name = cell(tr, f.key);
            name.id = `${t.row}-${f.key}-name`;
            cell(tr, f.kind);
            cell(tr, f.allowed);
            cell(tr, f.saved, `${t.row}-${f.key}-saved`);
            const row = { field: f };
            row.effective = cell(tr, "", `${t.row}-${f.key}-effective`);
            row.pending = cell(tr, "", `${t.row}-${f.key}-pending`);
            const td = document.createElement("td");
            if (f.kind === "editable" && t.editable[f.key]) {
                td.appendChild(row.input = settingInput(t, f));
                row.input.setAttribute("aria-labelledby", name.id);
            } else
                td.textContent = f.kind === "bootstrap-only" ? "fixed at install" : "not editable";
            tr.appendChild(td);
            body.appendChild(tr);
            t.rows[f.key] = row;
        });
    }
    t.shown = cfg;
    cfg.fields.forEach(f => {
        const row = t.rows[f.key];
        row.field = f;
        row.effective.textContent = effectiveText(cfg, f);
        const pending = eff.status === "ok" && f.effective !== null && f.effective !== undefined && !sameValue(t, f.key, f.saved, f.effective);
        row.pending.textContent = pending ? "pending restart" : "";
        row.pending.className = pending ? "badge warn" : "";
    });
    updateButtons();
}

function renderRestartChoice(t, svc) {
    const state = svc && svc.status === "ok" ? svc.state : "unavailable";
    if (state === t.lastState)
        return; // keep the operator's own choice between polls
    t.lastState = state;
    const box = $(`${t.prefix}-restart-now`);
    box.disabled = state === "stopped";
    box.checked = state === "running";
    setText(`${t.prefix}-restart-note`, {
        running: `the ${t.label} restarts once so the new settings take effect`,
        stopped: `the ${t.label} is stopped: Apply only saves the settings; it stays stopped and uses them at its next start`,
    }[state] || `service is ${state}; without restart the settings are saved and apply at the next restart`);
}

function count(v) {
    return typeof v === "number" ? String(v) : "unavailable";
}

/* The Bridge section: ownership and unit from systemd, settings from the helper, statistics from the Bridge's own
 * /api/stats DTO. Payout addresses are shown in full; accepted shares are share accounting, never reward. */
function renderBridge(b) {
    lastBridge = b || null;
    if (!b) {
        setBadge("bridge-state", "unavailable: this helper reports no Bridge", "bad");
        updateButtons();
        return;
    }
    const own = b.ownership;
    const foreign = own && typeof own === "object" ? own.foreign : null;
    const unknown = own && typeof own === "object" ? own.unavailable : null;
    setText("bridge-ownership", own === "owned" ? "owned by this installation" : own === "not_set_up" ? "not set up"
        : unknown ? `UNKNOWN: ${unknown}` : `FOREIGN: ${foreign}`);
    const svc = b.service || {};
    if (own === "not_set_up")
        setBadge("bridge-state", "not set up", "warn");
    else if (svc.status !== "ok")
        setBadge("bridge-state", unavailableText(svc), "bad");
    else
        setBadge("bridge-state", svc.state, { running: "good", starting: "warn", stopping: "warn", stopped: "warn" }[svc.state] || "bad");
    setText("bridge-detail", svc.status === "ok" ? `${svc.active_state} (${svc.sub_state}), result ${svc.result}, pid ${svc.main_pid ?? "none"}` : "-");
    setText("bridge-boot", svc.boot_enablement ?? "-");
    setText("bridge-invocation", svc.invocation_id ?? "none");
    const bin = b.binary || {};
    setText("bridge-binary", bin.path ? `${bin.path}${bin.matches_installed === false ? " (NOT the installed artifact; set up again to re-render)" : ""}` : "-");
    setText("bridge-running-binary", runningBinaryText(bin));
    const listen = b.stratum?.listen;
    if (!listen)
        setText("bridge-endpoint", "unavailable");
    else {
        const [host, port] = [listen.slice(0, listen.lastIndexOf(":")), listen.slice(listen.lastIndexOf(":") + 1)];
        setText("bridge-endpoint", host === "0.0.0.0"
            ? `stratum+tcp://${window.location.hostname}:${port} (all interfaces of this host)`
            : `stratum+tcp://${host}:${port} (this host only; set stratum_listen to 0.0.0.0:${port} for miners on the network)`);
    }
    const listening = b.stratum?.listening;
    setText("bridge-listening", listening === true ? "listening" : listening === false
        ? "not listening yet (the Bridge opens it after the node reports synced)" : "unavailable: the Bridge is not running");
    renderBridgeStats(b.stats);
    renderRestartChoice(TABLES.bridge, svc);
    renderConfig(TABLES.bridge, b.config);
    updateButtons();
}

/* The running Bridge executable (/proc/<pid>/exe, verified against its node-bin's SHA256SUMS), separate from the unit's
 * next start: after `bridge setup` re-renders the unit for a new artifact the old process keeps running until the
 * operator restarts it. The page never restarts the Bridge on its own. */
function runningBinaryText(bin) {
    const run = bin.running || {};
    switch (bin.state) {
    case "current":
        return `${run.path} (sealed, same as next start)`;
    case "restart_required":
        return `${run.path} (sealed) - RESTART REQUIRED: the next start runs ${bin.path}`;
    case "next_start_unverified":
        return `${run.path} (sealed) - do NOT restart: the next start ${bin.path ?? "unknown"} is not verified` +
            `${bin.next_start?.reason ? " (" + bin.next_start.reason + ")" : ""}; run bridge setup for the installed artifact first`;
    case "unverified":
        return `${run.path ?? "unknown"} - NOT the sealed stratum-bridge of its node-bin${run.reason ? ": " + run.reason : ""}`;
    case "not_running":
        return "not running";
    default:
        return unavailableText(run.status ? run : { reason: "not reported by this helper" });
    }
}

function renderBridgeStats(st) {
    const names = ["bridge-total-shares", "bridge-total-blocks", "bridge-active-workers", "bridge-network", "bridge-uptime"];
    const body = $("bridge-workers");
    if (!st || st.status !== "ok") {
        setText("bridge-stats-observed", st ? unavailableText(st) : "unavailable");
        names.forEach(n => setText(n, "unavailable"));
        body.textContent = "";
        return;
    }
    const d = st.dto || {};
    setText("bridge-stats-observed", `${st.observed_at} from ${st.source}`);
    setText("bridge-total-shares", count(d.totalShares));
    setText("bridge-total-blocks", count(d.totalBlocks));
    setText("bridge-active-workers", count(d.activeWorkers));
    setText("bridge-network", `difficulty ${d.networkDifficulty ?? "unavailable"}, ${count(d.networkBlockCount)} blocks`);
    setText("bridge-uptime", typeof d.bridgeUptime === "number" ? `${d.bridgeUptime} s` : "unavailable");
    body.textContent = "";
    (Array.isArray(d.workers) ? d.workers : []).forEach(w => {
        const tr = document.createElement("tr");
        cell(tr, w.worker, "bridge-worker-name");
        cell(tr, w.wallet, "bridge-worker-wallet").className = "mono payout";
        cell(tr, w.status ?? "unavailable", "bridge-worker-status");
        cell(tr, count(w.shares), "bridge-worker-shares");
        cell(tr, count(w.stale));
        cell(tr, count(w.invalid));
        cell(tr, count(w.blocks), "bridge-worker-blocks");
        cell(tr, w.currentDifficulty ?? "unavailable");
        cell(tr, typeof w.lastSeen === "number" ? new Date(w.lastSeen * 1000).toISOString() : "unavailable");
        body.appendChild(tr);
    });
    if (!body.children.length) {
        const tr = document.createElement("tr");
        const td = cell(tr, "no worker has authorized with the Bridge");
        td.colSpan = 9;
        body.appendChild(tr);
    }
}

/* The console path that continues a retained update transition (README §5). Rendered from status.install.update, the
 * durable record, so it stays visible after later unrelated operations replace the Operation section. */
function recoveryText(upd) {
    const to = upd.to || "B";
    const retry = `sudo qaspa-operator update --artifact qaspa-node-role-${to}.tar --expect-seal <B seal> ` +
        `--expect-commit ${to} --op-id <new ID>`;
    switch (upd.stage) {
    case "switching":
        return `the update to ${to} was interrupted while switching; the record still names the previous artifact. ` +
            `Finish it from the console with a new operation ID: ${retry}`;
    case "finalizing":
        return `${to} ran verified, but moving the Cockpit page or the helper link did not finish; the record still ` +
            `names the previous artifact. Finish it: ${retry}. The retry skips the restart only while ${to} still runs ` +
            `verified; otherwise it switches again.`;
    case "restoring":
        return `${to} failed and the recovery of the previous artifact is unresolved. Retry restoring it (nothing from ` +
            `${to} is used): ${retry}. Install and updates to other artifacts are refused until then.`;
    case "failed":
        if (upd.reason === "node_db_version_changed")
            return `${to} failed and the previous artifact was not restarted on possibly migrated data (different node DB ` +
                `version). Data and journal are kept; restore its data from backup before pointing the unit back.`;
        if (upd.reason === "a_unit_not_restorable")
            return `${to} failed with the same node DB version, but the previous artifact's unit could not be restored` +
                `${upd.error ? " (" + upd.error + ")" : ""}. The data was not migrated; reinstall the previous artifact ` +
                `(same commit and seal) from the console to re-render its unit.`;
        return `${to} failed${upd.error ? " (" + upd.error + ")" : ""}. Inspect the recorded failure with qaspa-operator ` +
            `status and the journal from the console before restoring any data.`;
    default:
        return `update to ${to} at stage ${upd.stage}: inspect it with qaspa-operator status from the console`;
    }
}

/* The node binary actually running (/proc/<pid>/exe), compared with the artifact the record names. */
function runningNodeText(run, recorded) {
    if (!run || run.status !== "ok")
        return run ? unavailableText(run) : "unavailable: not reported by this helper";
    if (run.matches_record)
        return `${run.path} (sealed; the recorded artifact)`;
    if (!run.verified)
        return `${run.path} - NOT the sealed kaspad of its node-bin${run.reason ? ": " + run.reason : ""}`;
    return `${run.path} (sealed ${run.commit ?? "unknown"}) - NOT the recorded artifact ${recorded.commit ?? "unknown"}`;
}

function renderInstall(inst) {
    const names = ["install-commit", "install-seal", "install-node-bin", "install-stage", "install-previous", "install-running",
                   "install-update", "install-recovery"];
    if (!inst || inst.status !== "ok") {
        names.forEach(n => setText(n, inst ? unavailableText(inst) : "unavailable: not reported by the helper"));
        return;
    }
    const a = inst.artifact || {};
    setText("install-commit", a.commit ?? "unavailable");
    setText("install-seal", a.seal ?? "unavailable");
    setText("install-node-bin", a.node_bin ?? "unavailable");
    setText("install-stage", inst.stage ?? "unavailable");
    setText("install-previous", inst.previous_artifact?.commit ?? "none");
    setText("install-running", runningNodeText(inst.running, a));
    const upd = inst.update;
    setText("install-update", upd && upd.stage
        ? `${upd.stage}: update to ${upd.to ?? "unknown"}${upd.error ? " - error: " + upd.error : ""}` : "none");
    setText("install-recovery", upd && upd.stage ? recoveryText(upd) : "none needed");
}

/* STILL is checked when the reply arrives: a reply requested before the ownership changed is dropped. */
function journalInto(name, argv, still = () => true) {
    return helper(["journal", "--lines", "40", ...argv], "try").then(j => {
        if (still())
            $(name).textContent = j.status === "ok" ? (j.lines.join("\n") || "(no entries)") : unavailableText(j);
    }, ex => {
        if (still())
            $(name).textContent = "unavailable: " + (ex.message || ex.problem);
    });
}

function refreshJournal() {
    const owned = () => lastBridge?.ownership === "owned";
    if (!owned())
        $("bridge-journal").textContent = "";
    const bridge = owned() ? journalInto("bridge-journal", TABLES.bridge.argv, owned) : Promise.resolve();
    return Promise.all([journalInto("journal", []), bridge]);
}

/* A structured helper error (for example invalid_config, exit 2) is a JSON result, not a status: it never replaces
 * the last valid snapshot, whose request time keeps ageing so its values turn stale. */
function statusError(message) {
    $("load-error").hidden = false;
    $("load-error").textContent = "Status unavailable: " + message;
    renderFreshness();
}

function validStatus(s) {
    return Boolean(s) && s.schema === "qaspa.operator.status.v1" && typeof s.stale_after_ms === "number" &&
        Boolean(s.target && s.service && s.chain && s.disk);
}

function refresh() {
    const startedAt = performance.now();
    return helper(["status"], "try").then(s => {
        if (lastStatusRequestStartedAt !== null && startedAt < lastStatusRequestStartedAt)
            return;
        if (!validStatus(s)) {
            statusError(s ? `${s.result || s.schema || "unexpected result"}: ${s.message || "no message"}` : "no JSON result");
            return;
        }
        try {
            lastStatus = s;
            lastStatusRequestStartedAt = startedAt;
            setText("target-unit", s.target.unit);
            setText("target-profile", s.target.profile);
            renderService(s.service);
            renderRestartChoice(TABLES.node, s.service);
            renderChain(s.chain);
            renderDisk(s.disk);
            renderConfig(TABLES.node, s.config);
            renderInstall(s.install);
            renderBridge(s.bridge);
            if (!pollingOp && !holdLocal && startedAt > receiptSettledAt)
                renderOperation(s.operation);
            $("load-error").hidden = true;
            renderFreshness();
        } catch (e) {
            statusError("status could not be rendered: " + e.message);
            return;
        }
        return refreshJournal();
    }, ex => {
        if (lastStatusRequestStartedAt !== null && startedAt < lastStatusRequestStartedAt)
            return;
        statusError(ex.message || ex.problem);
    });
}

function trackOperation(id) {
    sessionStorage.setItem(OP_KEY, id);
    pollingOp = id;
    updateButtons();
}

/* Actions stay disabled while this tab tracks any operation; Apply also needs a valid settings view, and Bridge
 * lifecycle needs a Bridge this installation owns. Hiding or disabling is convenience: the helper decides. */
function updateButtons() {
    const busy = Boolean(pollingOp);
    ["start", "stop", "restart"].forEach(n => { $(n).disabled = busy });
    for (const t of Object.values(TABLES))
        $(`${t.prefix}-apply`).disabled = busy || !t.shown || t.shown.status !== "ok";
    const owned = lastBridge?.ownership === "owned";
    $("bridge-setup").disabled = busy || !lastBridge || (lastBridge.ownership !== "owned" && lastBridge.ownership !== "not_set_up");
    $("bridge-setup").textContent = owned ? "Re-render Bridge unit" : "Set up Bridge";
    ["bridge-start", "bridge-stop", "bridge-restart"].forEach(n => { $(n).disabled = busy || !owned });
}

function finishTracking() {
    pollingOp = null;
    sessionStorage.removeItem(OP_KEY);
    updateButtons();
}

/* Settings outcome, from an immediate helper result or from the followed receipt. */
function settingsOutcome(t, r) {
    const op = r.operation;
    const message = op?.message || r.message || "";
    // An immediate conflict is a stale base revision unless another operation holds the host lock (the helper then
    // reports `active_operation`): that rejection changed nothing, so the draft is kept.
    const contention = r.result === "conflict" &&
        (Object.prototype.hasOwnProperty.call(r, "active_operation") || /another Qaspa operation|pending/i.test(message));
    if (contention) {
        setText(`${t.prefix}-message`, `not applied: ${message}; your edits are kept, apply again when it has finished`);
        return;
    }
    const stale = r.result === "conflict" ||
        (Boolean(op) && (op.outcome === "conflict" || /stale config|base revision/i.test(message)));
    if (stale) {
        setText(`${t.prefix}-message`, "settings changed elsewhere; reloaded, review and apply again");
        t.shown = null; // rebuild the inputs from the newly saved values
        refresh();
        return;
    }
    const outcome = op ? (op.state === "final" ? op.outcome : op.state) : r.result;
    setText(`${t.prefix}-message`, `${outcome}: ${message}`);
}

/* A missing receipt is not a terminal result: the detached worker may not have
 * published it yet. Never resubmit an action to discover its outcome. */
function followOperation(id) {
    trackOperation(id);
    const unresolved = message => {
        setText("op-id", id);
        setBadge("op-state", "unknown", "bad");
        setText("op-outcome", "");
        setText("op-times", "");
        setText("op-message", message + "; still tracking. If the receipt has expired, inspect the unit and journal via CLI before opening a new tab.");
        window.setTimeout(step, 2000);
    };
    const step = () => {
        if (pollingOp !== id)
            return;
        return helper(["op", "--id", id], "try").then(r => {
            if (pollingOp !== id)
                return;
            const op = r?.operation;
            if (op?.id !== id || !["pending", "final", "uncertain"].includes(op.state)) {
                unresolved(r?.message || "operation receipt unavailable");
                return;
            }
            renderOperation(op);
            if (op.state === "pending") {
                window.setTimeout(step, 1000);
                return;
            }
            receiptSettledAt = performance.now();
            finishTracking();
            if (op.action === "config")
                settingsOutcome(tableFor(op), { operation: op });
            refresh();
        }, ex => {
            if (pollingOp === id)
                unresolved("cannot read operation: " + (ex.message || ex.problem));
        });
    };
    return step();
}

/* Persist the ID before sending: the response channel can disappear after submission.
 * The mutation is sent exactly once; its outcome is only ever learned by reading the receipt. */
function submitOperation(action, argv, settled) {
    const id = window.crypto.randomUUID();
    holdLocal = false;
    trackOperation(id);
    setText("op-id", id);
    setText("op-action", action);
    setBadge("op-state", "submitting", "warn");
    setText("op-outcome", "");
    setText("op-message", "");
    helper([...argv, "--op-id", id, "--detach"], "require").then(r => {
        if (!r || r.result === "submitted" || r.result === "existing" || r.result === "uncertain") {
            followOperation(id);
            return;
        }
        if (r.operation) {
            receiptSettledAt = performance.now();
            renderOperation(r.operation);
        } else {
            holdLocal = true;
            setBadge("op-state", r.result, "bad");
            setText("op-message", r.message);
        }
        finishTracking();
        if (settled)
            settled(r);
    }, ex => {
        // A disconnected channel is not proof that systemd did not receive the request.
        setBadge("op-state", "unknown", "bad");
        setText("op-message", "submission outcome unavailable: " + (ex.message || ex.problem));
        followOperation(id);
    });
}

const LIMITED = "administrative access is required; this session has limited access";

function rejectLimited() {
    /* The helper, Cockpit and polkit refuse this server side as well; this only avoids waiting on a
     * superuser channel that a limited session can never open. */
    holdLocal = true;
    setBadge("op-state", "rejected", "bad");
    setText("op-message", LIMITED);
}

/* Node Start, Stop and Restart: the same detached act and receipt tracking as the Bridge buttons. The helper checks
 * the actual unit state (restart of a stopped unit is refused, exit 3) and this installation's ownership. */
function nodeAction(verb) {
    if (pollingOp)
        return;
    if (!adminSession())
        return rejectLimited();
    submitOperation(verb, ["act", verb]);
}

function bridgeAction(argv, label) {
    if (pollingOp)
        return;
    if (!adminSession())
        return rejectLimited();
    submitOperation(label, argv);
}

/* Only changed values of the table's fixed editable keys are sent, against the revision the inputs were filled from. */
function applySettings(t) {
    const say = text => setText(`${t.prefix}-message`, text);
    if (pollingOp)
        return;
    if (!adminSession()) {
        say("rejected: " + LIMITED);
        return;
    }
    const cfg = t.shown;
    if (!cfg || cfg.status !== "ok" || !cfg.revision) {
        say("settings unavailable; nothing was sent");
        return;
    }
    const changes = [];
    for (const f of cfg.fields) {
        const input = t.rows[f.key]?.input;
        if (!input || f.kind !== "editable" || !Object.prototype.hasOwnProperty.call(t.editable, f.key))
            continue;
        const value = String(input.value).trim();
        if (value === "" || !input.checkValidity()) {
            say(`invalid value for ${f.key}: allowed ${f.allowed}; nothing was sent`);
            return;
        }
        if (!sameValue(t, f.key, value, f.saved))
            changes.push(`${f.key}=${value}`);
    }
    if (!changes.length) {
        say("no change");
        return;
    }
    const box = $(`${t.prefix}-restart-now`);
    const restartNow = box.checked && !box.disabled;
    say(`submitting ${changes.join(" ")}${restartNow ? " with restart" : ""}`);
    submitOperation(t === TABLES.bridge ? "Bridge config" : "config",
                    ["config", "set", ...changes, "--base-revision", cfg.revision, ...(restartNow ? ["--restart"] : []), ...t.argv],
                    r => settingsOutcome(t, r));
}

/* Diagnose: qaspa-operator doctor --json, read-only, with the session's access ("try": an administrative session sees
 * every check, a limited one gets `incomplete` with the checks that need it). The checks, reasons and next actions
 * come from the helper's JSON (qaspa.doctor.v1); the page keeps no texts of its own for them (doctor plan §4). */
const DOCTOR_TONES = { ok: "good", warn: "warn", fail: "bad", incomplete: "warn", unavailable: "warn" };
const DOCTOR_ORDER = { fail: 0, unavailable: 1, warn: 2, info: 3, ok: 4, not_applicable: 5 };
let diagnosing = false;

function renderDoctor(d) {
    const body = $("doctor-checks");
    body.replaceChildren();
    if (!d || d.schema !== "qaspa.doctor.v1" || !Array.isArray(d.checks)) {
        setBadge("doctor-verdict", "error", "bad");
        setText("doctor-message", "doctor gave no result: " + (d ? `${d.result || d.schema || "unexpected"}: ${d.message || ""}`
            : "no JSON result"));
        return;
    }
    setBadge("doctor-verdict", d.verdict, DOCTOR_TONES[d.verdict]);
    const limited = d.verdict === "incomplete" && !adminSession() ? "; some checks need administrative access" : "";
    setText("doctor-message", `${d.checks.length} checks in ${d.elapsed_ms} ms at ${d.observed_at}${limited}`);
    [...d.checks].sort((a, b) => (DOCTOR_ORDER[a.status] ?? 9) - (DOCTOR_ORDER[b.status] ?? 9)).forEach(c => {
        const row = document.createElement("tr");
        row.setAttribute("data-qa-check", c.id);
        const cell = text => {
            const td = document.createElement("td");
            td.textContent = text || "";
            row.appendChild(td);
            return td;
        };
        cell(c.id).className = "mono";
        const badge = document.createElement("span");
        badge.className = "badge" + (DOCTOR_TONES[c.status] ? " " + DOCTOR_TONES[c.status] : "");
        badge.textContent = c.status + (c.cause ? ` (${c.cause})` : "");
        cell("").appendChild(badge);
        cell(c.reason);
        cell(c.next_action ? `${c.next_action} (${c.doc})` : "");
        body.appendChild(row);
    });
}

function diagnose() {
    if (diagnosing)
        return;
    diagnosing = true;
    $("diagnose").disabled = true;
    setBadge("doctor-verdict", "running", "");
    setText("doctor-message", "collecting (at most 15 s)");
    helper(["doctor", "--json"], "try")
        .then(renderDoctor, ex => {
            $("doctor-checks").replaceChildren();
            setBadge("doctor-verdict", "error", "bad");
            setText("doctor-message", "doctor did not answer: " + (ex.message || ex.problem || String(ex)));
        })
        .finally(() => {
            diagnosing = false;
            $("diagnose").disabled = false;
        });
}

document.addEventListener("DOMContentLoaded", () => {
    $("diagnose").addEventListener("click", diagnose);
    ["start", "stop", "restart"].forEach(verb => $(verb).addEventListener("click", () => nodeAction(verb)));
    $("settings-apply").addEventListener("click", () => applySettings(TABLES.node));
    $("bridge-settings-apply").addEventListener("click", () => applySettings(TABLES.bridge));
    $("bridge-setup").addEventListener("click", () => bridgeAction(["bridge", "setup"], "Bridge setup"));
    $("bridge-start").addEventListener("click", () => bridgeAction(["act", "start", ...TABLES.bridge.argv], "Bridge start"));
    $("bridge-stop").addEventListener("click", () => bridgeAction(["act", "stop", ...TABLES.bridge.argv], "Bridge stop"));
    $("bridge-restart").addEventListener("click", () => bridgeAction(["act", "restart", ...TABLES.bridge.argv], "Bridge restart"));
    updateButtons();
    const su = cockpit.dbus(null, { bus: "internal" }).proxy("cockpit.Superuser", "/superuser");
    const access = () => {
        superuser = su.Current;
        setText("access", adminSession() ? "administrative" : "limited (" + (superuser || "unknown") + ")");
    };
    su.wait(access);
    su.addEventListener("changed", access);
    const pending = sessionStorage.getItem(OP_KEY);
    if (pending)
        followOperation(pending);
    refresh();
    window.setInterval(refresh, POLL_MS);
    window.setInterval(renderFreshness, 1000);
    cockpit.transport.wait(() => document.body.setAttribute("data-qa-ready", "1"));
});
