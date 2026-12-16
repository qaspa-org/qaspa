"""The Rust indexer is the only writer on the harness, launch and artifact paths (I6.5).

The live-chain harness refuses to run without INDEXER_BIN (no fallback to the Python writer), and no harness, pilot
or runbook step starts the Python writer (`main.py`). The Python writer source stays in the repository for Compose
(services/docker-compose.yml `db-filler`) only; its read-only probes (tests.live_check, helper.KeyValueStore, ...)
are still used and are not checked here.
"""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

SERVICES = Path(__file__).resolve().parent.parent
LIVE = SERVICES / "e2e-tests" / "live-chain"
BUNDLE = SERVICES / "release-bundle"
# every harness, pilot and runbook step that launches services
LAUNCH_PATHS = [LIVE / "run.sh", LIVE / "integrated.sh", BUNDLE / "pilot.sh", BUNDLE / "ops.sh",
                BUNDLE / "rehearse.sh", BUNDLE / "pilot_rehearse.sh", BUNDLE / "pilot_harness.sh",
                BUNDLE / "RUNBOOK.md", BUNDLE / "PILOT.md"]


class TheHarnessRequiresTheRustWriter(unittest.TestCase):
    def run_script(self, script, indexer_bin):
        with tempfile.TemporaryDirectory() as tmp:
            evidence = Path(tmp) / "evidence"
            env = {k: v for k, v in os.environ.items() if k not in ("INDEXER_BIN", "LIVE_SCENARIO")}
            env.update(KASPAD_BIN="/nonexistent/kaspad", MINER_BIN="/nonexistent/miner-agent",
                       CLI_LINUX_BIN="/nonexistent/kaspa-cli", WALLET_E2E=tmp, PYTHON="/nonexistent/python",
                       DATABASE_URL="postgresql://127.0.0.1:1/never_test", EVIDENCE_DIR=str(evidence))
            if indexer_bin is not None:
                env["INDEXER_BIN"] = indexer_bin
            r = subprocess.run(["bash", str(LIVE / script)], env=env, capture_output=True, text=True, timeout=60)
            self.assertFalse(evidence.exists(), "the refusal came after the run started")
            return r

    def test_without_indexer_bin_neither_runner_starts(self):
        for script in ("run.sh", "integrated.sh"):
            for indexer_bin in (None, "", "/nonexistent/simply-kaspa-indexer"):
                with self.subTest(script=script, indexer_bin=indexer_bin):
                    r = self.run_script(script, indexer_bin)
                    self.assertEqual(r.returncode, 2, r.stderr)
                    self.assertIn("INDEXER_BIN must name the built Rust indexer executable", r.stderr)
                    self.assertIn("the Python writer is retired from this harness", r.stderr)


class NoLaunchPathStartsThePythonWriter(unittest.TestCase):
    def test_no_step_runs_main_py(self):
        for path in LAUNCH_PATHS:
            with self.subTest(path=path.name):
                # comments may name the retired writer; no command may
                commands = [l for l in path.read_text().splitlines() if "main.py" in l and not l.lstrip().startswith("#")]
                self.assertEqual(commands, [], f"{path.name} runs the retired Python writer")

    def test_the_writer_is_always_the_rust_executable(self):
        for name in ("run.sh", "integrated.sh"):
            with self.subTest(script=name):
                self.assertIn('indexer_cmd=("$INDEXER_BIN" --log-no-color)\n', (LIVE / name).read_text())
        for path in (BUNDLE / "pilot.sh", BUNDLE / "RUNBOOK.md"):
            with self.subTest(path=path.name):
                starts = [l for l in path.read_text().splitlines() if "start_service indexer" in l]
                self.assertTrue(starts, f"{path.name} starts no indexer")
                for line in starts:
                    self.assertIn('"$B/services/bin/qaspa-indexer" --log-no-color', line)


if __name__ == "__main__":
    unittest.main()
