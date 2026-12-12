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
import uuid
from datetime import datetime
from pathlib import Path
from urllib.parse import urlparse

from playwright.sync_api import TimeoutError as PlaywrightTimeout, expect, sync_playwright

HELPER = "/usr/local/bin/qaspa-operator"
UNIT = "qaspa-node.service"
FRAME = "cockpit1:localhost/qaspa"
NODE_ENV = "/etc/qaspa/node.env"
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
        page.goto(self.args.url.rstrip("/") + "/qaspa")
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

        self.installation_section(frame)
        self.settings_journey(page, frame)
        page.close()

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
                window.setTimeout(() => resolve({ ok: false, out, problem: "no result within 20s", exit: null }), 20000);
                const p = cockpit.spawn(argv, Object.assign({ err: "message" }, opts));
                p.stream(d => { out += d });
                p.then(() => resolve({ ok: true, out }), ex => resolve({ ok: false, out, problem: ex.problem || null,
                                                                         exit: ex.exit_status ?? null, message: ex.message }));
            });
            return {
                helper_plain: await run([helper, "act", "restart", "--op-id", id], {}),
                helper_superuser: await run([helper, "act", "restart", "--op-id", id], { superuser: "require" }),
                systemctl_plain: await run(["systemctl", "--no-ask-password", "restart", "qaspa-node.service"], {}),
            };
        }""", [HELPER, str(uuid.uuid4())])
        self.receipt["viewer_direct_channel_probe"] = probe
        self.check("helper refuses the non-admin caller server side",
                   not probe["helper_plain"]["ok"] and probe["helper_plain"]["exit"] == 3 and '"refused"' in probe["helper_plain"]["out"],
                   probe["helper_plain"])
        self.check("Cockpit denies superuser to the non-admin session", not probe["helper_superuser"]["ok"], probe["helper_superuser"])
        self.check("systemd/polkit denies the non-admin unit restart", not probe["systemctl_plain"]["ok"], probe["systemctl_plain"])
        self.check("unit untouched by the non-admin attempts", self.invocation() == before and self.active() == "active", before)
        self.viewer_settings(page, frame)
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
