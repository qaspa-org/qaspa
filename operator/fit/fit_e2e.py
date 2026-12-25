#!/usr/bin/env python3
"""Installed fit receipt: real Cockpit login -> Qaspa page -> real node status -> restart ->
journal -> CLI recovery -> non-admin refusal. The browser only talks to Cockpit; the test
controller observes systemd and the helper independently through sudo."""

import argparse
import hashlib
import json
import os
import subprocess
import sys
import time
import urllib.request
import uuid
from datetime import datetime
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import TimeoutError as PlaywrightTimeout, expect, sync_playwright

HELPER = "/usr/local/bin/qaspa-operator"
UNIT = "qaspa-node.service"
FRAME = "cockpit1:localhost/qaspa"
NODE_ENV = "/etc/qaspa/node.env"
BRIDGE_UNIT = "qaspa-bridge.service"
BRIDGE_UNIT_FILE = Path("/etc/systemd/system") / BRIDGE_UNIT
BRIDGE_YAML = "/etc/qaspa/bridge.yaml"
BRIDGE_EFFECTIVE = "/run/qaspa-bridge/bridge.yaml"
BRIDGE_STATS = "http://127.0.0.1:3030/api/stats"
FIXTURE_MINER = "/opt/qaspa-fit/bin/miner-agent"
FIXTURE_WORKER = "fitworker"
NODE_GRPC = "grpc://127.0.0.1:16610"
BRIDGE_COINBASE_TAG = "RK-Stratum"  # the Bridge's coinbase tag; bridge.yaml has an empty coinbase_tag_suffix
FIXTURE_LABEL = ("network-valid fixture block through the node-template oracle: not an ordinary CPU share at ASIC "
                 "difficulty, not physical-device qualification, not a mature or spendable reward")
SETTING_KEYS = ("profile", "appdir", "rpc_listen", "borsh_listen", "p2p_listen", "outpeers", "maxinpeers", "ram_scale",
                "log_level")


class Fit:
    def __init__(self, args):
        self.args = args
        self.evidence = Path(args.evidence)
        self.evidence.mkdir(parents=True, exist_ok=True)
        self.host = urlparse(args.url).hostname
        self.receipt = {"url": args.url, "checks": [], "blocked_external_requests": [], "csp_violations": [],
                        "console_errors": []}
        self.shot = 0

    # -- controller-side observations (independent of the page) --------------------------
    def sh(self, *cmd, check=True):
        result = subprocess.run(cmd, capture_output=True, text=True, timeout=300)
        if check and result.returncode:
            raise AssertionError(f"{cmd} failed {result.returncode}: {result.stderr}")
        return result

    def helper(self, *args, root=True):
        cmd = (["sudo", "-n"] if root else []) + [HELPER, *args]
        result = self.sh(*cmd, check=False)
        return result.returncode, json.loads(result.stdout.strip().splitlines()[-1])

    def invocation(self):
        return self.sh("systemctl", "show", UNIT, "-p", "InvocationID", "--value").stdout.strip()

    def active(self):
        return self.sh("systemctl", "is-active", UNIT, check=False).stdout.strip()

    def config_view(self):
        """Unprivileged `config show`, the same view the page renders."""
        code, view = self.helper("config", "show", root=False)
        if code != 0 or view.get("schema") != "qaspa.operator.config-view.v1":
            raise AssertionError(f"config show failed {code}: {view}")
        return view

    @staticmethod
    def setting(view, key):
        rows = [f for f in view["fields"] if f["key"] == key]
        if len(rows) != 1:
            raise AssertionError(f"config view has {len(rows)} rows for {key}")
        return rows[0]

    def cmdline(self, flag):
        """Values of FLAG in the running unit's argv, read from /proc independently of the helper."""
        pid = self.sh("systemctl", "show", UNIT, "-p", "MainPID", "--value").stdout.strip()
        if pid in ("", "0"):
            return None
        argv = Path(f"/proc/{pid}/cmdline").read_bytes().split(b"\0")
        return [a.decode()[len(flag) + 1:] for a in argv if a.decode().startswith(flag + "=")]

    @staticmethod
    def node_env_sha():
        return hashlib.sha256(Path(NODE_ENV).read_bytes()).hexdigest()

    @staticmethod
    def shows_revision(text, revision):
        """The page may abbreviate the revision; it must be a prefix of at least 12 hex digits."""
        return text == revision or (len(text) >= 12 and revision.startswith(text))

    def check(self, name, ok, detail=None):
        self.receipt["checks"].append({"name": name, "pass": bool(ok), "detail": detail})
        print(("PASS " if ok else "FAIL ") + name + (f": {detail}" if detail is not None else ""), flush=True)
        if not ok:
            raise AssertionError(name)

    def screenshot(self, page, name):
        self.shot += 1
        page.screenshot(path=str(self.evidence / f"{self.shot:02d}-{name}.png"), full_page=True)

    # -- browser ----------------------------------------------------------------------------
    def new_context(self, browser, label):
        context = browser.new_context(ignore_https_errors=True, viewport={"width": 1400, "height": 1000})
        context.tracing.start(screenshots=True, snapshots=True, sources=False, title=label)

        def route(r):
            host = urlparse(r.request.url).hostname
            if host not in (self.host, None):
                self.receipt["blocked_external_requests"].append(r.request.url)
                return r.abort()
            return r.continue_()

        context.route("**/*", route)

        def console(msg):
            text = msg.text
            if "Content Security Policy" in text:
                self.receipt["csp_violations"].append(text)
            elif msg.type == "error":
                self.receipt["console_errors"].append(text)

        context.on("console", console)

        def response(resp):
            if resp.url.endswith("/qaspa/index.html"):
                self.receipt["page_csp"] = resp.headers.get("content-security-policy")
        context.on("response", response)
        return context

    def login(self, context, user, password):
        page = context.new_page()
        page.goto(self.args.url)
        page.fill("#login-user-input", user)
        page.fill("#login-password-input", password)
        page.click("#login-button")
        page.wait_for_selector("iframe", state="attached", timeout=60_000)  # the shell has loaded a page
        return page

    def ensure_admin(self, page, password):
        """Cockpit sessions start limited unless sudo admits the login password; elevate explicitly."""
        limited = page.get_by_role("button", name="Limited access")
        try:
            limited.wait_for(timeout=8_000)
        except PlaywrightTimeout:
            self.receipt["admin_access_path"] = "granted at login (password reused for sudo)"
            return
        limited.click()
        page.locator("input[type=password]").fill(password)
        page.get_by_role("button", name="Authenticate").click()
        expect(page.get_by_role("button", name="Administrative access")).to_be_visible(timeout=30_000)
        self.receipt["admin_access_path"] = "enabled via 'Limited access' -> sudo password"

    def open_qaspa(self, page):
        url = self.args.url.rstrip("/") + "/qaspa"
        try:
            page.goto(url, timeout=45_000)
        except PlaywrightTimeout as error:
            # Cockpit's shell sometimes never finishes loading one of its own scripts (base1/cockpit.js was left
            # pending in run 49147417078 while a detached restart ran). Reload once, as a user would; recorded.
            self.receipt.setdefault("navigation_retries", []).append({"url": url, "error": str(error).splitlines()[0]})
            print(f"RETRY navigation to {url} once after: {str(error).splitlines()[0]}", flush=True)
            page.goto(url, timeout=45_000)
        page.wait_for_selector(f'iframe[name="{FRAME}"]', timeout=60_000)
        frame = page.frame_locator(f'iframe[name="{FRAME}"]')
        expect(frame.locator('[data-qa="target-unit"]')).to_have_text(UNIT, timeout=60_000)
        return frame

    def text(self, frame, name):
        return frame.locator(f'[data-qa="{name}"]').inner_text().strip()

    def wait_text(self, frame, name, predicate, timeout=120, what=""):
        deadline = time.time() + timeout
        value = None
        while time.time() < deadline:
            value = self.text(frame, name)
            if predicate(value):
                return value
            time.sleep(1)
        raise AssertionError(f"{name} did not reach {what}: last {value!r}")

    def run(self):
        args = self.args
        with sync_playwright() as pw:
            browser = pw.chromium.launch()
            self.receipt["browser"] = f"chromium {browser.version}"
            context = self.new_context(browser, "admin")
            try:
                self.admin_flow(context)
            finally:
                context.tracing.stop(path=str(self.evidence / "trace-admin.zip"))
                context.close()
            context = self.new_context(browser, "viewer")
            try:
                self.viewer_flow(context)
            finally:
                context.tracing.stop(path=str(self.evidence / "trace-viewer.zip"))
                context.close()
            browser.close()
        self.check("no CSP violations on the Qaspa page", not self.receipt["csp_violations"], self.receipt["csp_violations"])
        self.check("no external (CDN) request was needed", not self.receipt["blocked_external_requests"],
                   self.receipt["blocked_external_requests"])

    def admin_flow(self, context):
        args = self.args
        page = self.login(context, args.admin_user, os.environ["FIT_ADMIN_PASSWORD"])
        self.check("real PAM login as the intended admin account", True, args.admin_user)
        self.ensure_admin(page, os.environ["FIT_ADMIN_PASSWORD"])
        frame = self.open_qaspa(page)
        access = self.wait_text(frame, "access", lambda v: v != "-", timeout=30, what="access")
        self.check("the admin session has administrative access on the page", access == "administrative", access)

        # Status on the page equals the node's real identity and the unit's real invocation.
        self.wait_text(frame, "chain-identity", lambda v: v.startswith("matches expected"), what="identity match")
        code, status = self.helper("status")
        chain = status["chain"]
        self.check("controller sees the node RPC with the expected identity", chain["status"] == "ok" and chain["identity"]["match"],
                   chain.get("identity"))
        self.check("page shows the real network and node version",
                   self.text(frame, "chain-network") == chain["identity"]["network_id"]
                   and self.text(frame, "chain-version") == chain["identity"]["server_version"],
                   [self.text(frame, "chain-network"), self.text(frame, "chain-version")])
        state = self.wait_text(frame, "chain-state", lambda v: v in ("synced (observed)", "syncing"), what="sync state")
        self.check("page shows sync state", True, state)
        daa1 = int(self.wait_text(frame, "chain-daa", lambda v: v.isdigit(), what="DAA"))
        self.check("page shows the unit's real invocation", self.text(frame, "service-invocation") == self.invocation(),
                   self.invocation())
        self.check("disk is a filesystem measurement", "bytes" in self.text(frame, "disk-available"), self.text(frame, "disk-available"))
        self.receipt["status_sample"] = status
        # Exercise the installed page's actual freshness renderer, independently of the
        # server/browser wall-clock offset. Restore the live state before returning.
        freshness = page.frame(name=FRAME).evaluate("""() => {
            const savedStatus = lastStatus;
            const savedStartedAt = lastStatusRequestStartedAt;
            try {
                const badges = [];
                for (const offset of [-3600000, 3600000]) {
                    lastStatus = { ...savedStatus, observed_at_ms: Date.now() + offset };
                    lastStatusRequestStartedAt = performance.now();
                    renderFreshness();
                    badges.push($("freshness").textContent);
                    lastStatusRequestStartedAt = performance.now() - savedStatus.stale_after_ms - 1000;
                    renderFreshness();
                    badges.push($("freshness").textContent);
                }
                return badges;
            } finally {
                lastStatus = savedStatus;
                lastStatusRequestStartedAt = savedStartedAt;
                renderFreshness();
            }
        }""")
        self.check("freshness uses elapsed request time, not server wall clock",
                   freshness == ["fresh", "stale", "fresh", "stale"], freshness)
        # A structured helper error after a valid status (review of ddad64ba, qaspa.js:315) must not replace the
        # last valid snapshot or its request time; the banner shows the error. Only the status read is replaced.
        structured = page.frame(name=FRAME).evaluate("""async () => {
            const realHelper = helper;
            const keep = { status: lastStatus, startedAt: lastStatusRequestStartedAt };
            helper = (args, privilege) => args[0] === "status"
                ? Promise.resolve({ schema: "qaspa.operator.result.v1", result: "invalid_config", message: "injected: operator.json unreadable" })
                : realHelper(args, privilege);
            try {
                await refresh();
                return { kept: lastStatus === keep.status && lastStatusRequestStartedAt === keep.startedAt,
                         banner: $("load-error").hidden ? null : $("load-error").textContent };
            } finally {
                helper = realHelper;
                await refresh();
            }
        }""")
        self.check("a structured helper error keeps the last valid snapshot and shows the error",
                   structured["kept"] and "invalid_config" in (structured["banner"] or ""), structured)
        self.wait_text(frame, "chain-identity", lambda v: v.startswith("matches expected"), timeout=30, what="status after the injected error")
        self.screenshot(page, "status")
        daa2 = int(self.wait_text(frame, "chain-daa", lambda v: v.isdigit() and int(v) > daa1, timeout=60, what="DAA advance"))
        self.check("DAA advances on the page", daa2 > daa1, [daa1, daa2])

        # Restart from the browser. Inject one missing receipt at the read boundary only;
        # the actual act and all subsequent receipts still go through the installed helper.
        before = self.invocation()
        page.frame(name=FRAME).evaluate("""() => {
            const realHelper = helper;
            let release;
            const gate = new Promise(resolve => { release = resolve; });
            const probe = { acts: 0, reads: 0, id: null, storedBeforeAct: null,
                            release, restore: () => { helper = realHelper; } };
            window.fitReceiptGap = probe;
            helper = (args, privilege) => {
                if (args[0] === "act") {
                    probe.acts++;
                    probe.id = args[3];
                    probe.storedBeforeAct = sessionStorage.getItem(OP_KEY);
                }
                if (args[0] === "op" && args[2] === probe.id) {
                    probe.reads++;
                    if (probe.reads === 1)
                        return Promise.resolve({ result: "unknown", message: "injected receipt publication gap" });
                    return gate.then(() => realHelper(args, privilege));
                }
                return realHelper(args, privilege);
            };
        }""")
        frame.locator('[data-qa="restart"]').click()
        self.wait_text(frame, "op-state", lambda v: v == "unknown", timeout=30, what="receipt gap")
        gap = page.frame(name=FRAME).evaluate("""() => ({
            id: fitReceiptGap.id, storedBeforeAct: fitReceiptGap.storedBeforeAct,
            stored: sessionStorage.getItem(OP_KEY), displayed: $("op-id").textContent,
            disabled: $("restart").disabled, acts: fitReceiptGap.acts
        })""")
        self.check("unpublished receipt retains the submitted ID and prevents a second action",
                   gap["id"] == gap["storedBeforeAct"] == gap["stored"] == gap["displayed"]
                   and gap["id"] is not None and gap["disabled"] and gap["acts"] == 1, gap)
        page.frame(name=FRAME).evaluate("() => fitReceiptGap.release()")
        self.wait_text(frame, "op-state", lambda v: v == "final", timeout=180, what="final")
        recovered = page.frame(name=FRAME).evaluate("""() => {
            const result = { acts: fitReceiptGap.acts, reads: fitReceiptGap.reads,
                             stored: sessionStorage.getItem(OP_KEY), disabled: $("restart").disabled };
            fitReceiptGap.restore();
            delete window.fitReceiptGap;
            return result;
        }""")
        self.check("receipt retry observes the real result without resubmission",
                   recovered["acts"] == 1 and recovered["reads"] >= 2
                   and recovered["stored"] is None and not recovered["disabled"], recovered)
        op_id = self.text(frame, "op-id")
        self.check("page shows a final succeeded restart", self.text(frame, "op-outcome") == "succeeded",
                   [op_id, self.text(frame, "op-message")])
        after = self.invocation()
        self.check("systemd started a new invocation", after and after != before and self.active() == "active", [before, after])
        code, op = self.helper("op", "--id", op_id)
        self.check("helper record for the page's operation ID is final/succeeded",
                   code == 0 and op["operation"]["state"] == "final" and op["operation"]["outcome"] == "succeeded", op)
        self.check("node RPC answered after the restart", op["operation"]["rpc_ready_after_ms"] is not None,
                   op["operation"]["rpc_ready_after_ms"])
        self.wait_text(frame, "service-invocation", lambda v: v == after, timeout=30, what="new invocation")
        journal = self.wait_text(frame, "journal", lambda v: "Started" in v or "kaspad" in v.lower(), timeout=30, what="journal")
        self.check("bounded journal tail shown", 0 < len(journal.splitlines()) <= 40, f"{len(journal.splitlines())} lines")
        self.receipt["browser_restart"] = op["operation"]
        self.screenshot(page, "restarted")

        # Close the tab mid-operation: the detached operation still completes exactly once.
        before = self.invocation()
        frame.locator('[data-qa="restart"]').click()
        self.wait_text(frame, "op-state", lambda v: v == "pending", timeout=30, what="pending")
        closed_ms = int(time.time() * 1000)
        page.close()
        page = context.new_page()
        page.goto(self.args.url.rstrip("/") + "/qaspa")
        frame = self.open_qaspa(page)
        code, latest = self.helper("op")
        lost_id = latest["operation"]["id"]
        self.check("operation survived the closed tab", lost_id != op_id and latest["operation"]["action"] == "restart", latest)
        code, final = self.helper("op", "--id", lost_id)
        while final["operation"]["state"] == "pending":
            time.sleep(1)
            code, final = self.helper("op", "--id", lost_id)
        finished_ms = int(datetime.fromisoformat(final["operation"]["updated_at"]).timestamp() * 1000)
        self.check("the tab closed while the operation was pending; it finished afterwards",
                   finished_ms > closed_ms and final["operation"]["outcome"] == "succeeded", {"closed_ms": closed_ms, "updated_at": final["operation"]["updated_at"]})
        self.wait_text(frame, "op-id", lambda v: v == lost_id, timeout=60, what="same op id after reconnect")
        self.wait_text(frame, "op-state", lambda v: v == "final", timeout=180, what="final after reconnect")
        code, op = self.helper("op", "--id", lost_id)
        self.check("reconnected page shows the original operation outcome",
                   op["operation"]["outcome"] == "succeeded" and self.invocation() != before, op["operation"]["message"])
        self.screenshot(page, "reconnected")

        # CLI recovery path: stop via the console, page reflects it, refusal of restart, start via console.
        code, stop = self.helper("act", "stop")
        self.check("CLI stop final/succeeded", code == 0 and stop["operation"]["outcome"] == "succeeded", stop["operation"]["message"])
        self.check("systemd reports the unit inactive", self.active() in ("inactive", "failed"), self.active())
        self.wait_text(frame, "service-state", lambda v: v == "stopped", timeout=30, what="stopped")
        self.wait_text(frame, "chain-state", lambda v: v == "unavailable", timeout=30, what="chain unavailable")
        self.wait_text(frame, "op-id", lambda v: v == stop["operation"]["id"], timeout=30, what="CLI op visible")
        self.screenshot(page, "stopped-by-cli")
        frame.locator('[data-qa="restart"]').click()
        self.wait_text(frame, "op-outcome", lambda v: v == "refused", timeout=60, what="restart refused while stopped")
        self.check("restart of a stopped unit is refused, unit stays stopped", self.active() in ("inactive", "failed"),
                   self.text(frame, "op-message"))
        code, start = self.helper("act", "start")
        self.check("CLI start final/succeeded with RPC ready",
                   code == 0 and start["operation"]["outcome"] == "succeeded" and start["operation"]["rpc_ready_after_ms"] is not None,
                   start["operation"]["message"])
        self.wait_text(frame, "service-state", lambda v: v == "running", timeout=30, what="running")
        self.wait_text(frame, "chain-identity", lambda v: v.startswith("matches expected"), timeout=60, what="identity after start")
        self.screenshot(page, "started-by-cli")

        self.doctor_page(page, frame, admin=True)
        self.page_lifecycle(page, frame)
        self.installation_section(frame)
        self.retained_update_render(page, frame)
        self.settings_journey(page, frame)
        self.bridge_journey(page, frame)
        page.close()

    def doctor_page(self, page, frame, admin):
        """Diagnose (doctor plan D3): the page shows the helper's doctor result, every check with its next action; an
        administrative session gets the same checks as the CLI under sudo, a limited one an incomplete verdict."""
        frame.locator('[data-qa="diagnose"]').click()
        verdict = self.wait_text(frame, "doctor-verdict", lambda v: v in ("ok", "warn", "fail", "incomplete"), timeout=60,
                                 what="a doctor verdict")
        rows = frame.locator('[data-qa="doctor-checks"] tr')
        shown = {}
        for i in range(rows.count()):
            cells = [c.strip() for c in rows.nth(i).locator("td").all_inner_texts()]
            shown[cells[0]] = cells
        quiet = lambda status: status.split(" ")[0] in ("ok", "info", "not_applicable")  # noqa: E731
        self.check("every check the page shows that is not ok carries its next action and document section",
                   shown and all(quiet(c[1]) or (c[3] and "RUNBOOK.md §" in c[3]) for c in shown.values()),
                   {k: c[1] for k, c in shown.items()})
        label = "admin" if admin else "viewer"
        self.receipt[f"doctor_page_{label}"] = {"verdict": verdict, "checks": {k: c[1] for k, c in shown.items()}}
        if admin:
            _, cli = self.helper("doctor", "--json")
            self.check("the page shows the same checks as sudo qaspa-operator doctor",
                       set(shown) == {c["id"] for c in cli["checks"]}, sorted(set(shown) ^ {c["id"] for c in cli["checks"]}))
        else:
            self.check("a limited session's diagnosis is incomplete and names the permission it lacks",
                       verdict == "incomplete" and shown.get("node.binary", ["", ""])[1] == "unavailable (permission)",
                       {"verdict": verdict, "node.binary": shown.get("node.binary")})
        self.screenshot(page, f"diagnose-{label}")

    def page_action(self, frame, verb):
        """Press the page's node VERB button once; wait for the page's receipt; return the helper's record for its ID."""
        previous = self.text(frame, "op-id")
        frame.locator(f'[data-qa="{verb}"]').click()
        op_id = self.wait_text(frame, "op-id", lambda v: v not in ("-", previous), timeout=30, what=f"{verb} operation ID")
        self.wait_text(frame, "op-state", lambda v: v in ("final", "uncertain"), timeout=240, what=f"{verb} receipt")
        code, op = self.helper("op", "--id", op_id)
        record = op["operation"]
        self.check(f"page {verb}: the helper record for the page's operation ID is the node {verb}",
                   record["id"] == op_id and record["action"] == verb and "service" not in (record.get("params") or {}),
                   [op_id, record["action"], record.get("params")])
        return code, record

    def page_lifecycle(self, page, frame):
        """Node Stop -> refused Restart -> Start -> Restart, each pressed on the installed page (review 4904932723)."""
        self.wait_text(frame, "service-state", lambda v: v == "running", timeout=60, what="running before the page lifecycle")
        first = self.invocation()
        code, op = self.page_action(frame, "stop")
        self.check("page Stop node: final/succeeded (exit 0) and systemd reports the unit inactive",
                   code == 0 and (op["state"], op["outcome"]) == ("final", "succeeded") and self.active() in ("inactive", "failed"),
                   [code, op["message"], self.active()])
        self.wait_text(frame, "service-state", lambda v: v == "stopped", timeout=30, what="stopped after the page Stop")
        self.check("the page shows the Stop outcome", self.text(frame, "op-outcome") == "succeeded"
                   and self.text(frame, "op-action") == "stop", [self.text(frame, "op-action"), self.text(frame, "op-outcome")])
        stopped = self.invocation()
        code, op = self.page_action(frame, "restart")
        self.check("page Restart of the stopped node: refused (exit 3), shown on the page; the unit stays stopped, same invocation",
                   code == 3 and (op["state"], op["outcome"]) == ("final", "refused")
                   and self.text(frame, "op-outcome") == "refused" and "not running" in self.text(frame, "op-message")
                   and self.active() in ("inactive", "failed") and self.invocation() == stopped,
                   [code, op["message"], self.text(frame, "op-message"), self.active(), stopped, self.invocation()])
        self.screenshot(page, "page-restart-refused")
        code, op = self.page_action(frame, "start")
        started = self.invocation()
        self.check("page Start node: final/succeeded with RPC ready; systemd active with a new invocation",
                   code == 0 and (op["state"], op["outcome"]) == ("final", "succeeded") and op["rpc_ready_after_ms"] is not None
                   and self.active() == "active" and started not in ("", first, stopped),
                   [code, op["message"], first, started])
        self.wait_text(frame, "service-invocation", lambda v: v == started, timeout=30, what="the page Start's invocation")
        code, op = self.page_action(frame, "restart")
        restarted = self.invocation()
        self.check("page Restart node: final/succeeded with RPC ready; systemd active with another new invocation",
                   code == 0 and (op["state"], op["outcome"]) == ("final", "succeeded") and op["rpc_ready_after_ms"] is not None
                   and self.active() == "active" and restarted not in ("", started),
                   [code, op["message"], started, restarted])
        self.wait_text(frame, "service-invocation", lambda v: v == restarted, timeout=30, what="the page Restart's invocation")
        self.wait_text(frame, "chain-identity", lambda v: v.startswith("matches expected"), timeout=60, what="identity after the page lifecycle")
        self.receipt["page_lifecycle"] = {"before": first, "stopped": stopped, "started": started, "restarted": restarted}
        self.screenshot(page, "page-lifecycle")

    def retained_update_render(self, page, frame):
        """The installed page's renderer shows a retained update transition from status.install.update (stage, target,
        error, CLI recovery), and a later unrelated operation does not displace it. Rendered from an injected status
        record; a real retained stage on the page is not produced in this job (README §5, RUNBOOK §5)."""
        shown = page.frame(name=FRAME).evaluate("""() => {
            const inst = { ...lastStatus.install, stage: "final",
                           update: { to: "b".repeat(40), stage: "restoring", error: "injected: A is not verified" },
                           running: { status: "ok", path: "/opt/qaspa/node-bin/" + "b".repeat(40) + "/kaspad",
                                      node_bin: "/opt/qaspa/node-bin/" + "b".repeat(40), commit: "b".repeat(40),
                                      verified: true, matches_record: false } };
            renderInstall(inst);
            renderOperation({ id: "later-unrelated", action: "restart", state: "final", outcome: "succeeded",
                              message: "a later restart", requested_at: "-", updated_at: "-" });
            const read = n => $(n).textContent;
            const result = { update: read("install-update"), recovery: read("install-recovery"), running: read("install-running"),
                             op: read("op-id") };
            renderInstall(lastStatus.install);
            renderOperation(lastStatus.operation);
            return result;
        }""")
        b = "b" * 40
        self.check("page renders a retained update stage, target and error with the CLI recovery, after a later operation",
                   shown["update"].startswith(f"restoring: update to {b}") and "injected: A is not verified" in shown["update"]
                   and f"--expect-commit {b}" in shown["recovery"] and "Retry restoring" in shown["recovery"]
                   and "NOT the recorded artifact" in shown["running"] and shown["op"] == "later-unrelated", shown)

    def installation_section(self, frame):
        code, status = self.helper("status", root=False)
        install = status.get("install") or {}
        self.receipt["install_status"] = install
        self.check("helper reports the install record", code == 0 and install.get("status") == "ok", install)
        commit = install["artifact"]["commit"]
        shown = self.wait_text(frame, "install-commit", lambda v: v == commit, timeout=60, what="installed commit")
        self.receipt["install_page"] = {n: self.text(frame, n) for n in
                                        ("install-commit", "install-seal", "install-node-bin", "install-stage", "install-previous")}
        if self.args.expect_commit:
            self.check("Installation section shows the installed commit equal to the controller's expected commit",
                       shown == commit == self.args.expect_commit, [shown, commit, self.args.expect_commit])
        else:
            self.receipt["install_commit_expectation"] = "not checked: no --expect-commit given"
        self.check("Installation section shows the installed node-bin",
                   self.text(frame, "install-node-bin") == install["artifact"]["node_bin"], self.receipt["install_page"])
        running = self.wait_text(frame, "install-running", lambda v: v.endswith("(sealed; the recorded artifact)"), timeout=60,
                                 what="the observed running node binary")
        pid = self.sh("systemctl", "show", UNIT, "-p", "MainPID", "--value").stdout.strip()
        exe = self.sh("sudo", "-n", "readlink", f"/proc/{pid}/exe").stdout.strip()
        self.check("Installation section shows the observed running kaspad (= /proc exe) as the recorded artifact; no update transition",
                   running.startswith(exe + " ") and exe == install["artifact"]["node_bin"] + "/kaspad"
                   and self.text(frame, "install-update") == "none" and self.text(frame, "install-recovery") == "none needed",
                   [running, exe, self.text(frame, "install-update")])

    def settings_journey(self, page, frame):
        """Settings table equals `config show`; outpeers 11 with restart now, then back to 8, each observed independently."""
        view = self.config_view()
        self.check("config view has the 9 settings in table order", [f["key"] for f in view["fields"]] == list(SETTING_KEYS),
                   [f["key"] for f in view["fields"]])
        self.wait_text(frame, "settings-revision", lambda v: self.shows_revision(v, view["revision"]), timeout=60,
                       what="current revision")
        self.wait_text(frame, "setting-outpeers-saved", lambda v: v == self.setting(view, "outpeers")["saved"], timeout=60,
                       what="outpeers row")
        table = {k: [self.text(frame, f"setting-{k}-saved"), self.text(frame, f"setting-{k}-effective")] for k in SETTING_KEYS}
        expected = {k: [str(self.setting(view, k)["saved"]), str(self.setting(view, k)["effective"])] for k in SETTING_KEYS}
        self.receipt["settings_table"] = {"page": table, "helper": expected,
                                          "effective_status": self.text(frame, "settings-effective-status"),
                                          "restart_required": self.text(frame, "settings-restart-required")}
        self.check("page settings table equals the helper's saved and effective values", table == expected, table)
        self.check("effective values are observed and no restart is pending",
                   view["effective"]["status"] == "ok" and view["restart_required"] is False
                   and self.text(frame, "settings-effective-status") == "ok", self.receipt["settings_table"])
        self.screenshot(page, "settings")
        self.apply_outpeers(page, frame, "11")
        self.apply_outpeers(page, frame, "8")

    def apply_outpeers(self, page, frame, value):
        view = self.config_view()
        rev0, before = view["revision"], self.invocation()
        self.wait_text(frame, "settings-revision", lambda v: self.shows_revision(v, rev0), timeout=60, what="current revision")
        previous_op = self.text(frame, "op-id")
        frame.locator('[data-qa="setting-outpeers-input"]').fill(value)
        frame.locator('[data-qa="settings-restart-now"]').check()
        frame.locator('[data-qa="settings-apply"]').click()
        op_id = self.wait_text(frame, "op-id", lambda v: v not in ("", "-", previous_op), timeout=60, what="new operation id")
        self.wait_text(frame, "op-state", lambda v: v == "final", timeout=240, what="final")
        self.check(f"page shows the outpeers={value} settings operation final/succeeded",
                   self.text(frame, "op-outcome") == "succeeded", [op_id, self.text(frame, "op-message"),
                                                                  self.text(frame, "settings-message")])
        code, record = self.helper("op", "--id", op_id)
        op = record.get("operation") or {}
        params = op.get("params") or {}
        self.check(f"helper record: config outpeers={value} with restart, against the shown revision, final/succeeded",
                   code == 0 and op.get("action") == "config" and op.get("state") == "final" and op.get("outcome") == "succeeded"
                   and str((params.get("set") or {}).get("outpeers")) == value and params.get("restart") is True
                   and params.get("base_revision") == rev0, op)
        after = self.invocation()
        view = self.config_view()
        row = self.setting(view, "outpeers")
        self.check(f"config show: outpeers saved = effective = {value}, new revision, no restart pending",
                   view["status"] == "ok" and view["revision"] != rev0 and view["revision"] == self.node_env_sha()
                   and str(row["saved"]) == value and str(row["effective"]) == value and view["restart_required"] is False
                   and view["effective"]["status"] == "ok" and view["effective"].get("invocation_id") == after, view)
        argv = self.cmdline("--outpeers")
        self.check(f"/proc cmdline of the running node has exactly --outpeers={value}", argv == [value], argv)
        self.check("the settings restart started a new unit invocation", after and after != before and self.active() == "active",
                   [before, after])
        self.wait_text(frame, "settings-revision", lambda v: self.shows_revision(v, view["revision"]), timeout=60,
                       what="new revision")
        self.wait_text(frame, "setting-outpeers-effective", lambda v: v == value, timeout=60, what=f"effective {value}")
        self.wait_text(frame, "chain-identity", lambda v: v.startswith("matches expected"), timeout=120,
                       what="identity after settings restart")
        self.receipt.setdefault("settings_operations", []).append(op)
        self.screenshot(page, f"settings-outpeers-{value}")

    # -- Bridge (node + Bridge role) ------------------------------------------------------------
    def b_inv(self):
        return self.sh("systemctl", "show", BRIDGE_UNIT, "-p", "InvocationID", "--value").stdout.strip()

    def b_active(self):
        return self.sh("systemctl", "is-active", BRIDGE_UNIT, check=False).stdout.strip()

    @staticmethod
    def bridge_stats():
        """The Bridge's own /api/stats, read by the controller on the host's loopback, independently of the page."""
        try:
            with urllib.request.urlopen(BRIDGE_STATS, timeout=3) as r:
                return json.load(r)
        except Exception:  # unavailable is a value here, never zero
            return None

    def bridge_view(self):
        code, view = self.helper("config", "show", "--service", "bridge", root=False)
        if code != 0 or view.get("service") != "bridge":
            raise AssertionError(f"config show --service bridge failed {code}: {view}")
        return view

    def page_op(self, frame, button, timeout=240):
        """Click a page action and follow it to its final receipt; returns the helper's record for that ID."""
        previous = self.text(frame, "op-id")
        frame.locator(f'[data-qa="{button}"]').click()
        op_id = self.wait_text(frame, "op-id", lambda v: v not in ("", "-", previous), timeout=60, what=f"{button} operation id")
        self.wait_text(frame, "op-state", lambda v: v in ("final", "uncertain"), timeout=timeout, what=f"{button} final")
        code, record = self.helper("op", "--id", op_id)
        return record.get("operation") or {}

    def wait_stats(self, predicate, timeout, what):
        deadline, stats = time.time() + timeout, None
        while time.time() < deadline:
            stats = self.bridge_stats()
            if stats is not None and predicate(stats):
                return stats
            time.sleep(2)
        raise AssertionError(f"Bridge /api/stats did not reach {what}: last {stats}")

    def worker(self, stats, payout):
        rows = [w for w in (stats or {}).get("workers", []) if w.get("wallet") == payout]
        return rows[0] if rows else None

    def miner_journal(self, unit):
        return self.sh("sudo", "-n", "journalctl", "-u", unit, "--no-pager", "-o", "cat", check=False).stdout

    def miner_events(self, unit):
        """The Bridge-mode client's own evidence lines ({"bridge_event": ...}) from its journal."""
        events = []
        for line in self.miner_journal(unit).splitlines():
            if line.startswith('{"'):
                try:
                    record = json.loads(line)
                except ValueError:
                    continue
                if isinstance(record, dict) and "bridge_event" in record:
                    events.append(record)
        return events

    def bridge_proof(self, frame, unit, payout, after_session, timeout=300):
        """One accepted, network-valid submission in a session after AFTER_SESSION, correlated end to end: the oracle
        matched the job, the submit and the Bridge's response carry the same request ID, job and nonce, the node has the
        block, the Bridge's /api/stats lists it for the named worker, and the page's counters equal the API's."""
        identity = f"{payout}.{FIXTURE_WORKER}"
        deadline, found, events = time.time() + timeout, None, []
        while time.time() < deadline and found is None:
            events = self.miner_events(unit)
            # Only a block the running Bridge itself lists counts, so a session of a previous Bridge process cannot.
            listed = {b.get("hash") for b in (self.bridge_stats() or {}).get("blocks", [])}
            kind = lambda name: [e for e in events if e["bridge_event"] == name and e["session"] > after_session]
            submits = {(e["session"], e["request_id"]): e for e in kind("submit")}
            for r in kind("response"):
                s = submits.get((r["session"], r["request_id"]))
                if not (r["accepted"] and r["network_valid"] and s and r["block_hash"] in listed):
                    continue
                node = [n for n in kind("node_block") if n["session"] == r["session"] and n["block_hash"] == r["block_hash"]]
                if node:
                    found = (s, r, node[0])
                    break
            if found is None:
                time.sleep(3)
        if found is None:
            tail = [e for e in events if e["session"] > after_session][-12:]
            raise AssertionError(f"no accepted network-valid Bridge submission after session {after_session}: {tail}")
        s, r, node = found
        session = s["session"]
        auth = [e for e in events if e["bridge_event"] == "authorized" and e["session"] == session]
        jobs = [e for e in events if e["bridge_event"] == "job" and e["session"] == session and e["job_id"] == s["job_id"]]
        prefix = [e for e in events if e["bridge_event"] == "extranonce" and e["session"] == session]
        self.check(f"session {session}: authorized as <payout>.<worker> with the client's own identity; the oracle "
                   "reproduced the Bridge job's pre-PoW hash",
                   len(auth) == 1 and auth[0]["identity"] == identity and auth[0]["client"].startswith("miner-agent/")
                   and jobs and jobs[-1]["oracle_match"] is True, [auth, jobs[-1:]])
        self.check(f"session {session}: submit and Bridge response correlated by request id {s['request_id']} "
                   "(same job, nonce and block hash); the submitted nonce carries the session nonce prefix",
                   r["job_id"] == s["job_id"] and r["nonce"] == s["nonce"] and r["block_hash"] == s["block_hash"]
                   and r["reason"] is None and s["nonce_prefix"] == (prefix[-1]["nonce_prefix"] if prefix else "")
                   and s["nonce"].startswith(s["nonce_prefix"]) and s["nonce"].endswith(s["submitted_nonce"]), [s, r])
        self.check(f"session {session}: the node has the accepted block {r['block_hash']}",
                   node["node_has_block"] is True, node)
        stats = self.wait_stats(lambda st: any(b.get("hash") == r["block_hash"] for b in st.get("blocks", [])), 60,
                                f"block {r['block_hash']} in the Bridge's own stats")
        block = [b for b in stats["blocks"] if b.get("hash") == r["block_hash"]][0]
        w = self.worker(stats, payout)
        self.check("the Bridge's /api/stats lists the block for the named worker and payout; the worker has accepted "
                   "shares and blocks",
                   block.get("worker") == FIXTURE_WORKER and block.get("wallet") == payout and w is not None
                   and w.get("worker") == FIXTURE_WORKER and w.get("shares", 0) > 0 and w.get("blocks", 0) > 0
                   and stats.get("totalShares", 0) > 0 and stats.get("totalBlocks", 0) > 0, [block, w])
        agreed = None
        end = time.time() + 90
        while time.time() < end and agreed is None:
            first = self.bridge_stats() or {}
            shown = (self.text(frame, "bridge-total-shares"), self.text(frame, "bridge-total-blocks"))
            second = self.bridge_stats() or {}
            pair = (first.get("totalShares"), first.get("totalBlocks"))
            if pair == (second.get("totalShares"), second.get("totalBlocks")) and shown == tuple(str(v) for v in pair):
                agreed = {"api": pair, "page": shown}
            else:
                time.sleep(1)
        self.check("page accepted shares and blocks equal the Bridge's /api/stats totalShares and totalBlocks",
                   agreed is not None and agreed["api"][0] > 0 and agreed["api"][1] > 0, agreed)
        return {"result": "PASS", "label": FIXTURE_LABEL, "block_hash": r["block_hash"], "authorized": auth[0],
                "job": jobs[-1], "submit": s, "response": r, "node": node, "bridge_block": block, "worker": w,
                "counters": agreed}

    def bridge_journey(self, page, frame):
        """Bridge started from the browser, the Bridge-mode software miner connected through the Stratum TCP listener with
        an accepted network-valid fixture block, Bridge state on the page from its own /api/stats, a settings change
        applied with restart, then a browser restart and the same proof in a new client session."""
        payout = self.args.payout
        self.wait_text(frame, "bridge-state", lambda v: v == "not set up", timeout=60, what="Bridge not set up")
        self.check("before setup: the page shows the Bridge as not set up; no Bridge unit on the host",
                   not BRIDGE_UNIT_FILE.exists() and self.b_active() != "active", self.text(frame, "bridge-ownership"))
        self.screenshot(page, "bridge-not-set-up")

        op = self.page_op(frame, "bridge-setup")
        instance = json.loads(self.sh("sudo", "-n", "cat", "/var/lib/qaspa-operator/instance.json").stdout)
        unit_text = BRIDGE_UNIT_FILE.read_text() if BRIDGE_UNIT_FILE.exists() else ""
        enabled = self.sh("systemctl", "is-enabled", BRIDGE_UNIT, check=False).stdout.strip()
        self.check("browser Bridge setup: final/succeeded; the unit carries this installation's marker, is enabled at boot "
                   "and is not started",
                   op.get("action") == "bridge_setup" and op.get("outcome") == "succeeded"
                   and f"# qaspa-operator: owned instance {instance['id']}" in unit_text.splitlines()
                   and enabled == "enabled" and self.b_active() != "active", [op.get("message"), enabled])
        view = self.bridge_view()
        saved = {f["key"]: f["saved"] for f in view["fields"]}
        self.check("bridge.yaml is the canonical default; config show revision = file SHA-256",
                   view["status"] == "ok" and view["revision"] == hashlib.sha256(Path(BRIDGE_YAML).read_bytes()).hexdigest()
                   and saved["stratum_listen"] == "127.0.0.1:5555" and saved["min_share_diff"] == "4096"
                   and saved["dashboard_listen"] == "127.0.0.1:3030", saved)
        self.receipt["bridge_setup"] = op

        before = self.b_inv()
        op = self.page_op(frame, "bridge-start")
        after = self.b_inv()
        self.check("browser Bridge start: final/succeeded, new invocation, Bridge /api/stats answered (node identity verified)",
                   op.get("outcome") == "succeeded" and op.get("rpc_ready_after_ms") is not None and after and after != before
                   and self.b_active() == "active", op.get("message"))
        stats = self.wait_stats(lambda s: isinstance(s.get("workers"), list), 60, "a stats DTO")
        self.wait_text(frame, "bridge-state", lambda v: v == "running", timeout=60, what="Bridge running")
        self.wait_text(frame, "bridge-stats-observed", lambda v: "/api/stats" in v, timeout=60, what="stats observed")
        self.check("page shows the Bridge's own /api/stats (source named), not the software miner's /stats",
                   "http://127.0.0.1:3030/api/stats" in self.text(frame, "bridge-stats-observed"), self.text(frame, "bridge-stats-observed"))
        listening = self.wait_text(frame, "bridge-listening", lambda v: v == "listening", timeout=180, what="Stratum listener")
        self.check("the Stratum listener is open (Bridge saw the node synced)", listening == "listening", listening)
        self.screenshot(page, "bridge-running")
        self.receipt["bridge_start"] = op
        self.receipt["bridge_stats_initial"] = stats

        # The software miner (testnet/miner_agent) in its Bridge mode over a real Stratum TCP connection to the installed
        # Bridge: it authorizes as "<payout>.<worker>", takes the extranonce from mining.set_extranonce, parses the
        # generic notify losslessly and counts a submission only by the Bridge's response to its request ID. Fixture
        # only: the node-template oracle (same payout and coinbase tag) must reproduce the job's pre-PoW hash, so this
        # CPU also searches the consensus target and can produce a network-valid block through the Bridge.
        miner_unit = f"qaspa-fit-bridge-miner-{uuid.uuid4().hex[:12]}.service"
        self.receipt["fixture_bridge_miner_unit"] = miner_unit
        self.sh("sudo", "-n", "systemd-run", f"--unit={miner_unit}", "--collect", "-p", "DynamicUser=yes",
                "--description=Qaspa fit fixture Bridge-mode miner with a node-template oracle (test fixture, not part of the product)",
                FIXTURE_MINER, "--mining-mode", "bridge", "--stratum-url", "127.0.0.1:5555", "--payout-address", payout,
                "--stratum-worker", FIXTURE_WORKER, "--bridge-node-oracle", NODE_GRPC, "--extra-data", BRIDGE_COINBASE_TAG,
                "--target-bps", "0.1", "--threads", "1", "--stats-host", "127.0.0.1", "--stats-port", "19191")
        try:
            stats = self.wait_stats(lambda s: self.worker(s, payout) is not None, 120, "an authorized fixture worker")
            w = self.worker(stats, payout)
            self.check("the Bridge-mode software miner connected over Stratum TCP and authorized as <payout>.<worker>; "
                       "Bridge reports the worker",
                       w is not None and w["wallet"] == payout and w.get("worker") == FIXTURE_WORKER, w)
            self.wait_text(frame, "bridge-workers", lambda v: payout in v, timeout=60, what="worker row with the payout")
            shown = page.frame(name=FRAME).evaluate("""(payout) => {
                const cells = [...document.querySelectorAll('[data-qa="bridge-worker-wallet"]')];
                const c = cells.find(e => e.textContent === payout);
                if (!c) return null;
                const style = getComputedStyle(c);
                return { text: c.textContent, length: c.textContent.length, overflow: style.textOverflow,
                         clipped: c.scrollWidth > c.clientWidth + 1 };
            }""", payout)
            self.check("the page shows the payout address in full: not truncated, no ellipsis, not clipped",
                       shown is not None and shown["text"] == payout and shown["length"] == len(payout)
                       and shown["overflow"] != "ellipsis" and not shown["clipped"], shown)
            label = frame.locator('[data-qa="bridge-section"]').inner_text()
            self.check("accepted shares are labelled as share accounting, not received or spendable reward",
                       "not a received or spendable reward" in label and "share accounting, not reward" in label, None)
            proof = self.bridge_proof(frame, miner_unit, payout, after_session=0)
            self.receipt["software_mining_bridge"] = proof
            self.receipt["ordinary_cpu_share_at_bridge_difficulty"] = (
                "NOT RUN: a CPU share at the Bridge's difficulty (target (2^224-1)/4096) is not expected in this window; "
                "the positive proof is the network-valid fixture block above")
            (self.evidence / "fixture-bridge-miner-journal.txt").write_text(self.miner_journal(miner_unit))
            self.screenshot(page, "bridge-worker")

            # A Bridge settings change from the browser, applied with restart, observed in the running copy.
            view = self.bridge_view()
            rev0, inv0 = view["revision"], self.b_inv()
            self.wait_text(frame, "bridge-settings-revision", lambda v: self.shows_revision(v, rev0), timeout=60, what="revision")
            frame.locator('[data-qa="bridge-setting-min_share_diff-input"]').fill("2048")
            frame.locator('[data-qa="bridge-settings-restart-now"]').check()
            op = self.page_op(frame, "bridge-settings-apply")
            params = op.get("params") or {}
            view = self.bridge_view()
            row = {f["key"]: f for f in view["fields"]}["min_share_diff"]
            running_copy = self.sh("cat", BRIDGE_EFFECTIVE, check=False).stdout
            inv1 = self.b_inv()
            self.check("browser Bridge settings min_share_diff=2048 with restart: final/succeeded; saved = effective = 2048, "
                       "new revision, no restart pending, new invocation, the running copy has it",
                       op.get("outcome") == "succeeded" and params.get("service") == "bridge"
                       and (params.get("set") or {}).get("min_share_diff") == "2048" and params.get("base_revision") == rev0
                       and view["revision"] != rev0 and view["revision"] == hashlib.sha256(Path(BRIDGE_YAML).read_bytes()).hexdigest()
                       and row["saved"] == row["effective"] == "2048" and view["restart_required"] is False
                       and "    min_share_diff: 2048\n" in running_copy and inv1 and inv1 != inv0,
                       [op.get("message"), row, view["restart_required"]])
            self.wait_text(frame, "bridge-setting-min_share_diff-effective", lambda v: v == "2048", timeout=60, what="effective 2048")
            self.receipt["bridge_settings_operation"] = op
            self.screenshot(page, "bridge-settings-2048")

            # Restart from the browser: a new invocation, and the miner reconnects to the restarted Bridge.
            before = max(e["session"] for e in self.miner_events(miner_unit))
            inv0 = self.b_inv()
            op = self.page_op(frame, "bridge-restart")
            inv1 = self.b_inv()
            self.check("browser Bridge restart: final/succeeded, new invocation, /api/stats answered",
                       op.get("outcome") == "succeeded" and op.get("rpc_ready_after_ms") is not None and inv1 and inv1 != inv0,
                       op.get("message"))
            stats = self.wait_stats(lambda s: self.worker(s, payout) is not None, 120, "the worker after the restart")
            self.check("after the restart the software miner is authorized again with the full payout",
                       self.worker(stats, payout)["wallet"] == payout, self.worker(stats, payout))
            restarted = self.bridge_proof(frame, miner_unit, payout, after_session=before)
            self.check("after the Bridge restart a new client session (none of the pre-restart ones) has its own "
                       "accepted, node-confirmed submission listed by the restarted Bridge",
                       restarted["submit"]["session"] > before and restarted["block_hash"] != proof["block_hash"],
                       [before, restarted["submit"]["session"]])
            self.receipt["software_mining_bridge_after_restart"] = restarted
            self.receipt["bridge_restart"] = op
            self.receipt["bridge_stats_final"] = self.bridge_stats()
            self.screenshot(page, "bridge-restarted")
        finally:
            stop = self.sh("sudo", "-n", "systemctl", "stop", miner_unit, check=False)
            (self.evidence / "fixture-bridge-miner-journal.txt").write_text(self.miner_journal(miner_unit))
            # The transient miner is not in the run manifest: it must be confirmed stopped here (review 6323590102).
            state = self.sh("systemctl", "is-active", miner_unit, check=False).stdout.strip()
            stopped = stop.returncode == 0 and state in ("inactive", "failed", "unknown")
            self.receipt["fixture_miner_stopped"] = {"stopped": stopped, "exit": stop.returncode, "state": state}
            if sys.exc_info()[0] is None:  # never mask the journey's own failure
                self.check("the fixture software miner is stopped after the Bridge journey", stopped,
                           [stop.returncode, stop.stderr, state])

    @staticmethod
    def denied(probe):
        """A settled rejection: the spawn failed with a problem or a non-zero exit, and did not merely time out."""
        return (not probe["ok"] and not probe.get("timed_out")
                and (probe.get("problem") is not None or probe.get("exit") not in (None, 0)))

    def viewer_flow(self, context):
        args = self.args
        page = self.login(context, args.viewer_user, os.environ["FIT_VIEWER_PASSWORD"])
        self.check("real PAM login as a non-admin account", True, args.viewer_user)
        frame = self.open_qaspa(page)
        self.wait_text(frame, "chain-identity", lambda v: v.startswith("matches expected"), what="viewer status")
        before = self.invocation()
        self.receipt["viewer_page_access"] = self.wait_text(frame, "access", lambda v: v != "-", timeout=30, what="access")
        self.check("the viewer session reports limited access", self.receipt["viewer_page_access"].startswith("limited"),
                   self.receipt["viewer_page_access"])
        frame.locator('[data-qa="restart"]').click()
        self.wait_text(frame, "op-state", lambda v: v == "rejected", timeout=30, what="rejection")
        self.check("non-admin restart from the page is rejected", self.invocation() == before, self.text(frame, "op-message"))
        self.screenshot(page, "viewer-rejected")
        # Bypass the page: call the host channel directly as the non-admin session.
        cockpit_frame = page.frame(name=FRAME)
        probe = cockpit_frame.evaluate("""async ([helper, id]) => {
            const run = (argv, opts) => new Promise(resolve => {
                let out = "";
                window.setTimeout(() => resolve({ ok: false, out, problem: "no result within 20s", exit: null, timed_out: true }),
                                  20000);
                const p = cockpit.spawn(argv, Object.assign({ err: "message" }, opts));
                p.stream(d => { out += d });
                p.then(() => resolve({ ok: true, out }), ex => resolve({ ok: false, out, problem: ex.problem || null,
                                                                         exit: ex.exit_status ?? null, message: ex.message }));
            });
            return {
                helper_plain: await run([helper, "act", "restart", "--op-id", id], {}),
                helper_superuser: await run([helper, "act", "restart", "--op-id", id], { superuser: "require" }),
                systemctl_plain: await run(["systemctl", "--no-ask-password", "restart", "qaspa-node.service"], {}),
                bridge_plain: await run([helper, "act", "stop", "--service", "bridge", "--op-id", id + "-b"], {}),
            };
        }""", [HELPER, str(uuid.uuid4())])
        self.receipt["viewer_direct_channel_probe"] = probe
        self.check("helper refuses the non-admin caller server side",
                   not probe["helper_plain"]["ok"] and probe["helper_plain"]["exit"] == 3 and '"refused"' in probe["helper_plain"]["out"],
                   probe["helper_plain"])
        # A probe that timed out is not a denial (review 4907401973): each path must have settled with a rejection.
        self.check("Cockpit denies superuser to the non-admin session (a settled rejection, not a timeout)",
                   self.denied(probe["helper_superuser"]), probe["helper_superuser"])
        self.check("systemd/polkit denies the non-admin unit restart (a settled rejection, not a timeout)",
                   self.denied(probe["systemctl_plain"]), probe["systemctl_plain"])
        self.check("helper refuses a Bridge action from the non-admin caller server side; the Bridge keeps running",
                   not probe["bridge_plain"]["ok"] and probe["bridge_plain"]["exit"] == 3 and self.b_active() == "active",
                   probe["bridge_plain"])
        self.check("unit untouched by the non-admin attempts", self.invocation() == before and self.active() == "active", before)
        self.viewer_settings(page, frame)
        self.doctor_page(page, frame, admin=False)
        page.close()

    def viewer_settings(self, page, frame):
        """A limited session cannot change settings: the page or the helper refuses; the saved config is unchanged."""
        view = self.config_view()
        rev0, env0, before = view["revision"], self.node_env_sha(), self.invocation()
        saved0 = str(self.setting(view, "outpeers")["saved"])
        self.wait_text(frame, "settings-revision", lambda v: self.shows_revision(v, rev0), timeout=60, what="viewer revision")
        apply = frame.locator('[data-qa="settings-apply"]')
        field = frame.locator('[data-qa="setting-outpeers-input"]')
        if apply.is_disabled() or field.is_disabled():
            refusal = "page: Apply or the input is disabled for the limited session"
        else:
            field.fill("12")
            apply.click()
            message = self.wait_text(frame, "settings-message",
                                     lambda v: any(w in v.lower() for w in ("reject", "refus", "administrative", "denied")),
                                     timeout=30, what="settings refusal")
            refusal = f"page message: {message}"
        self.receipt["viewer_settings_refusal"] = refusal
        cockpit_frame = page.frame(name=FRAME)
        probe = cockpit_frame.evaluate("""async ([helper, rev]) => {
            const run = (argv, opts) => new Promise(resolve => {
                let out = "";
                window.setTimeout(() => resolve({ ok: false, out, problem: "no result within 20s", exit: null }), 20000);
                const p = cockpit.spawn(argv, Object.assign({ err: "message" }, opts));
                p.stream(d => { out += d });
                p.then(() => resolve({ ok: true, out }), ex => resolve({ ok: false, out, problem: ex.problem || null,
                                                                         exit: ex.exit_status ?? null, message: ex.message }));
            });
            return { config_plain: await run([helper, "config", "set", "outpeers=12", "--base-revision", rev], {}) };
        }""", [HELPER, rev0])
        self.receipt["viewer_settings_probe"] = probe
        self.check("helper refuses a settings change from the non-admin caller server side",
                   not probe["config_plain"]["ok"] and probe["config_plain"]["exit"] == 3 and '"refused"' in probe["config_plain"]["out"],
                   probe["config_plain"])
        view = self.config_view()
        self.check("viewer settings attempts changed nothing (revision, node.env bytes, saved outpeers, unit)",
                   view["revision"] == rev0 and self.node_env_sha() == env0 and str(self.setting(view, "outpeers")["saved"]) == saved0
                   and self.invocation() == before and self.active() == "active", {"refusal": refusal, "revision": view["revision"]})
        self.screenshot(page, "viewer-settings-rejected")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--url", required=True)
    parser.add_argument("--admin-user", required=True)
    parser.add_argument("--viewer-user", required=True)
    parser.add_argument("--evidence", required=True)
    parser.add_argument("--expect-commit", help="installed artifact commit the Installation section must show")
    parser.add_argument("--payout", required=True, help="full public payout address the fixture Bridge-mode miner authorizes with")
    args = parser.parse_args()
    fit = Fit(args)
    try:
        fit.run()
        fit.receipt["result"] = "PASS"
    except Exception as error:  # the receipt records the failure before exiting non-zero
        fit.receipt["result"] = f"FAIL: {error}"
        raise
    finally:
        (fit.evidence / "fit-receipt.json").write_text(json.dumps(fit.receipt, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
