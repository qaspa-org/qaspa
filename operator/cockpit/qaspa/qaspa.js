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
let superuser = null; /* Cockpit's session access: "none", "init" or the active superuser bridge */

/* The only keys the page can ever send; the helper rejects everything else as well. */
const EDITABLE = {
    outpeers: { min: 0, max: 32, step: 1 },
    maxinpeers: { min: 0, max: 128, step: 1 },
    ram_scale: { min: 0.1, max: 4, step: 0.01 },
    log_level: { options: ["off", "error", "warn", "info", "debug", "trace"] },
};
let shownConfig = null; /* the config view whose saved values prefill the inputs; its revision is the base */
let settingsRows = {};
let lastServiceState = null;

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
    return op.action;
}

function sameValue(key, a, b) {
    if (a === null || a === undefined || b === null || b === undefined)
        return a === b;
    const numeric = EDITABLE[key] && !EDITABLE[key].options;
    return numeric && String(a).trim() !== "" && String(b).trim() !== "" ? Number(a) === Number(b) : String(a) === String(b);
}

function effectiveText(cfg, f) {
    const eff = cfg.effective || {};
    if (eff.status !== "ok")
        return "unavailable" + (eff.status && eff.status !== "unavailable" ? ` (${eff.status})` : "") +
            ": " + (eff.reason || "not reported");
    if (f.effective === null || f.effective === undefined || f.effective === "")
        return "unavailable: not in the running command line";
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

function settingInput(f) {
    const spec = EDITABLE[f.key];
    let input;
    if (spec.options) {
        input = document.createElement("select");
        spec.options.forEach(v => {
            const o = document.createElement("option");
            o.value = v;
            o.textContent = v;
            input.appendChild(o);
        });
    } else {
        input = document.createElement("input");
        input.type = "number";
        input.min = String(spec.min);
        input.max = String(spec.max);
        input.step = String(spec.step);
    }
    input.value = f.saved ?? "";
    input.setAttribute("data-qa", `setting-${f.key}-input`);
    return input;
}

/* Rows are rebuilt (inputs prefilled from saved) only when the saved revision changes, so polling
 * never discards an operator's unsent edits; effective values and markers update on every poll. */
function renderConfig(cfg) {
    const ok = cfg && Array.isArray(cfg.fields);
    $("settings-status").hidden = ok && cfg.status === "ok";
    if (!ok) {
        $("settings-status").textContent = "Settings " + (cfg ? unavailableText(cfg) : "unavailable: not reported by the helper");
        ["settings-revision", "settings-effective-status", "settings-restart-required"].forEach(n => setText(n, "unavailable"));
        $("settings-rows").textContent = "";
        shownConfig = null;
        settingsRows = {};
        updateButtons();
        return;
    }
    if (cfg.status !== "ok")
        $("settings-status").textContent = `Settings file ${cfg.file || ""} is invalid: ${cfg.reason || "no reason given"}. Fix it from the console; Apply is disabled.`;
    setText("settings-revision", cfg.revision ? cfg.revision.slice(0, 12) : "unavailable");
    $("settings-revision").title = cfg.revision || "";
    const eff = cfg.effective || {};
    setText("settings-effective-status", eff.status === "ok" ? "ok" : `${eff.status || "unavailable"}: ${eff.reason || "not reported"}`);
    setText("settings-restart-required", { true: "yes — restart to apply", false: "no" }[cfg.restart_required] || "unknown");
    const keys = cfg.fields.map(f => f.key).join(",");
    if (!shownConfig || shownConfig.revision !== cfg.revision || shownConfig.status !== cfg.status ||
        shownConfig.fields.map(f => f.key).join(",") !== keys) {
        const body = $("settings-rows");
        body.textContent = "";
        settingsRows = {};
        cfg.fields.forEach(f => {
            const tr = document.createElement("tr");
            cell(tr, f.key);
            cell(tr, f.kind);
            cell(tr, f.allowed);
            cell(tr, f.saved, `setting-${f.key}-saved`);
            const row = { field: f };
            row.effective = cell(tr, "", `setting-${f.key}-effective`);
            row.pending = cell(tr, "", `setting-${f.key}-pending`);
            const td = document.createElement("td");
            if (f.kind === "editable" && EDITABLE[f.key])
                td.appendChild(row.input = settingInput(f));
            else
                td.textContent = f.kind === "bootstrap-only" ? "fixed at install" : "not editable";
            tr.appendChild(td);
            body.appendChild(tr);
            settingsRows[f.key] = row;
        });
    }
    shownConfig = cfg;
    cfg.fields.forEach(f => {
        const row = settingsRows[f.key];
        row.field = f;
        row.effective.textContent = effectiveText(cfg, f);
        const pending = eff.status === "ok" && f.effective !== null && f.effective !== undefined && !sameValue(f.key, f.saved, f.effective);
        row.pending.textContent = pending ? "pending restart" : "";
        row.pending.className = pending ? "badge warn" : "";
    });
    updateButtons();
}

function renderRestartChoice(svc) {
    const state = svc.status === "ok" ? svc.state : "unavailable";
    if (state === lastServiceState)
        return; // keep the operator's own choice between polls
    lastServiceState = state;
    const box = $("settings-restart-now");
    box.disabled = state === "stopped";
    box.checked = state === "running";
    setText("settings-restart-note", {
        running: "the node restarts once so the new settings take effect",
        stopped: "the node is stopped: Apply only saves the settings; it stays stopped and uses them at its next start",
    }[state] || `service is ${state}; without restart the settings are saved and apply at the next restart`);
}

function renderInstall(inst) {
    const names = ["install-commit", "install-seal", "install-node-bin", "install-stage", "install-previous"];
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
}

function refreshJournal() {
    return helper(["journal", "--lines", "40"], "try").then(j => {
        $("journal").textContent = j.status === "ok" ? (j.lines.join("\n") || "(no entries)") : unavailableText(j);
    }, ex => {
        $("journal").textContent = "unavailable: " + (ex.message || ex.problem);
    });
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
            renderRestartChoice(s.service);
            renderChain(s.chain);
            renderDisk(s.disk);
            renderConfig(s.config);
            renderInstall(s.install);
            if (!pollingOp && !holdLocal)
                renderOperation(s.operation);
            $("load-error").hidden = true;
            renderFreshness();
        } catch (e) {
            statusError("status could not be rendered: " + e.message);
            return;
        }
        return refreshJournal();
    }, ex => statusError(ex.message || ex.problem));
}

function trackOperation(id) {
    sessionStorage.setItem(OP_KEY, id);
    pollingOp = id;
    updateButtons();
}

/* Restart and Apply stay disabled while this tab tracks any operation; Apply also needs a valid settings view. */
function updateButtons() {
    $("restart").disabled = Boolean(pollingOp);
    $("settings-apply").disabled = Boolean(pollingOp) || !shownConfig || shownConfig.status !== "ok";
}

function finishTracking() {
    pollingOp = null;
    sessionStorage.removeItem(OP_KEY);
    updateButtons();
}

/* Settings outcome, from an immediate helper result or from the followed receipt. */
function settingsOutcome(r) {
    const op = r.operation;
    const message = op?.message || r.message || "";
    // An immediate conflict is a stale base revision unless it names another pending operation.
    const stale = r.result === "conflict" ? !/pending/i.test(message)
        : Boolean(op) && (op.outcome === "conflict" || /stale config|base revision/i.test(message));
    if (stale) {
        setText("settings-message", "settings changed elsewhere; reloaded, review and apply again");
        shownConfig = null; // rebuild the inputs from the newly saved values
        refresh();
        return;
    }
    const outcome = op ? (op.state === "final" ? op.outcome : op.state) : r.result;
    setText("settings-message", `${outcome}: ${message}`);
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
            finishTracking();
            if (op.action === "config")
                settingsOutcome({ operation: op });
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
        if (r.operation)
            renderOperation(r.operation);
        else {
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

function restart() {
    if (pollingOp)
        return;
    if (!adminSession()) {
        /* The helper, Cockpit and polkit refuse this server side as well; this only avoids waiting on a
         * superuser channel that a limited session can never open. */
        holdLocal = true;
        setBadge("op-state", "rejected", "bad");
        setText("op-message", LIMITED);
        return;
    }
    submitOperation("restart", ["act", "restart"]);
}

/* Only changed values of the fixed EDITABLE keys are sent, against the revision the inputs were filled from. */
function applySettings() {
    if (pollingOp)
        return;
    if (!adminSession()) {
        setText("settings-message", "rejected: " + LIMITED);
        return;
    }
    const cfg = shownConfig;
    if (!cfg || cfg.status !== "ok" || !cfg.revision) {
        setText("settings-message", "settings unavailable; nothing was sent");
        return;
    }
    const changes = [];
    for (const f of cfg.fields) {
        const input = settingsRows[f.key]?.input;
        if (!input || f.kind !== "editable" || !Object.prototype.hasOwnProperty.call(EDITABLE, f.key))
            continue;
        const value = String(input.value).trim();
        if (value === "" || !input.checkValidity()) {
            setText("settings-message", `invalid value for ${f.key}: allowed ${f.allowed}; nothing was sent`);
            return;
        }
        if (!sameValue(f.key, value, f.saved))
            changes.push(`${f.key}=${value}`);
    }
    if (!changes.length) {
        setText("settings-message", "no change");
        return;
    }
    const box = $("settings-restart-now");
    const restartNow = box.checked && !box.disabled;
    setText("settings-message", `submitting ${changes.join(" ")}${restartNow ? " with restart" : ""}`);
    submitOperation("config", ["config", "set", ...changes, "--base-revision", cfg.revision, ...(restartNow ? ["--restart"] : [])],
                    settingsOutcome);
}

document.addEventListener("DOMContentLoaded", () => {
    $("restart").addEventListener("click", restart);
    $("settings-apply").addEventListener("click", applySettings);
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
