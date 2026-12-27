"""Exercise the rehearsal's captured-output publication boundary without a live pilot."""
import os
import subprocess
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
SECRET = "dummy-private-db-password"
URL = f"postgresql://operator:{SECRET}@localhost/rehearsal"


def function(name):
    source = (HERE / "pilot_rehearse.sh").read_text()
    start = source.index(f"{name}() {{")
    end = source.index("\n}\n", start) + 3
    return source[start:end]


class CapturedOutputTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.bin = self.root / "bin"
        self.bin.mkdir()
        # Use the interpreter running these tests, also on hosts without a python3.11 alias.
        import sys
        (self.bin / "python3.11").symlink_to(sys.executable)
        self.output = self.root / "captured.txt"
        self.env = dict(os.environ, PATH=f"{self.bin}:{os.environ['PATH']}", MAIN_URL=URL,
                        QASPA_DATABASE_URL=URL, CAPTURE=str(self.output))
        self.helpers = function("check_captured_output") + function("print_captured_output")

    def run_shell(self, body, extra=""):
        return subprocess.run(["bash", "-euo", "pipefail", "-c", self.helpers + extra + "\n" + body],
                              env=self.env, text=True, capture_output=True)

    def assert_withheld(self, result):
        self.assertNotEqual(result.returncode, 0)
        self.assertNotIn(SECRET, result.stdout + result.stderr)
        self.assertNotIn("SECRETS: clean", result.stdout + result.stderr)
        self.assertIn("output withheld", result.stderr)

    def test_clean_output_is_printed_after_scan(self):
        self.output.write_text("safe diagnostic\n")
        result = self.run_shell('print_captured_output "$CAPTURE"; echo "SECRETS: clean"')
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("safe diagnostic", result.stdout)
        self.assertIn("SECRETS: clean", result.stdout)

    def test_secret_is_withheld_from_full_output_and_tail(self):
        for suffix in ("", " 8"):
            self.output.write_text(f"safe diagnostic\n{SECRET}\n")
            with self.subTest(suffix=suffix):
                result = self.run_shell(f'print_captured_output "$CAPTURE"{suffix}; echo "SECRETS: clean"')
                self.assert_withheld(result)
                self.assertIn(f"{self.output}: holds the database URL or password\n", result.stderr)
                # the evidence directory is uploaded as a CI artifact, also after a failure
                self.assertFalse(self.output.exists())

    def test_unexpected_marker_output_is_scanned_before_it_is_printed(self):
        launcher = self.root / "bundle/services/release-bundle/pilot.sh"
        launcher.parent.mkdir(parents=True)
        launcher.write_text(f"echo '{SECRET}'\nexit 1\n")
        self.env.update(QASPA_HOME=str(self.root), ev=str(self.root))
        self.assert_withheld(self.run_shell("marker_refuses op 'upgrade operation'", function("marker_refuses")))
        self.assertFalse((self.root / "upgrade-marker.txt").exists())

    def test_failed_upgrade_step_does_not_print_secret(self):
        fixture = self.root / "fixture.sh"
        fixture.write_text(f"printf '%s\\n' '{SECRET}'\nexit 23\n")
        self.env.update(ev=str(self.root), here=str(HERE), cdir=str(self.root), c_seal="seal",
                        QASPA_EXPECT_COMMIT="commit", FIXTURE=str(fixture))
        stub = '\nextract_step() { cp "$FIXTURE" "$3"; }\n'
        result = self.run_shell('upgrade_step apply', stub + function("upgrade_step"))
        self.assert_withheld(result)

    def test_failed_clean_upgrade_step_keeps_its_exit_code(self):
        fixture = self.root / "fixture.sh"
        fixture.write_text("echo safe-failure\nexit 23\n")
        self.env.update(ev=str(self.root), here=str(HERE), cdir=str(self.root), c_seal="seal",
                        QASPA_EXPECT_COMMIT="commit", FIXTURE=str(fixture))
        stub = '\nextract_step() { cp "$FIXTURE" "$3"; }\n'
        result = self.run_shell('upgrade_step apply', stub + function("upgrade_step"))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.strip(), "23")
        self.assertIn("safe-failure", result.stderr)

    def test_query_password_from_the_original_database_is_withheld(self):
        self.env["QASPA_DATABASE_URL"] = "postgresql://operator@localhost/original?password=original%20secret"
        self.output.write_text("original secret")
        result = self.run_shell('print_captured_output "$CAPTURE"')
        self.assert_withheld(result)
        self.assertNotIn("original secret", result.stdout + result.stderr)

    def test_missing_file_refuses_clean_result(self):
        result = self.run_shell('check_captured_output "$CAPTURE"; echo "SECRETS: clean"')
        self.assert_withheld(result)
        self.assertIn(f"{self.output}: FileNotFoundError\n", result.stderr)

    def test_unreadable_file_refuses_clean_result(self):
        self.output.write_text("safe diagnostic\n")
        self.output.chmod(0)
        self.addCleanup(self.output.chmod, 0o600)
        if os.geteuid() == 0:
            self.skipTest("root can read mode-000 files")
        self.assert_withheld(self.run_shell('check_captured_output "$CAPTURE"; echo "SECRETS: clean"'))

    def test_interpreter_failure_refuses_clean_result(self):
        self.output.write_text("safe diagnostic\n")
        (self.bin / "python3.11").unlink()
        (self.bin / "python3.11").write_text("#!/bin/sh\nexit 2\n")
        (self.bin / "python3.11").chmod(0o700)
        self.assert_withheld(self.run_shell('check_captured_output "$CAPTURE"; echo "SECRETS: clean"'))


if __name__ == "__main__":
    unittest.main()
