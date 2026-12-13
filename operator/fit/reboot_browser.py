#!/usr/bin/env python3
"""Browser journey after the guest's last reboot (reboot job): Playwright on the runner, through the guest's
forwarded Cockpit port. A reduced fit_e2e.py: real PAM login, administrative access, the page's status and identity
equal to the node's, the Installation section, and one restart through the page. Controller observations (helper,
systemd) go to the guest over SSH, independently of the page."""

import argparse
import json
import os
import shlex
import subprocess
import sys
import time
from pathlib import Path

from fit_e2e import Fit, PlaywrightTimeout, expect, sync_playwright


class RebootFit(Fit):
    def __init__(self, args):
        super().__init__(args)
        self.ssh = shlex.split(args.ssh)
        self.password = os.environ["FIT_ADMIN_PASSWORD"]

    def sh(self, *cmd, check=True):
        result = subprocess.run([*self.ssh, shlex.join(cmd)], capture_output=True, text=True, timeout=300)
        if check and result.returncode:
            raise AssertionError(f"{cmd} over SSH failed {result.returncode}: {result.stderr}")
        return result

    def run(self):
        with sync_playwright() as pw:
            browser = pw.chromium.launch()
            self.receipt["browser"] = f"chromium {browser.version}"
            context = self.new_context(browser, "admin-after-reboot")
            try:
                self.journey(context)
            finally:
                context.tracing.stop(path=str(self.evidence / "trace-admin-after-reboot.zip"))
                context.close()
            browser.close()
        self.check("no CSP violations on the Qaspa page", not self.receipt["csp_violations"], self.receipt["csp_violations"])
        self.check("no external (CDN) request was needed", not self.receipt["blocked_external_requests"],
                   self.receipt["blocked_external_requests"])

    def ensure_admin(self, page, password):
        """The guest's admin has passwordless sudo, so Cockpit's "Limited access" dialog may not ask for a password;
        handle both forms of the dialog (fit_e2e.py's host asks for one)."""
        limited = page.get_by_role("button", name="Limited access")
        try:
            limited.wait_for(timeout=8_000)
        except PlaywrightTimeout:
            self.receipt["admin_access_path"] = "granted at login"
            return
        limited.click()
        granted = page.get_by_role("button", name="Administrative access")
        secret = page.locator("input[type=password]")
        authenticate = page.get_by_role("button", name="Authenticate")
        done = page.get_by_role("dialog").get_by_role("button", name="Close")
        path = None
        deadline = time.time() + 30
        while time.time() < deadline and not granted.is_visible() and not (done.count() and done.first.is_visible()):
            if secret.is_visible():
                secret.fill(password)
                authenticate.click()
                path = "enabled via 'Limited access' -> sudo password"
            elif authenticate.is_visible() and authenticate.is_enabled():
                authenticate.click()
                path = "enabled via 'Limited access' -> Authenticate (passwordless sudo)"
            time.sleep(0.5)
        # Passwordless sudo: the dialog only says "You now have administrative access." and offers Close.
        deadline = time.time() + 10
        while time.time() < deadline and page.get_by_role("dialog").count():
            if done.count() and done.first.is_visible():
                path = path or "enabled via 'Limited access' (passwordless sudo: 'You now have administrative access.' -> Close)"
                done.first.click()
            time.sleep(0.3)
        if not granted.is_visible():
            self.screenshot(page, "admin-access-dialog")
        expect(granted).to_be_visible(timeout=5_000)
        expect(page.get_by_role("dialog")).to_have_count(0, timeout=5_000)
        self.receipt["admin_access_path"] = path or "enabled via 'Limited access' (no further prompt)"

    def boot_id(self):
        return self.sh("cat", "/proc/sys/kernel/random/boot_id").stdout.strip()

    def journey(self, context):
        args = self.args
        self.check("the guest is on the boot after the last reboot", self.boot_id() == args.boot_id, self.boot_id())
        page = self.login(context, args.admin_user, self.password)
        self.check("real PAM login as the intended admin account after the reboot", True, args.admin_user)
        self.ensure_admin(page, self.password)
        frame = self.open_qaspa(page)
        access = self.wait_text(frame, "access", lambda v: v != "-", timeout=30, what="access")
        self.check("the admin session has administrative access on the page", access == "administrative", access)

        self.wait_text(frame, "chain-identity", lambda v: v.startswith("matches expected"), what="identity match")
        code, status = self.helper("status")
        chain = status["chain"]
        self.check("controller sees the node RPC with the expected identity", code == 0 and chain["status"] == "ok"
                   and chain["identity"]["match"], chain.get("identity"))
        self.check("page shows the real network and node version",
                   self.text(frame, "chain-network") == chain["identity"]["network_id"]
                   and self.text(frame, "chain-version") == chain["identity"]["server_version"],
                   [self.text(frame, "chain-network"), self.text(frame, "chain-version")])
        state = self.wait_text(frame, "chain-state", lambda v: v in ("synced (observed)", "syncing"), what="sync state")
        self.check("page shows sync state", True, state)
        self.wait_text(frame, "chain-daa", lambda v: v.isdigit(), what="DAA")
        before = self.invocation()
        self.wait_text(frame, "service-invocation", lambda v: v == before, timeout=30, what="the unit's invocation")
        self.check("page shows the unit's real invocation (the one the boot started)", True, before)
        self.receipt["status_sample"] = status
        self.installation_section(frame)
        self.screenshot(page, "status-after-reboot")

        frame.locator('[data-qa="restart"]').click()
        self.wait_text(frame, "op-state", lambda v: v == "final", timeout=180, what="final")
        op_id = self.text(frame, "op-id")
        self.check("page shows a final succeeded restart", self.text(frame, "op-outcome") == "succeeded",
                   [op_id, self.text(frame, "op-message")])
        after = self.invocation()
        self.check("systemd started a new invocation", after and after != before and self.active() == "active", [before, after])
        code, op = self.helper("op", "--id", op_id)
        self.check("helper record for the page's operation ID is final/succeeded with the node RPC ready",
                   code == 0 and op["operation"]["state"] == "final" and op["operation"]["outcome"] == "succeeded"
                   and op["operation"]["action"] == "restart" and op["operation"]["rpc_ready_after_ms"] is not None,
                   op["operation"])
        self.wait_text(frame, "service-invocation", lambda v: v == after, timeout=30, what="new invocation")
        self.wait_text(frame, "chain-identity", lambda v: v.startswith("matches expected"), timeout=60, what="identity after the restart")
        self.receipt["browser_restart"] = op["operation"]
        self.screenshot(page, "restarted-after-reboot")
        self.check("still the same boot (the journey ran on the boot after the reboot)", self.boot_id() == args.boot_id,
                   self.boot_id())
        page.close()


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--url", required=True)
    parser.add_argument("--admin-user", required=True)
    parser.add_argument("--evidence", required=True)
    parser.add_argument("--expect-commit", required=True, help="installed artifact commit the Installation section must show")
    parser.add_argument("--boot-id", required=True, help="the guest's boot ID after the last reboot")
    parser.add_argument("--ssh", required=True, help="SSH command (shell words) that runs a command in the guest as the admin")
    args = parser.parse_args()
    fit = RebootFit(args)
    try:
        fit.run()
        fit.receipt["result"] = "PASS"
    except Exception as error:  # the receipt records the failure before exiting non-zero
        fit.receipt["result"] = f"FAIL: {error}"
        raise
    finally:
        (Path(args.evidence) / "fit-receipt.json").write_text(json.dumps(fit.receipt, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())
