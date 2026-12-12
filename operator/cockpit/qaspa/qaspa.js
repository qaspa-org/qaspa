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
    setText("op-action", op.action);
    const tone = { final: op.outcome === "succeeded" ? "good" : "bad", pending: "warn", uncertain: "bad" }[op.state];
    setBadge("op-state", op.state, tone);
    setText("op-outcome", op.outcome ?? "");
    setText("op-message", op.message);
    setText("op-times", `${op.requested_at} / ${op.updated_at}`);
}

function refreshJournal() {
    return helper(["journal", "--lines", "40"], "try").then(j => {
        $("journal").textContent = j.status === "ok" ? (j.lines.join("\n") || "(no entries)") : unavailableText(j);
    }, ex => {
        $("journal").textContent = "unavailable: " + (ex.message || ex.problem);
    });
}

function refresh() {
    const startedAt = performance.now();
    return helper(["status"], "try").then(s => {
        if (lastStatusRequestStartedAt !== null && startedAt < lastStatusRequestStartedAt)
            return;
        lastStatus = s;
        lastStatusRequestStartedAt = startedAt;
        $("load-error").hidden = true;
        setText("target-unit", s.target.unit);
        setText("target-profile", s.target.profile);
        renderService(s.service);
        renderChain(s.chain);
        renderDisk(s.disk);
        if (!pollingOp && !holdLocal)
            renderOperation(s.operation);
        renderFreshness();
        return refreshJournal();
    }, ex => {
        $("load-error").hidden = false;
        $("load-error").textContent = "Status unavailable: " + (ex.message || ex.problem);
        renderFreshness();
    });
}

function trackOperation(id) {
    sessionStorage.setItem(OP_KEY, id);
    pollingOp = id;
    $("restart").disabled = true;
}

function finishTracking() {
    pollingOp = null;
    sessionStorage.removeItem(OP_KEY);
    $("restart").disabled = false;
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
            refresh();
        }, ex => {
            if (pollingOp === id)
                unresolved("cannot read operation: " + (ex.message || ex.problem));
        });
    };
    return step();
}

function restart() {
    if (pollingOp)
        return;
    if (!adminSession()) {
        /* The helper, Cockpit and polkit refuse this server side as well; this only avoids waiting on a
         * superuser channel that a limited session can never open. */
        holdLocal = true;
        setBadge("op-state", "rejected", "bad");
        setText("op-message", "administrative access is required; this session has limited access");
        return;
    }
    const id = window.crypto.randomUUID();
    holdLocal = false;
    // Retain the ID before sending: the response channel can disappear after submission.
    trackOperation(id);
    setText("op-id", id);
    setText("op-action", "restart");
    setBadge("op-state", "submitting", "warn");
    setText("op-outcome", "");
    setText("op-message", "");
    helper(["act", "restart", "--op-id", id, "--detach"], "require").then(r => {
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
    }, ex => {
        // A disconnected channel is not proof that systemd did not receive the request.
        setBadge("op-state", "unknown", "bad");
        setText("op-message", "submission outcome unavailable: " + (ex.message || ex.problem));
        followOperation(id);
    });
}

document.addEventListener("DOMContentLoaded", () => {
    $("restart").addEventListener("click", restart);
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
