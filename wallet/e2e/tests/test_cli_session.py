"""Exercise the real PTY driver and its child accounting without a wallet or node."""
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

DRIVER = Path(__file__).resolve().parents[1] / "cli_session.py"
MEASURE = r"""
import json, os, resource, runpy, sys
driver = sys.argv.pop(1)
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
if mode == "ignore_exit":
    signal.signal(signal.SIGTERM, signal.SIG_IGN)
print("fixture CLI\n$ ", end="", flush=True)
while True:
    command = sys.stdin.readline().strip()
    if command == "exit":
        if mode == "ignore_exit":
            while True:
                time.sleep(0.1)
        if mode == "nonzero":
            sys.exit(7)
        # Fill multiple PTY reads during shutdown: waiting must keep draining and reaping.
        for _ in range(128):
            print("shutdown " + "x" * 2048, flush=True)
        sys.exit(0)
    if command == "probe":
        print("ready\n$ ", end="", flush=True)
"""


class CliSessionLifecycleTest(unittest.TestCase):
    def run_fixture(self, mode):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            cli = root / "fixture-cli"
            cli.write_text(FAKE_CLI.format(python=sys.executable, mode=mode))
            cli.chmod(0o700)
            script = root / "script.json"
            script.write_text(json.dumps([["probe", "^ready$"]]))
            result = subprocess.run(
                [sys.executable, "-c", MEASURE, str(DRIVER), str(cli), str(root / "home"),
                 "fixture-password", str(script)],
                capture_output=True, text=True, timeout=35,
            )
        receipts = [json.loads(line.removeprefix("CHILD_RECEIPT "))
                    for line in result.stdout.splitlines() if line.startswith("CHILD_RECEIPT ")]
        self.assertEqual(len(receipts), 1, result.stdout + result.stderr)
        receipt = receipts[0]
        self.assertGreater(receipt["peak_rss"], 0, receipt)
        self.assertFalse(receipt["child_remains"], receipt)
        self.assertEqual(receipt["driver_exit_code"], result.returncode)
        return result

    def test_continuous_shutdown_output_is_drained_and_reaped(self):
        result = self.run_fixture("normal")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_nonzero_cli_exit_is_not_a_successful_session(self):
        result = self.run_fixture("nonzero")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("CLI exit status: 7", result.stderr)

    def test_shutdown_timeout_kills_and_reaps_only_the_owned_cli(self):
        result = self.run_fixture("ignore_exit")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("CLI did not exit within 10 seconds", result.stderr)
        self.assertIn("CLI exit status: -9", result.stderr)


if __name__ == "__main__":
    unittest.main()
