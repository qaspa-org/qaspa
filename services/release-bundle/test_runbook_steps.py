"""
Operator procedure boundaries, executed literally from RUNBOOK.md and PILOT.md (Linux, like the bundle).

Verified extraction: every consumer of a release bundle (RUNBOOK.md `fetch`, the PILOT.md compatible update through
ops.sh, the clean-install and pilot-rehearsal CI jobs) uses one `verify_bundle` text. An invalid archive is rejected
before any bundle code runs, also in a shell without `set -e`, and leaves no bundle and no changed operator state.
"""
import hashlib
import io
import os
import shutil
import subprocess
import tarfile
import tempfile
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
WORKFLOW = ROOT / ".github" / "workflows" / "services-release-bundle.yml"
LINUX = Path("/proc/sys/kernel/random/boot_id").exists()


def step(document, name):
    """The `<!-- step: NAME -->` bash block, extracted as rehearse.sh does."""
    lines, armed, inside, found = [], False, False, 0
    for line in Path(document).read_text().splitlines():
        if line == f"<!-- step: {name} -->":
            found += 1
            armed = True
        elif armed and line == "```bash":
            armed, inside = False, True
        elif inside and line == "```":
            inside = False
        elif inside:
            lines.append(line)
    assert found == 1, (document, name, found)
    return "\n".join(lines) + "\n"


def functions(text, indent=""):
    """Every `verify_bundle() (` ... `)` definition in text, without the given indentation."""
    found, current = [], None
    for line in text.splitlines():
        if current is None and line == indent + "verify_bundle() (":
            current = []
        if current is not None:
            current.append(line[len(indent):] if line.startswith(indent) else line.lstrip(" "))
            if line == indent + ")":
                found.append("\n".join(current))
                current = None
    return found


def make_tar(path, files, links=(), traversal=False):
    with tarfile.open(path, "w") as tar:
        for name, data in files.items():
            info = tarfile.TarInfo(name)
            info.size, info.mode = len(data), 0o755 if name.endswith(".py") else 0o644
            tar.addfile(info, io.BytesIO(data))
        for name, target in links:
            info = tarfile.TarInfo(name)
            info.type, info.linkname = tarfile.SYMTYPE, target
            tar.addfile(info)
        if traversal:
            info = tarfile.TarInfo("../escaped")
            info.size = 1
            tar.addfile(info, io.BytesIO(b"x"))


class VerifiedExtractionIsShared(unittest.TestCase):
    def test_every_consumer_carries_the_same_verified_extraction(self):
        runbook = functions(step(HERE / "RUNBOOK.md", "fetch"))
        ops = functions((HERE / "ops.sh").read_text())
        workflow = functions(WORKFLOW.read_text(), " " * 10)
        self.assertEqual(len(runbook), 1)
        self.assertEqual(len(ops), 1)
        self.assertEqual(len(workflow), 2, "the clean-install and the pilot-rehearsal jobs")
        for other in ops + workflow:
            self.assertEqual(other, runbook[0])
        self.assertIn('verify_bundle "$NEW_BUNDLE_TAR"', step(HERE / "PILOT.md", "update"))

    def test_no_consumer_extracts_before_verification(self):
        for document in ("RUNBOOK.md", "PILOT.md", "pilot_rehearse.sh", "rehearse.sh"):
            self.assertNotIn("tar -x", (HERE / document).read_text(), document)
        # the only remaining plain extraction is the compare job's byte diagnosis of build A (never executed)
        lines = [line for line in WORKFLOW.read_text().splitlines() if "tar -x" in line]
        self.assertEqual(len(lines), 1)
        self.assertIn("a-full", lines[0])


@unittest.skipUnless(LINUX and shutil.which("python3.11") and shutil.which("sha256sum"),
                     "Linux with python3.11 and sha256sum required (the bundle's platform)")
class VerifiedExtractionRejects(unittest.TestCase):
    COMMIT = "c" * 40

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.home = self.tmp / "home"
        self.marker = self.tmp / "bundle-code-ran"
        # a stand-in bundle: its verifier records that bundle code ran
        verifier = f"import pathlib\npathlib.Path({str(self.marker)!r}).touch()\n".encode()
        self.files = {"services/release-bundle/release.py": verifier, "payload.txt": b"payload\n"}
        sums = "".join(f"{hashlib.sha256(d).hexdigest()}  {n}\n" for n, d in sorted(self.files.items())).encode()
        self.files["artifact-inputs.sha256"] = sums
        self.seal = hashlib.sha256(sums).hexdigest()

    def tearDown(self):
        subprocess.run(["chmod", "-R", "u+w", str(self.tmp)])
        shutil.rmtree(self.tmp, ignore_errors=True)

    def tar(self, files=None, **kw):
        path = self.tmp / f"bundle-{len(list(self.tmp.glob('*.tar')))}.tar"
        make_tar(path, self.files if files is None else files, **kw)
        return path

    def fetch(self, archive, seal=None, shell=("bash", "-euo", "pipefail")):
        """RUNBOOK.md `fetch`, then (as a human pasting on would) the first line of `install`."""
        script = step(HERE / "RUNBOOK.md", "fetch") + '. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"\n'
        env = {**os.environ, "QASPA_HOME": str(self.home), "QASPA_BUNDLE_TAR": str(archive),
               "QASPA_EXPECT_SEAL": seal or self.seal, "QASPA_EXPECT_COMMIT": self.COMMIT}
        return subprocess.run([*shell, "-c", script], env=env, capture_output=True, text=True, timeout=60)

    def invalid(self):
        tampered = dict(self.files, **{"payload.txt": b"patched\n"})
        return {
            "wrong seal": (self.tar(), "0" * 64),
            "file differs from the seal": (self.tar(tampered), None),
            "path outside the bundle": (self.tar(traversal=True), None),
            "symbolic link": (self.tar(links=[("services/link", "/etc")]), None),
        }

    def test_valid_bundle_is_extracted_and_verified(self):
        r = self.fetch(self.tar(files=dict(self.files)))
        self.assertTrue(self.marker.exists(), r.stderr)
        self.assertEqual((self.home / "bundle" / "payload.txt").read_bytes(), b"payload\n")

    def test_invalid_archive_is_rejected_before_bundle_code_and_leaves_no_bundle(self):
        for shell in (("bash", "-euo", "pipefail"), ("bash",)):  # also an operator shell without set -e
            for case, (archive, seal) in self.invalid().items():
                with self.subTest(case=case, shell=" ".join(shell)):
                    r = self.fetch(archive, seal, shell)
                    self.assertNotEqual(r.returncode, 0)
                    self.assertIn("BUNDLE REJECTED", r.stderr)
                    self.assertFalse((self.home / "bundle").exists(), "an unverified bundle stayed in place")
                    self.assertFalse(self.marker.exists(), "bundle code ran before verification")
                    self.assertFalse((self.home / "escaped").exists() or (self.tmp / "escaped").exists())

    def test_existing_bundle_is_never_overwritten(self):
        (self.home / "bundle").mkdir(parents=True)
        (self.home / "bundle" / "kept").write_text("operator state\n")
        r = self.fetch(self.tar())
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("already exists; nothing extracted", r.stderr)
        self.assertEqual((self.home / "bundle" / "kept").read_text(), "operator state\n")

    def test_compatible_update_rejects_an_invalid_archive_without_touching_the_instance(self):
        installed = self.home / "bundle" / "services" / "release-bundle"
        installed.mkdir(parents=True)
        shutil.copy(HERE / "ops.sh", installed / "ops.sh")
        stopped = self.tmp / "pilot-sh-ran"
        (installed / "pilot.sh").write_text(f"touch {stopped}\n")
        before = sorted(str(p.relative_to(self.home)) for p in self.home.rglob("*"))
        for case, (archive, seal) in self.invalid().items():
            with self.subTest(case=case):
                env = {**os.environ, "QASPA_HOME": str(self.home), "NEW_BUNDLE_TAR": str(archive),
                       "NEW_SEAL": seal or self.seal, "NEW_COMMIT": self.COMMIT}
                # a human's interactive shell: no set -e; the block establishes its own
                r = subprocess.run(["bash", "-c", step(HERE / "PILOT.md", "update")], env=env, capture_output=True,
                                   text=True, timeout=60)
                self.assertNotEqual(r.returncode, 0)
                self.assertIn("BUNDLE REJECTED", r.stderr)
                self.assertFalse(stopped.exists(), "the services were stopped for an invalid bundle")
                self.assertFalse(self.marker.exists())
                self.assertEqual(sorted(str(p.relative_to(self.home)) for p in self.home.rglob("*")), before)


if __name__ == "__main__":
    unittest.main()
