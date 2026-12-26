"""Exercise the real PTY driver and its child accounting without a wallet or node."""
import json
import os
import runpy
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

DRIVER = Path(__file__).resolve().parents[1] / "cli_session.py"
READER = DRIVER.with_name("reader_resources.py")
HISTORICAL_SOURCE = "2f46444e058528e0c2a5041ac01e2f8fc12334a7"
MEASURE = r"""
import json, os, resource, runpy, sys
from pathlib import Path
driver = sys.argv.pop(1)
sys.path.insert(0, str(Path(driver).parent))
code = 1
try:
    runpy.run_path(driver, run_name="__main__")
except SystemExit as result:
    code = result.code or 0
usage = resource.getrusage(resource.RUSAGE_CHILDREN)
try:
    os.waitpid(-1, os.WNOHANG)
    child_remains = True
except ChildProcessError:
    child_remains = False
print("CHILD_RECEIPT " + json.dumps({
    "driver_exit_code": code, "peak_rss": usage.ru_maxrss, "child_remains": child_remains
}), flush=True)
sys.exit(code)
"""
FAKE_CLI = r"""#!{python}
import signal
import sys
import time
mode = {mode!r}
if mode.startswith("ignore"):
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
if mode == "timeout_nonzero":
    signal.signal(signal.SIGTERM, lambda *_: sys.exit(7))
print("fixture CLI\n$ ", end="", flush=True)
while True:
    command = sys.stdin.readline().strip()
    if command == "exit":
        if mode.startswith("ignore") or mode == "timeout_nonzero":
            while True:
                time.sleep(0.1)
        if mode == "nonzero":
            sys.exit(7)
        # Fill multiple PTY reads during shutdown: waiting must keep draining and reaping.
        for _ in range(128):
            print("shutdown " + "x" * 2048, flush=True)
        sys.exit(0)
    if command.startswith("pq backup export "):
        from pathlib import Path
        destination = Path(command.split(" ", 3)[-1])
        print(("ready" if (destination.parent / "cli.pid").is_file() else "ERROR path") + "\n$ ", end="", flush=True)
    if command == "probe":
        reply = "ERROR refused" if mode == "ignore_bad_reply" else "ready"
        print(reply + "\n$ ", end="", flush=True)
"""


class CliSessionLifecycleTest(unittest.TestCase):
    def run_fixture(self, mode, reader=False):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            cli = root / "fixture-cli"
            cli.write_text(FAKE_CLI.format(python=sys.executable, mode=mode))
            cli.chmod(0o700)
            script = root / "script.json"
            script.write_text(json.dumps([["probe", "^ready$"]]))
            report_path = root / "reader-resources.json"
            command = [sys.executable, "-c", MEASURE, str(READER if reader else DRIVER),
                       str(cli), str(root / "home"), "fixture-password", str(script)]
            if reader:
                command += [str(report_path), "1025", "fixture finite read/export", HISTORICAL_SOURCE]
            result = subprocess.run(command, capture_output=True, text=True, timeout=35)
            report = json.loads(report_path.read_text()) if reader else None
        receipts = [json.loads(line.removeprefix("CHILD_RECEIPT "))
                    for line in result.stdout.splitlines() if line.startswith("CHILD_RECEIPT ")]
        self.assertEqual(len(receipts), 1, result.stdout + result.stderr)
        receipt = receipts[0]
        self.assertGreater(receipt["peak_rss"], 0, receipt)
        self.assertFalse(receipt["child_remains"], receipt)
        self.assertEqual(receipt["driver_exit_code"], result.returncode)
        return result, receipt, report

    def test_continuous_shutdown_output_is_drained_and_reaped(self):
        result, _, _ = self.run_fixture("normal")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_native_workspace_paths_and_pid_cleanup(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            cli = root / "fixture-cli"
            cli.write_text(FAKE_CLI.format(python=sys.executable, mode="normal"))
            cli.chmod(0o700)
            script = root / "script.json"
            command = "pq backup export /work/fixture.wallet"
            script.write_text(json.dumps([[command, "^ready$"]]))
            result = subprocess.run([sys.executable, str(DRIVER), str(cli), str(root / "home"), "pwd", str(script)],
                                    env=dict(os.environ, QASPA_E2E_NATIVE_WORK=directory),
                                    capture_output=True, text=True, timeout=20)
            self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
            self.assertEqual(json.loads(result.stdout)["command"], command)
            self.assertFalse((root / "cli.pid").exists())

    def test_nonzero_cli_exit_is_not_a_successful_session(self):
        result, _, _ = self.run_fixture("nonzero")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("CLI exit status: 7", result.stderr)

    def test_shutdown_timeout_kills_and_reaps_only_the_owned_cli(self):
        result, _, _ = self.run_fixture("ignore_exit")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("CLI did not exit within 10 seconds", result.stderr)
        self.assertIn("CLI exit status: -9", result.stderr)

    def test_historical_timeout_is_reported_without_claiming_a_clean_exit(self):
        result, _, report = self.run_fixture("ignore_exit", reader=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(report["driver_exit_code"], 1)
        self.assertTrue(report["historical_shutdown_cleanup"])
        outcome = report["process_outcome"]
        self.assertTrue(outcome["expectations_complete"])
        self.assertTrue(outcome["reaped"])
        self.assertFalse(outcome["clean_exit"])
        self.assertEqual(outcome["exit_status"], -9)
        with patch.object(sys, "path", [str(DRIVER.parent), *sys.path]):
            policy = runpy.run_path(str(READER))["historical_cleanup_qualified"]
        self.assertFalse(policy(outcome, "0" * 40), "the timeout exception belongs only to the pinned old source")

    def test_historical_cleanup_does_not_accept_a_nonzero_signal_handler(self):
        result, _, report = self.run_fixture("timeout_nonzero", reader=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertTrue(report["process_outcome"]["shutdown_timed_out"])
        self.assertEqual(report["process_outcome"]["exit_status"], 7)
        self.assertFalse(report["historical_shutdown_cleanup"])

    def test_historical_cleanup_does_not_hide_an_unmet_command(self):
        result, _, report = self.run_fixture("ignore_bad_reply", reader=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertFalse(report["process_outcome"]["expectations_complete"])
        self.assertEqual(report["process_outcome"]["exit_status"], -9)
        self.assertFalse(report["historical_shutdown_cleanup"])


if __name__ == "__main__":
    unittest.main()


class RecoveryWordsTests(unittest.TestCase):
    """PQ root wallet E2E (plan A9): printed recovery words are kept only in the work file and redacted in transcripts."""

    def test_words_are_captured_to_the_file_and_redacted(self):
        with tempfile.TemporaryDirectory() as tmp:
            words_file = Path(tmp) / "words.txt"
            with patch.dict("os.environ", {"QASPA_E2E_WORDS_FILE": str(words_file)}):
                module = runpy.run_path(str(Path(__file__).resolve().parents[1] / "cli_session.py"), run_name="not_main")
            words = [f"word{chr(97 + i % 26)}" for i in range(24)]
            text = "pq root create\nwrite these 24 words down\n" + "".join(f"  {i + 1:>2}. {w}\n" for i, w in enumerate(words))
            module["capture_words"](text)
            self.assertEqual(words_file.read_text().split(), words)
            redacted = module["redact_words"](text)
            self.assertEqual(redacted.count("<redacted>"), 24)
            self.assertTrue(all(f". {w}\n" not in redacted for w in words))
            words_file.unlink()
            module["capture_words"]("  1. only\n  2. two\n")
            self.assertFalse(words_file.exists(), "fewer than 24 words are never captured")
