"""h3_producer.py against a fake `gh` on PATH that replays scripted Actions API snapshots.

Run: python3 -m unittest discover -s wallet/e2e/tests -v
"""
import json
import os
import re
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[1] / "h3_producer.py"
REPO = "qaspa-org/qaspa"
HEAD = "a" * 40
OTHER = "b" * 40

# Each `gh api .../actions/runs` call consumes one snapshot (the last one repeats); `gh pr view` returns the PR head
# of the snapshot that the next runs call will consume. Snapshots list runs unfiltered, like a misbehaving API would.
FAKE_GH = r'''#!/usr/bin/env python3
import json, os, sys
scenario = json.load(open(os.environ["FAKE_GH_SCENARIO"]))
state_path = os.environ["FAKE_GH_STATE"]
tick = int(open(state_path).read()) if os.path.exists(state_path) else 0
snaps = scenario["snapshots"]
snap = snaps[min(tick, len(snaps) - 1)]
args = sys.argv[1:]
with open(os.environ["FAKE_GH_LOG"], "a") as log:
    log.write(" ".join(args) + "\n")
if args[:2] == ["pr", "view"]:
    print(snap.get("pr_head", scenario.get("pr_head", "")))
elif args[0] == "api" and args[-1].startswith("per_page="):
    if snap.get("api_error"):
        sys.stderr.write("HTTP 502\n"); open(state_path, "w").write(str(tick + 1)); sys.exit(1)
    print(json.dumps({"workflow_runs": snap["runs"]}))
    open(state_path, "w").write(str(tick + 1))
else:
    sys.stderr.write("unexpected gh call: %r\n" % args); sys.exit(99)
'''


def run(id_, status, conclusion=None, head=HEAD, name="Mining Network Baseline"):
    return {"id": id_, "name": name, "status": status, "conclusion": conclusion, "head_sha": head}


class H3ProducerTests(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        gh = self.tmp / "bin" / "gh"
        gh.parent.mkdir()
        gh.write_text(FAKE_GH)
        gh.chmod(0o755)

    def invoke(self, snapshots, budget=30.0, mode=("--fixed-head", HEAD), pr_head=None):
        scenario = {"snapshots": snapshots}
        if pr_head:
            scenario["pr_head"] = pr_head
        (self.tmp / "scenario.json").write_text(json.dumps(scenario))
        env = dict(os.environ, PATH=f"{self.tmp / 'bin'}{os.pathsep}{os.environ['PATH']}",
                   FAKE_GH_SCENARIO=str(self.tmp / "scenario.json"), FAKE_GH_STATE=str(self.tmp / "tick"),
                   FAKE_GH_LOG=str(self.tmp / "gh.log"))
        status = self.tmp / "h4-status.txt"
        proc = subprocess.run(
            [sys.executable, str(SCRIPT), "--repo", REPO, *mode, "--deadline-epoch", str(time.time() + budget),
             "--interval", "0.05", "--retry-pause", "0", "--status-file", str(status)],
            capture_output=True, text=True, env=env, timeout=60)
        return proc, (status.read_text().strip() if status.exists() else "")

    def test_immediate_exact_head_success(self):
        proc, status = self.invoke([{"runs": [run(7, "completed", "success")]}])
        self.assertEqual((proc.returncode, proc.stdout.strip(), status), (0, "7", ""))

    def test_fixed_checkout_ignores_historical_sibling_head_and_its_success(self):
        proc, status = self.invoke([{"pr_head": OTHER, "runs": [run(3, "completed", "success", head=OTHER),
                                                               run(7, "completed", "success")]}])
        self.assertEqual((proc.returncode, proc.stdout.strip(), status), (0, "7", ""))
        requests = (self.tmp / "gh.log").read_text()
        self.assertIn(f"head_sha={HEAD}", requests)
        self.assertNotIn("pr view", requests)

    def test_late_success_after_long_run_is_consumed(self):
        # The 1f43815c case: the producer was still running when a fixed 90m watch expired, then succeeded.
        running = {"runs": [run(48467350134, "in_progress")]}
        proc, status = self.invoke([running] * 5 + [{"runs": [run(48467350134, "completed", "success")]}])
        self.assertEqual((proc.returncode, proc.stdout.strip(), status), (0, "48467350134", ""))

    def test_terminal_failure_is_reported_as_failure(self):
        proc, status = self.invoke([{"runs": [run(5, "in_progress")]}, {"runs": [run(5, "completed", "failure")]}])
        self.assertEqual(proc.returncode, 12)
        self.assertEqual(status, f"H4=NOT_RUN (Mining run 5 completed with conclusion failure, no exact-head success for {HEAD})")

    def test_cancelled_producer_is_terminal(self):
        proc, status = self.invoke([{"runs": [run(5, "queued")]}, {"runs": [run(5, "completed", "cancelled")]}])
        self.assertEqual(proc.returncode, 12)
        self.assertIn("completed with conclusion cancelled", status)

    def test_still_running_at_budget_expiry_is_not_reported_as_ended(self):
        proc, status = self.invoke([{"runs": [run(9, "in_progress")]}], budget=0.3)
        self.assertEqual(proc.returncode, 11)
        self.assertRegex(status, r"^H4=NOT_RUN \(producer still running after 0m wait budget; run 9 status in_progress; "
                                 rf"exact head {HEAD}; rerun this job once that run has completed\)$")
        self.assertNotIn("ended without", status)
        self.assertEqual(proc.stdout, "")

    def test_success_for_a_different_head_is_never_accepted(self):
        proc, status = self.invoke([{"runs": [run(3, "completed", "success", head=OTHER),
                                              run(4, "completed", "success", name="Wallet Stage B qualification")]}])
        self.assertEqual((proc.returncode, proc.stdout, status), (10, "", ""))

    def test_stale_active_run_for_a_different_head_is_not_followed(self):
        proc, _ = self.invoke([{"runs": [run(3, "in_progress", head=OTHER)]}])
        self.assertEqual(proc.returncode, 10)

    def test_sibling_head_change_during_wait(self):
        snaps = [{"pr_head": HEAD, "runs": [run(5, "in_progress")]}, {"pr_head": OTHER, "runs": [run(5, "in_progress")]}]
        proc, status = self.invoke(snaps, mode=("--pr", "34"))
        self.assertEqual(proc.returncode, 13)
        self.assertEqual(status, f"H4=NOT_RUN (required Mining head changed during H3 wait: {HEAD} -> {OTHER})")

    def test_sibling_mode_reads_the_live_pr_head(self):
        proc, _ = self.invoke([{"pr_head": HEAD, "runs": [run(8, "completed", "success")]}], mode=("--pr", "34"))
        self.assertEqual((proc.returncode, proc.stdout.strip()), (0, "8"))
        self.assertIn(f"pr view 34 -R {REPO}", (self.tmp / "gh.log").read_text())

    def test_manual_recovery_rerun_after_late_completion(self):
        # Rerunning the expired Wallet job after the producer completed: the old failed attempt of an earlier run is
        # ignored and the completed exact-head success is consumed without waiting.
        proc, status = self.invoke([{"runs": [run(2, "completed", "failure"), run(48467350134, "completed", "success")]}],
                                   budget=0)
        self.assertEqual((proc.returncode, proc.stdout.strip(), status), (0, "48467350134", ""))

    def test_manual_redispatch_after_failure_is_followed(self):
        snaps = [{"runs": [run(5, "in_progress")]},
                 {"runs": [run(6, "queued"), run(5, "completed", "failure")]},
                 {"runs": [run(6, "in_progress"), run(5, "completed", "failure")]},
                 {"runs": [run(6, "completed", "success"), run(5, "completed", "failure")]}]
        proc, status = self.invoke(snaps)
        self.assertEqual((proc.returncode, proc.stdout.strip(), status), (0, "6", ""))

    def test_no_producer_at_all(self):
        proc, status = self.invoke([{"runs": []}])
        self.assertEqual((proc.returncode, status), (10, ""))

    def test_persistent_api_error_is_not_a_producer_verdict(self):
        proc, status = self.invoke([{"api_error": True}])
        self.assertEqual(proc.returncode, 14)
        self.assertTrue(status.startswith("H4=NOT_RUN (GitHub API error while checking the H3 producer:"), status)

    def test_transient_api_error_is_retried(self):
        proc, _ = self.invoke([{"api_error": True}, {"runs": [run(7, "completed", "success")]}])
        self.assertEqual((proc.returncode, proc.stdout.strip()), (0, "7"))


class H3WorkflowContractTests(unittest.TestCase):
    def test_every_automatic_wallet_path_also_starts_its_mining_producer(self):
        workflows = Path(__file__).resolve().parents[3] / ".github" / "workflows"

        def paths(filename, event):
            text = (workflows / filename).read_text()
            # These workflows use explicit positive, single-quoted path lists.
            block = re.search(rf"^  {event}:\n((?:^    .*\n|^\n)*)", text, re.MULTILINE)
            self.assertIsNotNone(block, f"missing {event} trigger in {filename}")
            entries = set(re.findall(r"^      - '([^']+)'$", block[1], re.MULTILINE))
            self.assertTrue(entries, f"missing {event} paths in {filename}")
            return entries

        for event in ("pull_request", "push"):
            with self.subTest(event=event):
                wallet = paths("wallet-stage-b.yml", event)
                mining = paths("mining-network.yml", event)
                self.assertFalse(wallet - mining, f"Wallet paths with no same-head H3 producer: {sorted(wallet - mining)}")


if __name__ == "__main__":
    unittest.main()
