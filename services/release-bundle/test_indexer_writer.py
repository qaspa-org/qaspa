"""The Rust indexer is the only writer on the harness, launch, Compose and artifact paths (I6.5).

The live-chain harness refuses to run without INDEXER_BIN, no harness, pilot, runbook or Compose step starts a Python
writer, the Python writer's files are deleted (its read-only probes stay: tests.live_check, tests.oracle, the live
tests, helper.KeyValueStore, dbsession, models, kaspad.KaspadClient), and every consumer of the writer's operator log
markers waits for the Rust writer's own wording, defined once in services/indexer/rust/indexer/src/markers.rs.
"""
import os
import re
import subprocess
import tempfile
import unittest
from pathlib import Path

SERVICES = Path(__file__).resolve().parent.parent
LIVE = SERVICES / "e2e-tests" / "live-chain"
BUNDLE = SERVICES / "release-bundle"
INDEXER_SRC = SERVICES / "indexer" / "rust" / "indexer" / "src"
# every harness, pilot and runbook step that launches services
LAUNCH_PATHS = [LIVE / "run.sh", LIVE / "integrated.sh", BUNDLE / "pilot.sh", BUNDLE / "ops.sh",
                BUNDLE / "rehearse.sh", BUNDLE / "pilot_rehearse.sh", BUNDLE / "pilot_harness.sh",
                BUNDLE / "RUNBOOK.md", BUNDLE / "PILOT.md", SERVICES / "docker-compose.yml",
                SERVICES / "e2e-tests" / "explorer" / "docker-compose.e2e.yml"]
# the deleted Python writer: entry points, writer-only modules and its images
PYTHON_WRITER = ("main.py", "BlocksProcessor.py", "VirtualChainProcessor.py", "TxAddrMappingUpdater.py",
                 "SourceFollower.py", "stealth_enricher.py", "config.py", "kaspad/KaspadMultiClient.py", "utils",
                 "Dockerfile", "docker", "Procfile", "Pipfile", "Pipfile.lock")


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

    def test_the_python_writer_is_deleted(self):
        indexer = SERVICES / "indexer"
        self.assertEqual([p for p in PYTHON_WRITER if (indexer / p).exists()], [])

    def test_compose_builds_only_the_rust_writer(self):
        for path in (SERVICES / "docker-compose.yml", SERVICES / "e2e-tests" / "explorer" / "docker-compose.e2e.yml"):
            with self.subTest(path=path.name):
                filler = path.read_text().split("  db-filler:\n", 1)[1].split("\n  # ", 1)[0]
                self.assertIn("dockerfile: services/indexer/rust/docker/Dockerfile\n", filler)
                # pq-devnet-1, or the Compose profile variable that defaults to it (services/profiles/*.env)
                self.assertRegex(filler, r"ADDRESS_PROFILE: (pq-devnet-1|\$\{QASPA_PROFILE:-pq-devnet-1\})\n")
                self.assertIn('ENABLE_STEALTH_INDEXING: "false"\n', filler)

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


def markers():
    """name -> text of every `pub const NAME: &str = "...";` in markers.rs"""
    return dict(re.findall(r'^pub const ([A-Z_]+): &str = "([^"\\]+)";$', (INDEXER_SRC / "markers.rs").read_text(), re.M))


class OperatorMarkersAreRustNative(unittest.TestCase):
    """The markers and their consumers change together: a consumer still waiting for another wording would wait out
    its deadline (pilot.sh start) or fail a correct run (run.sh, integrated.sh)."""

    # the Python writer's wording, which the Rust writer printed until I6.5
    RETIRED = ("Indexer loop ready", "Shutdown complete")
    CONSUMERS = {LIVE / "run.sh": ("READY", "STOPPED"), LIVE / "integrated.sh": ("READY",),
                 BUNDLE / "pilot.sh": ("READY",), BUNDLE / "PILOT.md": ("READY", "STOPPED"),
                 BUNDLE / "README.md": ("READY",)}

    def test_each_marker_is_defined_once_and_logged_from_its_constant(self):
        m = markers()
        self.assertEqual(set(m), {"READY", "STOPPED"})
        self.assertEqual(len(set(m.values())), len(m))
        main = (INDEXER_SRC / "main.rs").read_text()
        for name, text in m.items():
            with self.subTest(marker=name):
                self.assertEqual(main.count(f'info!("{{}}", markers::{name});'), 1)
                literal = [str(p) for p in INDEXER_SRC.rglob("*.rs") if p.name != "markers.rs" and text in p.read_text()]
                self.assertEqual(literal, [], "the marker text is repeated outside markers.rs")

    def test_every_consumer_waits_for_the_rust_wording(self):
        m = markers()
        for path, names in self.CONSUMERS.items():
            text = path.read_text()
            for name in names:
                with self.subTest(consumer=path.name, marker=name):
                    self.assertIn(m[name], text)

    def test_no_consumer_or_writer_source_keeps_the_python_wording(self):
        paths = list(self.CONSUMERS) + LAUNCH_PATHS + list(INDEXER_SRC.rglob("*.rs"))
        for path in paths:
            for old in self.RETIRED:
                with self.subTest(path=str(path.relative_to(SERVICES)), old=old):
                    self.assertNotIn(old, path.read_text())


if __name__ == "__main__":
    unittest.main()
