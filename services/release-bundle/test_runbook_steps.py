"""
Operator procedure boundaries, executed literally from RUNBOOK.md and PILOT.md (Linux, like the bundle).

Verified extraction: every consumer of a release bundle (RUNBOOK.md `fetch`, the PILOT.md compatible update through
ops.sh, the clean-install and pilot-rehearsal CI jobs) uses one `verify_bundle` text. An invalid archive is rejected
before any bundle code runs, also in a shell without `set -e` or with errexit suspended (`if ! verify_bundle ...`), and
leaves no bundle and no changed operator state. That includes an archive whose sealed files are all intact but which
adds an unlisted Python module beside the verifier: rejected before any Python of the bundle starts, and the verifier
itself runs isolated (`python3.11 -I`), so its directory is never on the import path.

Nodes outside the bundle: the PILOT.md compatible update refuses, before anything is stopped or moved, while a process
other than the Services runs an executable from inside the bundle, and replaces the bundle under a node that runs from
a `node-bin` directory outside it. The PILOT.md `node-bin` step places sealed, read-only copies of the node binaries.

Same schema only: the PILOT.md compatible update refuses, before the Services stop, a candidate whose db_schema differs
from the installed bundle's (newer or older) and a live database at another schema; it runs RUNBOOK.md `backup` after
the stop and swaps the bundle only once that backup succeeded. A candidate start that fails after it launched a service
leaves that service running; the PILOT.md `rollback` step observes status and renames the previous bundle back only
after every service is verifiably stopped and the live schema is the previous bundle's.

Hot backup: the identity receipt of RUNBOOK.md `backup` belongs to the dump's snapshot, so `restore` accepts a dump
taken while acceptance advances (PostgreSQL on PREFLIGHT_TEST_DATABASE_URL's server). Backup and restore refuse
pg_dump/pg_restore of another major version than the server's before writing or creating anything.
"""
import hashlib
import io
import os
import shutil
import subprocess
import tarfile
import tempfile
import textwrap
import time
import unittest
from pathlib import Path

import release

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
WORKFLOW = ROOT / ".github" / "workflows" / "services-release-bundle.yml"
DB_URL = os.getenv("PREFLIGHT_TEST_DATABASE_URL")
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


def functions(text, indent="", name="verify_bundle"):
    """Every `NAME() (` ... `)` definition in text, without the given indentation."""
    found, current = [], None
    for line in text.splitlines():
        if current is None and line == indent + f"{name}() (":
            current = []
        if current is not None:
            current.append(line[len(indent):] if line.startswith(indent) else line.lstrip(" "))
            if line == indent + ")":
                found.append("\n".join(current))
                current = None
    return found


def make_tar(path, files, links=(), traversal=False, mode="w", format=tarfile.GNU_FORMAT):
    with tarfile.open(path, mode, format=format) as tar:
        for name, data in files.items():
            info = tarfile.TarInfo(name)
            info.size, info.mode = len(data), 0o755 if name.endswith(".py") or "/bin/" in name else 0o644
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
        # verify_tree: the checks of an extracted tree, shared by verify_bundle and ops.sh verify_installed
        trees = [functions(text, indent, "verify_tree") for text, indent in
                 ((step(HERE / "RUNBOOK.md", "fetch"), ""), ((HERE / "ops.sh").read_text(), ""),
                  (WORKFLOW.read_text(), " " * 10))]
        self.assertEqual([len(t) for t in trees], [1, 1, 2])
        for other in trees[1] + trees[2]:
            self.assertEqual(other, trees[0][0])
        self.assertIn('\n    verify_tree "$destination" "$seal" "$commit"\n)', runbook[0])
        self.assertIn('verify_bundle "$NEW_BUNDLE_TAR"', step(HERE / "PILOT.md", "update"))
        # defense in depth: the bundled verifier never has its own directory on the import path
        self.assertIn('\n    python3.11 -I -B "$tree/services/release-bundle/release.py" verify', trees[0][0])
        self.assertTrue(step(HERE / "RUNBOOK.md", "verify").startswith(
            'python3.11 -I -B "$QASPA_HOME/bundle/services/release-bundle/release.py" verify'))

    def test_no_consumer_extracts_before_verification(self):
        for document in ("RUNBOOK.md", "PILOT.md", "pilot_rehearse.sh", "rehearse.sh"):
            self.assertNotIn("tar -x", (HERE / document).read_text(), document)
        # the only remaining plain extraction is the compare job's byte diagnosis of build A (never executed)
        lines = [line for line in WORKFLOW.read_text().splitlines() if "tar -x" in line]
        self.assertEqual(len(lines), 1)
        self.assertIn("a-full", lines[0])


@unittest.skipUnless(LINUX and shutil.which("python3.11") and shutil.which("sha256sum"),
                     "Linux with python3.11 and sha256sum required (the bundle's platform)")
class InstalledBundleRecord(unittest.TestCase):
    """bundle.installed and verify_installed (upgrade plan 3.1): the record names the release only when the installed
    bundle is that release, and verify_installed checks the installed tree in place with the shared verify_tree."""
    COMMIT = "e" * 40

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.home = self.tmp / "home"
        files = {"services/release-bundle/release.py": b"pass\n",  # the verifier stand-in
                 "services/release-bundle/ops.sh": (HERE / "ops.sh").read_bytes(),
                 "release-manifest.json": f'{{"source": {{"commit": "{self.COMMIT}"}}}}\n'.encode(),
                 "payload.txt": b"payload\n"}
        sums = "".join(f"{hashlib.sha256(d).hexdigest()}  {n}\n" for n, d in sorted(files.items())).encode()
        files["artifact-inputs.sha256"] = sums
        self.seal = hashlib.sha256(sums).hexdigest()
        archive = self.tmp / "bundle.tar"
        make_tar(archive, files)
        r = subprocess.run(["bash", "-euo", "pipefail", "-c", step(HERE / "RUNBOOK.md", "fetch")],
                           env={**os.environ, "QASPA_HOME": str(self.home), "QASPA_BUNDLE_TAR": str(archive),
                                "QASPA_EXPECT_SEAL": self.seal, "QASPA_EXPECT_COMMIT": self.COMMIT},
                           capture_output=True, text=True, timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)

    def tearDown(self):
        subprocess.run(["chmod", "-R", "u+w", str(self.tmp)])
        shutil.rmtree(self.tmp, ignore_errors=True)

    def ops(self, script, **env):
        return subprocess.run(["bash", "-c", '. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"\n' + script],
                              env={**os.environ, "QASPA_HOME": str(self.home), **env},
                              capture_output=True, text=True, timeout=60)

    def test_the_install_step_records_the_verified_release(self):
        self.assertIn('\nrecord_installed "$QASPA_EXPECT_SEAL" "$QASPA_EXPECT_COMMIT"',
                      "\n" + step(HERE / "RUNBOOK.md", "install"))
        r = self.ops(f"record_installed {self.seal} {self.COMMIT}")
        self.assertEqual(r.returncode, 0, r.stderr)
        record = (self.home / "bundle.installed").read_text().splitlines()
        self.assertEqual(record[:2], [f"seal={self.seal}", f"commit={self.COMMIT}"])
        self.assertRegex(record[2], r"^installed_at=\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ$")
        self.assertFalse((self.home / ".bundle.installed.tmp").exists())
        r = self.ops("verify_installed")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn(f"INSTALLED BUNDLE VERIFIED: {self.home}/bundle is release {self.COMMIT}", r.stdout)

    def test_a_record_is_never_written_for_another_release(self):
        for seal, commit, reason in (("0" * 64, self.COMMIT, "seal is"), (self.seal, "f" * 40, "is commit")):
            r = self.ops(f"record_installed {seal} {commit}")
            self.assertNotEqual(r.returncode, 0)
            self.assertIn(reason, r.stderr)
            self.assertFalse((self.home / "bundle.installed").exists())

    def test_verify_installed_rejects_a_changed_or_grown_tree(self):
        self.assertEqual(self.ops(f"record_installed {self.seal} {self.COMMIT}").returncode, 0)
        bundle = self.home / "bundle"
        cache = bundle / "services/release-bundle/__pycache__/release.cpython-311.pyc"
        cache.parent.mkdir()
        cache.write_bytes(b"x")
        r = self.ops("verify_installed")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("unlisted bundle file(s): services/release-bundle/__pycache__/release.cpython-311.pyc", r.stderr)
        self.assertIn("INSTALLED BUNDLE REJECTED", r.stderr)
        shutil.rmtree(cache.parent)
        (bundle / "payload.txt").write_bytes(b"patched\n")
        r = self.ops("verify_installed")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("INSTALLED BUNDLE REJECTED", r.stderr)
        self.assertTrue(bundle.exists(), "verify_installed never removes the installed bundle")

    def test_an_installation_without_a_record_names_its_release(self):
        r = self.ops("verify_installed")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("set INSTALLED_SEAL and INSTALLED_COMMIT", r.stderr)
        r = self.ops("verify_installed", INSTALLED_SEAL=self.seal, INSTALLED_COMMIT=self.COMMIT)
        self.assertEqual(r.returncode, 0, r.stderr)
        r = self.ops("verify_installed", INSTALLED_SEAL="0" * 64, INSTALLED_COMMIT=self.COMMIT)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("trust-anchor mismatch", r.stderr)
        # with a record, other values are refused rather than preferred
        self.assertEqual(self.ops(f"record_installed {self.seal} {self.COMMIT}").returncode, 0)
        r = self.ops("verify_installed", INSTALLED_SEAL="0" * 64, INSTALLED_COMMIT=self.COMMIT)
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("differ from", r.stderr)
        (self.home / "bundle.installed").write_text("seal=nonsense\n")
        r = self.ops("verify_installed")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("malformed", r.stderr)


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

    CALL = 'verify_bundle "$QASPA_BUNDLE_TAR" "$QASPA_HOME/bundle" "$QASPA_EXPECT_SEAL" "$QASPA_EXPECT_COMMIT"\n'

    def fetch(self, archive, seal=None, shell=("bash", "-euo", "pipefail"), guarded=False, script=None):
        """RUNBOOK.md `fetch`, then (as a human pasting on would) the first line of `install`. guarded: the call is an
        `if` condition, where bash suspends errexit even inside the function's own `set -e`."""
        if script is None:
            script = step(HERE / "RUNBOOK.md", "fetch")
        if guarded:
            self.assertEqual(script.count(self.CALL), 1)
            script = script.replace(self.CALL, f"if ! {self.CALL.strip()}; then exit 1; fi\n")
        script += '. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"\n'
        env = {**os.environ, "QASPA_HOME": str(self.home), "QASPA_BUNDLE_TAR": str(archive),
               "QASPA_EXPECT_SEAL": seal or self.seal, "QASPA_EXPECT_COMMIT": self.COMMIT}
        return subprocess.run([*shell, "-c", script], env=env, capture_output=True, text=True, timeout=60)

    def invalid(self):
        tampered = dict(self.files, **{"payload.txt": b"patched\n"})
        # every sealed file and the seal unchanged, plus an unlisted module that the verifier's `import pathlib` would
        # load from its own directory if that directory were on the import path
        planted = f"open({str(self.marker)!r}, 'w').close()\nraise SystemExit('unlisted module imported')\n".encode()
        extra = dict(self.files, **{"services/release-bundle/pathlib.py": planted})
        return {
            "wrong seal": (self.tar(), "0" * 64),
            "file differs from the seal": (self.tar(tampered), None),
            "path outside the bundle": (self.tar(traversal=True), None),
            "symbolic link": (self.tar(links=[("services/link", "/etc")]), None),
            "unlisted module beside the verifier": (self.tar(extra), None),
        }

    def test_valid_bundle_is_extracted_and_verified(self):
        long_path = "nested/" + "x" * 110
        files = dict(self.files)
        files[long_path] = b"long name\n"
        sums = files["artifact-inputs.sha256"] + f"{hashlib.sha256(files[long_path]).hexdigest()}  {long_path}\n".encode()
        files["artifact-inputs.sha256"] = sums
        r = self.fetch(self.tar(files=files), hashlib.sha256(sums).hexdigest())
        self.assertTrue(self.marker.exists(), r.stderr)
        self.assertEqual((self.home / "bundle" / "payload.txt").read_bytes(), b"payload\n")
        self.assertEqual((self.home / "bundle" / long_path).read_bytes(), b"long name\n")

    def test_compressed_archive_is_rejected_even_with_a_valid_seal(self):
        r = self.fetch(self.tar(mode="w:gz"))
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("BUNDLE REJECTED", r.stderr)
        self.assertFalse((self.home / "bundle").exists())
        self.assertFalse(self.marker.exists())

    def test_limits_reject_small_fixtures_without_running_bundle_code(self):
        archive = self.tar()
        original = step(HERE / "RUNBOOK.md", "fetch")
        for limit, small, reason in (("MAX_HEADERS", 2, "tar header limit"),
                                     ("MAX_PATHS", 3, "filesystem entry limit"),
                                     ("MAX_BYTES", max(map(len, self.files.values())), "expanded byte limit")):
            with self.subTest(limit=limit):
                # Lower one limit in the copied runbook script to exercise the same check with a tiny, valid tar.
                r = self.fetch(archive, script=original.replace("class ReleaseHeader", f"{limit} = {small}\n\nclass ReleaseHeader"))
                self.assertNotEqual(r.returncode, 0)
                self.assertIn(reason, r.stderr)
                self.assertIn("BUNDLE REJECTED", r.stderr)
                self.assertFalse((self.home / "bundle").exists())
                self.assertFalse(self.marker.exists())

    def test_invalid_archive_is_rejected_before_bundle_code_and_leaves_no_bundle(self):
        # also an operator shell without set -e, and a call whose errexit is suspended by an `if`
        for shell, guarded in ((("bash", "-euo", "pipefail"), False), (("bash",), False), (("bash",), True)):
            for case, (archive, seal) in self.invalid().items():
                with self.subTest(case=case, shell=" ".join(shell), guarded=guarded):
                    r = self.fetch(archive, seal, shell, guarded)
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


def sealed(files):
    """files plus their artifact-inputs.sha256, and the seal (its SHA-256)."""
    sums = "".join(f"{hashlib.sha256(d).hexdigest()}  {n}\n" for n, d in sorted(files.items())).encode()
    return {**files, "artifact-inputs.sha256": sums}, hashlib.sha256(sums).hexdigest()


@unittest.skipUnless(LINUX and shutil.which("python3.11") and shutil.which("sha256sum"),
                     "Linux with python3.11 and sha256sum required (the bundle's platform)")
class NodesRunOutsideTheBundle(unittest.TestCase):
    """PILOT.md: nodes and miners run from a verified node-bin directory outside the Services bundle. The compatible
    update refuses, before anything is stopped or moved, while a process other than the Services runs an executable
    from inside the bundle; with the node outside it, the update replaces the bundle under the running node."""
    COMMIT = "d" * 40
    SCHEMA = 7
    # pilot.sh stand-in: start records which bundle started; with STUB_START_FAIL it launches the indexer from the
    # installed bundle and then fails, like a start whose later readiness check fails
    STUB = (b'. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"\n'
            b'case $1 in\n'
            b'stop) cat "$QASPA_HOME/bundle/marker" >>"$QASPA_HOME/pilot-stop"\n'
            b'    for s in explorer socket api indexer; do stop_service "$s" 10 || exit 1; done ;;\n'
            b'status) for s in indexer api socket explorer; do echo "$s $(service_state "$s")"; done ;;\n'
            b'start) cat "$QASPA_HOME/bundle/marker" >>"$QASPA_HOME/pilot-start"\n'
            b'    [ -z "${STUB_START_FAIL:-}" ] || { start_service indexer "$QASPA_HOME" "$B/services/bin/api" 300\n'
            b'        echo "API /ready not reached" >&2; exit 1; } ;;\n'
            b'esac\n')
    # RUNBOOK.md of the installed bundle: a `backup` stand-in that records which bundle was installed when it ran
    RUNBOOK = (b"<!-- step: backup -->\n```bash\n"
               b'[ -z "${STUB_BACKUP_FAIL:-}" ] || exit 1\n'
               b'cat "$QASPA_HOME/bundle/marker" >>"$QASPA_HOME/backup-ran"\n'
               + step(HERE / "RUNBOOK.md", "backup").encode() + b"```\n")

    @staticmethod
    def manifest(schema):
        return (f'{{"db_schema": {{"version": {schema}}}, "profile": {{"genesis_hash": "g", "chain_id": "c"}}, '
                f'"source": {{"commit": "{"d" * 40}"}}}}\n').encode()

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.home = self.tmp / "home"
        self.procs = []
        manifest = self.manifest(self.SCHEMA)
        sleep = Path(shutil.which("sleep")).read_bytes()
        installed = {
            "services/release-bundle/ops.sh": (HERE / "ops.sh").read_bytes(),
            "services/release-bundle/pgconn.py": (HERE / "pgconn.py").read_bytes(),
            "services/release-bundle/pilot.sh": self.STUB,
            "services/release-bundle/RUNBOOK.md": self.RUNBOOK,
            "release-manifest.json": manifest,
            "built-cli/kaspad": sleep,
            "services/bin/api": sleep,
            "services/indexer/requirements.txt": b"",
            "services/socket/requirements.txt": b"",
            "services/explorer/package.json": b"{}\n",
            "marker": b"A\n",
        }
        for name, data in installed.items():
            (self.home / "bundle" / name).parent.mkdir(parents=True, exist_ok=True)
            (self.home / "bundle" / name).write_bytes(data)
        for name in ("built-cli/kaspad", "services/bin/api"):
            (self.home / "bundle" / name).chmod(0o755)
        stubs = [self.home / "venv-indexer/bin/pip", self.home / "venv-socket/bin/pip", self.tmp / "bin/npm"]
        for stub in stubs:
            stub.parent.mkdir(parents=True, exist_ok=True)
            stub.write_text("#!/bin/sh\nexit 0\n")
            stub.chmod(0o755)
        # The installed layout is created by RUNBOOK.md install, before its backup/update steps.
        (self.home / "backups").mkdir()
        (self.home / "live-schema").write_text(f"{self.SCHEMA}\n")
        (self.home / "services.env").write_text("DATABASE_URL=postgresql://unit-test/disposable\n")
        # Native PostgreSQL snapshot semantics are covered separately below/CI. These process-boundary tests
        # use explicit command stand-ins so they can prove backup/readability/identity failure blocks a rename.
        pg_stub = textwrap.dedent('''\
            #!/usr/bin/env python3.11
            import os, sys
            from pathlib import Path
            tool = Path(sys.argv[0]).name
            home = Path(os.environ["QASPA_HOME"])
            with (home / "backup-calls").open("a") as log:
                log.write(tool + " " + " ".join(sys.argv[1:]) + "\\n")
            identity = {"network_name": "qaspa-devnet", "history_start_hash": "genesis",
                        "history_from_genesis": "true", "vspc_last_start_hash": "retained-cursor"}
            if "--version" in sys.argv:
                print(tool + " (PostgreSQL) 16.0")
            elif tool == "pg_dump":
                if os.getenv("UNIT_BACKUP_FAILURE") == "dump":
                    sys.exit("unit fixture: dump failed")
                target = next(a.split("=", 1)[1] for a in sys.argv if a.startswith("--file="))
                Path(target).write_bytes(b"unit test archive stand-in; not a PostgreSQL dump")
            elif tool == "pg_restore":
                assert Path(sys.argv[-1]).is_file()
                if "--list" in sys.argv:
                    if os.getenv("UNIT_BACKUP_FAILURE") == "readability":
                        sys.exit("unit fixture: unreadable archive")
                    print("TABLE DATA public vars")
                else:
                    print("COPY public.vars (key, value) FROM stdin;")
                    for key, value in sorted(identity.items()):
                        print(key + "\\t" + value)
                    print("\\\\.")
            elif tool == "psql":
                if any("max(version_id)" in a for a in sys.argv):
                    print((home / "live-schema").read_text().strip())
                elif "SHOW server_version_num" in sys.argv:
                    print(160000)
                else:
                    if os.getenv("UNIT_BACKUP_FAILURE") == "identity":
                        identity["vspc_last_start_hash"] = "wrong-cursor"
                    print("\\n".join(key + "=" + value for key, value in sorted(identity.items())))
            elif tool == "curl":
                print('{"status": "unit-test-only"}')
            else:
                raise AssertionError(tool)
            ''')
        for tool in ("pg_dump", "pg_restore", "psql", "curl"):
            stub = self.tmp / "bin" / tool
            stub.write_text(pg_stub)
            stub.chmod(0o755)
        self.env = {**os.environ, "QASPA_HOME": str(self.home), "NEW_COMMIT": self.COMMIT, "PATH": f"{self.tmp / 'bin'}:{os.environ['PATH']}"}
        # the Services' own api runs from the bundle and is stopped by the update itself
        self.candidate(self.SCHEMA)
        r = self.ops('mkdir -p "$RUN" "$LOGS"; start_service api "$QASPA_HOME" "$B/services/bin/api" 300')
        self.assertEqual(r.returncode, 0, r.stderr)
        self.api = int((self.home / "run" / "api.pid").read_text())

    def candidate(self, schema):
        """The bundle B to update to, with db_schema.version `schema`; NEW_BUNDLE_TAR and NEW_SEAL name it."""
        files, seal = sealed({
            "services/release-bundle/release.py": b"pass\n",  # the verifier stand-in
            "services/release-bundle/ops.sh": (HERE / "ops.sh").read_bytes(),
            "services/release-bundle/pgconn.py": (HERE / "pgconn.py").read_bytes(),
            "services/release-bundle/pilot.sh": self.STUB,
            "services/bin/api": Path(shutil.which("sleep")).read_bytes(),
            "services/indexer/requirements.txt": b"",
            "services/socket/requirements.txt": b"",
            "services/explorer/package.json": b"{}\n",
            "release-manifest.json": self.manifest(schema),
            "marker": b"B\n",
        })
        self.tar = self.tmp / f"b-{schema}.tar"
        make_tar(self.tar, files)
        self.env.update(NEW_BUNDLE_TAR=str(self.tar), NEW_SEAL=seal)

    def tearDown(self):
        for p in self.procs:
            p.kill()
            p.wait()
        # Use the same identity-bound pidfd stop as the runbook; the numeric PID may already have exited.
        r = self.ops("stop_service api 10")
        subprocess.run(["chmod", "-R", "u+w", str(self.tmp)])
        shutil.rmtree(self.tmp, ignore_errors=True)
        self.assertEqual(r.returncode, 0, r.stderr)

    def ops(self, script):
        script = f'. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"; {script}'
        return subprocess.run(["bash", "-euo", "pipefail", "-c", script], env=self.env, capture_output=True, text=True,
                              timeout=60)

    def node(self, binary):
        p = subprocess.Popen([str(binary), "300"])
        self.procs.append(p)
        for _ in range(100):  # until the exec has happened
            if os.path.realpath(f"/proc/{p.pid}/exe") == str(binary.resolve()):
                return p
            time.sleep(0.05)
        self.fail("the dummy node did not start")

    def update(self):
        # a human's interactive shell: no set -e; the block establishes its own
        return subprocess.run(["bash", "-c", step(HERE / "PILOT.md", "update")], env=self.env, capture_output=True,
                              text=True, timeout=120)

    def test_update_refuses_while_a_node_runs_from_inside_the_bundle(self):
        node = self.node(self.home / "bundle" / "built-cli" / "kaspad")
        before = sorted(str(p.relative_to(self.home)) for p in self.home.rglob("*"))
        r = self.update()
        self.assertNotEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn(f"update refused: pid {node.pid} runs {(self.home / 'bundle/built-cli/kaspad').resolve()}",
                      r.stderr)
        self.assertIn("binary_dir", r.stderr)
        self.assertNotIn(f"pid {self.api} ", r.stderr, "the Services' own api was reported")
        self.assertIsNone(node.poll())
        self.assertEqual(self.ops("service_state api").stdout.strip(), "running", "the services were stopped")
        self.assertEqual((self.home / "bundle" / "marker").read_text(), "A\n")
        self.assertEqual(sorted(str(p.relative_to(self.home)) for p in self.home.rglob("*")), before)
        # pilot.sh status warns about the same process
        r = self.ops("bundle_processes")
        self.assertIn(f"{node.pid} ", r.stdout)
        self.assertNotIn(f"{self.api} ", r.stdout)

    def test_update_refuses_a_node_launched_after_the_initial_guard(self):
        # Pause the literal update in its stop step, after verification and the initial process scan.
        pilot = self.home / "bundle/services/release-bundle/pilot.sh"
        pilot.write_bytes(self.STUB.replace(
            b'    for s in explorer socket api indexer; do stop_service "$s" 10 || exit 1; done ;;',
            b'    stop_service api 10 || exit $?; touch "$QASPA_HOME/update-stopped"; '
            b'for i in $(seq 1 600); do [ ! -e "$QASPA_HOME/continue-update" ] || exit 0; '
            b'sleep 0.05; done; exit 1 ;;'))
        update = subprocess.Popen(["bash", "-c", step(HERE / "PILOT.md", "update")],
                                  env=self.env, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
        try:
            for _ in range(600):
                if (self.home / "update-stopped").exists():
                    break
                if update.poll() is not None:
                    self.fail("update exited before reaching the stop barrier")
                time.sleep(0.05)
            else:
                self.fail("update did not reach the stop barrier")
            node = self.node(self.home / "bundle/built-cli/kaspad")
        finally:
            (self.home / "continue-update").touch()
            try:
                stdout, stderr = update.communicate(timeout=60)
            except subprocess.TimeoutExpired:
                update.kill()
                update.communicate()
                raise
        self.assertNotEqual(update.returncode, 0, stdout + stderr)
        self.assertIn(f"update refused: pid {node.pid} runs", stderr)
        self.assertIn("Services stop already ran", stderr)
        self.assertEqual((self.home / "bundle/marker").read_text(), "A\n")
        self.assertEqual((self.home / "bundle.next/marker").read_text(), "B\n")
        self.assertFalse(list(self.home.glob("bundle.prev-*")))
        self.assertFalse((self.home / "pilot-start").exists())
        self.assertEqual(self.ops("service_state api").stdout.strip(), "stopped")
        self.assertIsNone(node.poll())
        self.assertEqual(os.path.realpath(f"/proc/{node.pid}/exe"),
                         str((self.home / "bundle/built-cli/kaspad").resolve()))

    def test_update_proceeds_under_a_node_running_from_outside_the_bundle(self):
        binary = self.tmp / "node-bin" / self.COMMIT / "kaspad"
        binary.parent.mkdir(parents=True)
        shutil.copy(self.home / "bundle" / "built-cli" / "kaspad", binary)
        node = self.node(binary)
        r = self.update()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual((self.home / "bundle" / "marker").read_text(), "B\n")
        self.assertEqual(len(list(self.home.glob("bundle.prev-*"))), 1)
        self.assertEqual((self.home / "pilot-start").read_text(), "B\n")
        self.assertEqual((self.home / "backup-ran").read_text(), "A\n", "no backup of the installed instance")
        self.assertEqual(self.ops("service_state api").stdout.strip(), "stopped")
        self.assertTrue((self.home / "backups/latest.dump").is_file())
        self.assertIn("vspc_last_start_hash=retained-cursor",
                      (self.home / "backups/latest-identity.txt").read_text())
        calls = (self.home / "backup-calls").read_text()
        self.assertIn("pg_dump --format=custom", calls)
        self.assertIn("pg_restore --list", calls)
        self.assertIsNone(node.poll(), "the update stopped the node")
        self.assertEqual(os.path.realpath(f"/proc/{node.pid}/exe"), str(binary.resolve()))
        # bundle.installed names B, written by B's own helpers after the swap
        record = (self.home / "bundle.installed").read_text()
        self.assertIn(f"seal={self.env['NEW_SEAL']}\ncommit={self.COMMIT}\n", record)

    def test_update_backup_failures_leave_the_installed_release_in_place(self):
        for failure in ("dump", "readability", "identity"):
            with self.subTest(failure=failure):
                self.env["UNIT_BACKUP_FAILURE"] = failure
                r = self.update()
                self.assertNotEqual(r.returncode, 0, r.stdout + r.stderr)
                self.assertEqual((self.home / "bundle/marker").read_text(), "A\n")
                self.assertEqual((self.home / "bundle.next/marker").read_text(), "B\n")
                self.assertFalse(list(self.home.glob("bundle.prev-*")))
                self.assertFalse((self.home / "pilot-start").exists())
                self.assertEqual(self.ops("service_state api").stdout.strip(), "stopped")
                subprocess.run(["chmod", "-R", "u+w", str(self.home / "bundle.next")], check=True)
                shutil.rmtree(self.home / "bundle.next")

    def test_interrupted_placement_retains_backup_and_release_without_stopping_the_node(self):
        """Placement/retry boundary only; the native rehearsal also restores the actual PostgreSQL backup."""
        binary = self.tmp / "node-bin" / self.COMMIT / "kaspad"
        binary.parent.mkdir(parents=True)
        shutil.copy(self.home / "bundle/built-cli/kaspad", binary)
        node = self.node(binary)
        script = step(HERE / "PILOT.md", "update")
        point = "# Candidate placed; dependency changes and Services restart have not begun.\n"
        self.assertEqual(script.count(point), 1)
        r = subprocess.run(["bash", "-euo", "pipefail", "-c",
                            script.replace(point, point + 'kill -KILL "$BASHPID"\n')], env=self.env,
                           capture_output=True, text=True, timeout=120)
        self.assertEqual(r.returncode, 137, r.stdout + r.stderr)
        self.assertEqual((self.home / "bundle/marker").read_text(), "B\n")
        previous, = self.home.glob("bundle.prev-*")
        self.assertEqual((previous / "marker").read_text(), "A\n")
        self.assertTrue((self.home / "backups/latest.dump").is_file())
        self.assertFalse((self.home / "pilot-start").exists())
        self.assertEqual(self.ops("service_state api").stdout.strip(), "stopped")
        self.assertIsNone(node.poll())
        (self.home / "bundle").rename(self.home / "bundle.interrupted")
        previous.rename(self.home / "bundle")
        r = self.update()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual((self.home / "bundle/marker").read_text(), "B\n")
        self.assertIsNone(node.poll())
        self.assertEqual(os.path.realpath(f"/proc/{node.pid}/exe"), str(binary.resolve()))

    def assert_refused_before_stop(self, r, message):
        self.assertNotEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn(message, r.stderr)
        self.assertEqual(self.ops("service_state api").stdout.strip(), "running", "the services were stopped")
        self.assertEqual((self.home / "bundle" / "marker").read_text(), "A\n")
        self.assertFalse(list(self.home.glob("bundle.prev-*")))
        self.assertFalse((self.home / "pilot-start").exists())
        self.assertFalse((self.home / "backup-ran").exists())

    def test_update_refuses_another_db_schema_before_stopping_the_services(self):
        """Same schema only: a newer candidate (no qualified migration path yet) and a downgrade are both refused."""
        for schema in (self.SCHEMA + 1, self.SCHEMA - 1):
            with self.subTest(candidate_schema=schema):
                self.candidate(schema)
                r = self.update()
                self.assert_refused_before_stop(r, f"not compatible: db_schema {self.SCHEMA} -> {schema}")
                subprocess.run(["chmod", "-R", "u+w", str(self.home / "bundle.next")])
                shutil.rmtree(self.home / "bundle.next")  # the documented cleanup of a refused candidate

    def test_update_refuses_a_live_database_at_another_schema_before_stopping_the_services(self):
        for live in (str(self.SCHEMA + 1), str(self.SCHEMA - 1), ""):
            with self.subTest(live_schema=live):
                (self.home / "live-schema").write_text(f"{live}\n")
                r = self.update()
                self.assert_refused_before_stop(r, "nothing stopped")
                self.assertIn(f"has schema {live or 'none'}, the bundles have {self.SCHEMA}", r.stderr)
                subprocess.run(["chmod", "-R", "u+w", str(self.home / "bundle.next")])
                shutil.rmtree(self.home / "bundle.next")

    def test_update_swaps_nothing_when_the_backup_fails(self):
        self.env["STUB_BACKUP_FAIL"] = "1"
        r = self.update()
        self.assertNotEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("update refused: the backup failed", r.stderr)
        self.assertEqual((self.home / "bundle" / "marker").read_text(), "A\n")
        self.assertFalse(list(self.home.glob("bundle.prev-*")))
        self.assertFalse((self.home / "pilot-start").exists())

    def rollback(self):
        return subprocess.run(["bash", "-c", step(HERE / "PILOT.md", "rollback")], env=self.env, capture_output=True,
                              text=True, timeout=120)

    def failed_start_after_the_indexer(self):
        """The literal update with a candidate whose start launches the indexer and then fails: the indexer runs on."""
        self.env["STUB_START_FAIL"] = "1"
        r = self.update()
        del self.env["STUB_START_FAIL"]
        self.assertNotEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("run the rollback step", r.stderr)
        self.assertEqual((self.home / "bundle/marker").read_text(), "B\n")
        self.assertEqual(self.ops("service_state indexer").stdout.strip(), "running", "PILOT.md: may still run")
        pid = int((self.home / "run/indexer.pid").read_text())
        self.addCleanup(subprocess.run, ["kill", "-KILL", str(pid)], capture_output=True)
        self.assertEqual(os.path.realpath(f"/proc/{pid}/exe"), str((self.home / "bundle/services/bin/api").resolve()))
        return pid

    def test_rollback_after_a_partial_start_stops_the_candidate_services_before_renaming_back(self):
        """PILOT.md `rollback`: a start that failed after the indexer started leaves it running from the candidate.
        The rollback observes status, stops it (verified), then returns to the previous bundle and starts it."""
        pid = self.failed_start_after_the_indexer()
        r = self.rollback()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("indexer running", r.stdout, "status was not observed before the stop")
        self.assertFalse(Path(f"/proc/{pid}").exists() and
                         Path(f"/proc/{pid}/stat").read_text().rsplit(") ", 1)[1][0] not in "ZX",
                         "the candidate indexer still runs")
        self.assertEqual(self.ops("service_state indexer").stdout.strip(), "stopped")
        # stopped with the candidate installed (update stop: A; rollback stop: B), then renamed back and started
        self.assertEqual((self.home / "pilot-stop").read_text(), "A\nB\n")
        self.assertEqual((self.home / "pilot-start").read_text(), "B\nA\n")
        self.assertEqual((self.home / "bundle/marker").read_text(), "A\n")
        failed = [p for p in self.home.glob("bundle.failed-*") if p.is_dir()]
        self.assertEqual(len(failed), 1)
        self.assertEqual((failed[0] / "marker").read_text(), "B\n")
        self.assertFalse(list(self.home.glob("bundle.prev-*")))
        # bundle.installed went with its bundle: B's record beside the failed candidate; A (installed before such
        # records) has none, so verify_installed asks for INSTALLED_SEAL rather than trusting B's
        self.assertIn(f"commit={self.COMMIT}", Path(f"{failed[0]}.installed").read_text())
        self.assertFalse((self.home / "bundle.installed").exists())

    def test_rollback_refuses_to_rename_back_until_every_candidate_service_is_verifiably_stopped(self):
        pid = self.failed_start_after_the_indexer()
        identity = self.home / "run/indexer.id"
        record = identity.read_text()
        identity.unlink()  # a live pid this instance cannot verify: never signalled, so never confirmed stopped
        r = self.rollback()
        self.assertNotEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("rollback refused: pilot.sh stop failed", r.stderr)
        self.assertTrue(Path(f"/proc/{pid}").exists(), "an unverified process was signalled")
        self.assertEqual((self.home / "bundle/marker").read_text(), "B\n")
        self.assertEqual(len(list(self.home.glob("bundle.prev-*"))), 1)
        self.assertFalse(list(self.home.glob("bundle.failed-*")))
        self.assertEqual((self.home / "pilot-start").read_text(), "B\n")
        # same-schema boundary: a live database at another schema than the previous bundle's is refused after the
        # verified stop, before anything is moved
        identity.write_text(record)
        (self.home / "live-schema").write_text(f"{self.SCHEMA + 1}\n")
        r = self.rollback()
        self.assertNotEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn(f"the service database has schema {self.SCHEMA + 1}", r.stderr)
        self.assertEqual(self.ops("service_state indexer").stdout.strip(), "stopped")
        self.assertEqual((self.home / "bundle/marker").read_text(), "B\n")
        self.assertEqual(len(list(self.home.glob("bundle.prev-*"))), 1)
        self.assertFalse(list(self.home.glob("bundle.failed-*")))
        self.assertEqual((self.home / "pilot-start").read_text(), "B\n")

    def test_runbook_step_runs_the_documented_block(self):
        """ops.sh runbook_step extracts exactly the block that rehearse.sh and these tests extract."""
        shutil.copy(HERE / "RUNBOOK.md", self.home / "bundle/services/release-bundle/RUNBOOK.md")
        r = self.ops('bash() { cat "$3"; }; runbook_step backup')  # what it would run
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(r.stdout, step(HERE / "RUNBOOK.md", "backup"))
        r = self.ops("runbook_step no-such-step")
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("RUNBOOK.md has no single step no-such-step", r.stderr)

    def test_pilot_harness_runs_the_miner_only_from_a_verified_node_bin(self):
        """The CI stand-in for the C/N launcher follows PILOT.md: binary_dir is the node-bin directory, never the bundle."""
        harness = self.home / "bundle/services/release-bundle/pilot_harness.sh"
        shutil.copy(HERE / "pilot_harness.sh", harness)
        (self.home / "pilot.env").write_text("PILOT_MINER_THREADS=2\nPILOT_MINER_TARGET_BPS=0.2\n"
                                             "PILOT_HARNESS_RAM_SCALE=0.2\n")
        python = self.home / "venv-indexer/bin/python"
        python.symlink_to(shutil.which("python3.11"))
        source = self.tmp / "observer-source"
        launcher = source / "testnet/pilot/pilot.py"
        launcher.parent.mkdir(parents=True)
        delegated = self.home / "launcher-call.json"
        launcher.write_text("import json, pathlib, sys\n" +
                            f"pathlib.Path({str(delegated)!r}).write_text(json.dumps(sys.argv[1:]))\n")
        placed = self.home / "node-bin" / self.COMMIT

        def miner_start(**env):
            return subprocess.run(["bash", str(harness), "miner-start", "payout-1", "payout-2"],
                                  env={**self.env, "PILOT_SOURCE_REPO": str(source), **env},
                                  capture_output=True, text=True, timeout=60)

        r = miner_start()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("sealed external node-bin directory required", r.stderr)
        r = miner_start(PILOT_BINARY_DIR=str(self.home / "bundle/built-cli"))
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("is inside the Services bundle", r.stderr)
        placed.mkdir(parents=True)
        (placed / "miner-agent").write_bytes(b"sealed fixture, never executed by this unit test")
        (placed / "SHA256SUMS").write_text(f"{hashlib.sha256(b'other').hexdigest()}  miner-agent\n")
        r = miner_start(PILOT_BINARY_DIR=str(placed))
        self.assertNotEqual(r.returncode, 0)
        self.assertFalse(delegated.exists(), "unverified binaries reached the real-launcher boundary")
        self.assertFalse((self.home / "pilot.json").exists())
        digest = hashlib.sha256((placed / "miner-agent").read_bytes()).hexdigest()
        (placed / "SHA256SUMS").write_text(f"{digest}  miner-agent\n")
        r = miner_start(PILOT_BINARY_DIR=str(placed))
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        import json
        self.assertEqual(json.loads(delegated.read_text()), ["--home", str(self.home), "miner", "start", "--count", "2"])
        config = json.loads((self.home / "pilot.json").read_text())
        self.assertEqual(config["binary_dir"], str(placed.resolve()))
        self.assertEqual(config["payout_addresses"], ["payout-1", "payout-2"])
        self.assertEqual(config["miner_count"], 2)

    def test_pilot_rehearsal_updates_two_revisions_under_real_launcher_processes(self):
        rehearsal = (HERE / "pilot_rehearse.sh").read_text()
        harness = (HERE / "pilot_harness.sh").read_text()
        self.assertNotIn("start_service", harness, "node lifecycle must stay in the actual launcher")
        self.assertIn("testnet/pilot/pilot.py", harness)
        self.assertIn('step node-bin "$here/PILOT.md"', rehearsal)
        self.assertIn('step update "$here/PILOT.md"', rehearsal)
        self.assertIn('H identities | diff "$ev/processes-before-update.json" -', rehearsal)
        self.assertIn('A and B must be different source revisions', rehearsal)
        # pilot.sh status prints the warning from the one services report (doctor plan 2.7)
        self.assertIn("from inside the Services bundle", (HERE / "services_report.py").read_text())

    def test_node_bin_places_verified_read_only_binaries_outside_the_bundle(self):
        files, seal = sealed({f"built-cli/{n}": n.encode() * 3 for n in ("kaspad", "miner-agent", "kaspa-cli")}
                             | {"source.txt": f"{self.COMMIT}\n".encode(), "other": b"x"})
        source = self.tmp / "verified"
        for name, data in files.items():
            (source / name).parent.mkdir(parents=True, exist_ok=True)
            (source / name).write_bytes(data)
        env = {**self.env, "NODE_BUNDLE": str(source), "QASPA_EXPECT_SEAL": seal, "QASPA_EXPECT_COMMIT": self.COMMIT}

        def run():
            return subprocess.run(["bash", "-c", step(HERE / "PILOT.md", "node-bin")], env=env, capture_output=True,
                                  text=True, timeout=60)

        r = run()
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        placed = self.home / "node-bin" / self.COMMIT
        self.assertIn(f"binary_dir: {placed}", r.stdout)
        self.assertEqual(sorted(p.name for p in placed.iterdir()), ["SHA256SUMS", "kaspa-cli", "kaspad", "miner-agent"])
        self.assertEqual((placed / "kaspad").read_bytes(), b"kaspad" * 3)
        self.assertEqual(oct(placed.stat().st_mode & 0o777), "0o555")
        self.assertEqual(oct((placed / "kaspad").stat().st_mode & 0o777), "0o555")
        self.assertIn("  kaspad\n", (placed / "SHA256SUMS").read_text())
        r = run()
        self.assertNotEqual(r.returncode, 0)
        self.assertIn("never rewritten", r.stderr)
        # a binary that differs from the seal: nothing placed
        env["QASPA_EXPECT_COMMIT"] = "e" * 40
        (source / "built-cli" / "kaspad").write_bytes(b"patched")
        r = run()
        self.assertNotEqual(r.returncode, 0)
        self.assertEqual(sorted(p.name for p in (self.home / "node-bin").iterdir()), [self.COMMIT])


@unittest.skipUnless(LINUX and shutil.which("curl") and shutil.which("pgrep"), "Linux with curl and pgrep required")
class WaitUntilBoundsEachProbe(unittest.TestCase):
    """ops.sh wait_until: a probe that never returns (a listener that accepts and stays silent, a stuck function)
    is ended at the deadline with its children; before, the first attempt could block past the advertised timeout."""

    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        self.env = {**os.environ, "QASPA_HOME": str(self.home)}

    def tearDown(self):
        shutil.rmtree(self.home, ignore_errors=True)

    def ops(self, script, timeout=60):
        start = time.monotonic()
        r = subprocess.run(["bash", "-euo", "pipefail", "-c", f'. "{HERE / "ops.sh"}"; {script}'], env=self.env,
                           capture_output=True, text=True, timeout=timeout)
        return r, time.monotonic() - start

    def test_silent_listener_times_out_on_time(self):
        import socket
        listener = socket.socket()
        self.addCleanup(listener.close)
        listener.bind(("127.0.0.1", 0))
        listener.listen(8)  # accepts connections (kernel backlog) but never sends a byte
        r, took = self.ops(f'wait_until 2 "silent" curl -fsS http://127.0.0.1:{listener.getsockname()[1]}/')
        self.assertEqual(r.returncode, 1, r.stderr)
        self.assertIn("timeout after 2s waiting for silent", r.stderr)
        self.assertLess(took, 6)

    def test_stuck_function_probe_is_ended_with_its_children(self):
        inner = self.home / "inner.pid"
        r, took = self.ops(f'stuck() {{ (sh -c \'echo $$ >"$0"; exec sleep 300\' "{inner}"); }}; wait_until 2 stuck stuck')
        self.assertEqual(r.returncode, 1, r.stderr)
        self.assertLess(took, 6)
        pid = int(inner.read_text())
        for _ in range(50):
            if not Path(f"/proc/{pid}").exists():
                break
            time.sleep(0.1)
        self.assertFalse(Path(f"/proc/{pid}").exists(), "the probe's child outlived wait_until")

    def test_probe_that_ignores_sigterm_is_ended_within_a_bounded_grace(self):
        """A non-cooperative probe (it and its child ignore SIGTERM; the child keeps forking) is ended with SIGKILL
        after kill_tree's grace period. Before, wait_until sent SIGTERM and then waited for it without bound. A
        sibling of the probe in the same process group (started by the same shell) is never signalled."""
        inner, sibling = self.home / "inner.pid", self.home / "sibling.pid"
        script = (f'sleep 300 >/dev/null 2>&1 & echo $! >"{sibling}"; '
                  f'stubborn() {{ trap "" TERM; sh -c \'trap "" TERM; echo $$ >"$0"; while :; do sleep 1; done\' '
                  f'"{inner}"; }}; wait_until 2 stubborn stubborn')
        try:
            r, took = self.ops(script, timeout=30)
        except subprocess.TimeoutExpired:
            r = None
        sibling_pid = int(sibling.read_text())
        self.addCleanup(subprocess.run, ["kill", str(sibling_pid)], capture_output=True)
        inner_pid = int(inner.read_text())
        self.addCleanup(subprocess.run, ["kill", "-KILL", str(inner_pid)], capture_output=True)
        self.assertIsNotNone(r, "wait_until blocked past its deadline on a probe that ignores SIGTERM")
        self.assertEqual(r.returncode, 1, r.stderr)
        self.assertIn("timeout after 2s waiting for stubborn", r.stderr)
        self.assertLess(took, 2 + 5 + 4, "deadline + kill_tree grace + margin")
        for _ in range(50):
            if not Path(f"/proc/{inner_pid}").exists():
                break
            time.sleep(0.1)
        self.assertFalse(Path(f"/proc/{inner_pid}").exists(), "the probe's child outlived wait_until")
        # the sibling is alive and was neither stopped nor killed
        state = Path(f"/proc/{sibling_pid}/stat").read_text().rsplit(") ", 1)[1].split()[0]
        self.assertEqual(state, "S", "an unrelated process was signalled")

    def test_probe_that_succeeds_later_returns_at_once(self):
        r, took = self.ops(f'n=0; probe() {{ echo x >>"$QASPA_HOME/tries"; [ "$(wc -l <"$QASPA_HOME/tries")" -ge 3 ]; }}; '
                           'wait_until 30 "third try" probe')
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(len((self.home / "tries").read_text().splitlines()), 3)
        self.assertLess(took, 10)


class InstallResolvesEveryBundledExecutable(unittest.TestCase):
    """RUNBOOK.md `install`: the shared libraries of every ELF in the bundle resolve on the host, and a missing one
    stops the step. Before (G7), the loop left out services/bin/api and the Rust writer services/bin/qaspa-indexer
    (libssl.so.3), and its `! ldd ... | grep` lines are exempt from errexit, so a missing library of any executable
    but the last one printed `not found` and the step still succeeded."""

    def run_check(self, missing):
        """The step's library loop, with an `ldd` that reports `missing` (a bundle path) as unresolved."""
        text = step(HERE / "RUNBOOK.md", "install")
        loop = text[text.index("for bin in"):]
        tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, tmp, ignore_errors=True)
        for _, path, kind, *_ in release.COMPONENTS:
            if kind == "elf":
                (tmp / "bundle" / path).parent.mkdir(parents=True, exist_ok=True)
                (tmp / "bundle" / path).write_bytes(b"")
        (tmp / "ldd").write_text(f'#!/bin/bash\necho "$1" >>"$(dirname "$0")/seen"\ncase "$1" in */{missing}) echo "libssl.so.3 => not found"; exit 1;; '
                                 '*) echo "libc.so.6 => /lib/libc.so.6";; esac\n')
        (tmp / "ldd").chmod(0o755)
        r = subprocess.run(["bash", "--norc", "-euo", "pipefail", "-c", loop],
                           env={**os.environ, "PATH": f"{tmp}:{os.environ['PATH']}", "B": str(tmp / "bundle")},
                           capture_output=True, text=True, timeout=30)
        seen = (tmp / "seen").read_text().split() if (tmp / "seen").exists() else []
        return r, seen

    def test_every_elf_component_is_checked(self):
        _, seen = self.run_check("none")
        elves = [path for _, path, kind, *_ in release.COMPONENTS if kind == "elf"]
        self.assertEqual(sorted(s.split("/bundle/", 1)[1] for s in seen), sorted(elves))

    def test_a_missing_library_of_any_executable_fails_the_step(self):
        for _, path, kind, *_ in release.COMPONENTS:
            if kind == "elf":
                with self.subTest(path):
                    r, _ = self.run_check(path)
                    self.assertNotEqual(r.returncode, 0, r.stdout)
                    self.assertIn(f"{path}: a shared library is missing", r.stderr)
        r, _ = self.run_check("none")
        self.assertEqual(r.returncode, 0, r.stderr)


class ServicesEnvAloneNamesTheDatabase(unittest.TestCase):
    """ops.sh load_services_env: an SQL_URI or DATABASE_URL exported by the operator's shell must not survive when
    services.env does not set it. Before, an inherited SQL_URI=B with DATABASE_URL=A in the file passed file-only
    preflight (A) while the indexer, which prefers SQL_URI, opened B and the API opened A."""

    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home, ignore_errors=True)

    def load(self, services_env):
        (self.home / "services.env").write_text(services_env)
        env = {**os.environ, "QASPA_HOME": str(self.home), "SQL_URI": "postgresql://inherited/b",
               "DATABASE_URL": "postgresql://inherited/c"}
        r = subprocess.run(["bash", "-euo", "pipefail", "-c", f'. "{HERE / "ops.sh"}"; load_services_env; '
                            'bash -c \'echo "${DATABASE_URL-unset} ${SQL_URI-unset}"\''],
                           env=env, capture_output=True, text=True, timeout=30)
        self.assertEqual(r.returncode, 0, r.stderr)
        return r.stdout.strip()

    def test_inherited_database_urls_are_dropped(self):
        self.assertEqual(self.load('DATABASE_URL="postgresql://file/a"\n'), "postgresql://file/a unset")

    def test_urls_set_by_the_file_are_kept(self):
        self.assertEqual(self.load('DATABASE_URL="postgresql://file/a"\nSQL_URI="postgresql://file/a"\n'),
                         "postgresql://file/a postgresql://file/a")


class DatabaseUrlsAreWrittenLiterally(unittest.TestCase):
    """RUNBOOK.md `configure` and `restore` write the database URL into an env file that bash sources and preflight
    parses. Before, `sed s|...|$URL|` turned `&` into the matched text and broke on `|`, and an unquoted `&` or `;`
    ran as shell syntax when the file was sourced. Executed literally, with stand-ins for the tools around them."""
    URL = "postgresql://qaspa:p%40ss&w|rd;x@127.0.0.1:5432/qaspa?sslmode=disable&application_name=qaspa"
    RESTORE = URL.replace("/qaspa?", "/qaspa_restored?")

    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        installed = self.home / "bundle" / "services" / "release-bundle"
        installed.mkdir(parents=True)
        (self.home / "bundle/genesis.json").write_text('{"profile":"pq-devnet-1"}')
        for name in ("ops.sh", "pgconn.py", "services.env.example", "qualification.env.example", "preflight.py"):
            shutil.copy(HERE / name, installed / name)
        (self.home / "backups").mkdir()
        (self.home / "backups" / "latest-identity.txt").write_text("")
        (self.home / "backups" / "latest.dump").write_text("")
        bin_dir, venv = self.home / "bin", self.home / "venv-indexer" / "bin"
        bin_dir.mkdir()
        venv.mkdir(parents=True)
        stubs = {
            venv / "python": f'#!/bin/sh\nprintf "%s\\n" "$@" >"{self.home}/preflight.args"\n',  # preflight stand-in
            # the PostgreSQL tools of a server 15; restore's identity query returns nothing (empty receipt above)
            bin_dir / "psql": '#!/bin/sh\ncase "$*" in *server_version_num*) echo 150000 ;; esac\n',
            bin_dir / "pg_dump": '#!/bin/sh\necho "pg_dump (PostgreSQL) 15.1"\n',
            bin_dir / "pg_restore": '#!/bin/sh\n[ "$1" = --version ] && echo "pg_restore (PostgreSQL) 15.1"; exit 0\n',
        }
        for path, text in stubs.items():
            path.write_text(text)
            path.chmod(0o755)
        self.env = {**os.environ, "QASPA_HOME": str(self.home), "PATH": f"{bin_dir}:{os.environ['PATH']}",
                    "QASPA_DATABASE_URL": self.URL, "QASPA_RESTORE_DATABASE_URL": self.RESTORE}

    def tearDown(self):
        shutil.rmtree(self.home, ignore_errors=True)

    def run_step(self, name):
        return subprocess.run(["bash", "-euo", "pipefail", "-c", step(HERE / "RUNBOOK.md", name)], env=self.env,
                              capture_output=True, text=True, timeout=60)

    def read_back(self, env_file):
        """(DATABASE_URL, SQL_URI) as bash sources the file, and as preflight.py parses it."""
        sourced = subprocess.run(["bash", "-c", f'set -a; . "{env_file}"; set +a; printf "%s\\n%s" '
                                                '"$DATABASE_URL" "$SQL_URI"'],
                                 capture_output=True, text=True, timeout=60, check=True).stdout.split("\n")
        import preflight  # this directory is on the import path, as for test_preflight.py
        parsed = preflight.read_env(env_file)[0]
        return tuple(sourced), (parsed["DATABASE_URL"], parsed["SQL_URI"])

    def test_configure_and_restore_keep_ampersand_and_pipe_in_the_url(self):
        r = self.run_step("configure")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(self.read_back(self.home / "services.env"), ((self.URL, self.URL), (self.URL, self.URL)))
        self.assertEqual(oct((self.home / "services.env").stat().st_mode & 0o777), "0o600")
        r = self.run_step("restore")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        restored = self.home / "services.restore.env"
        self.assertEqual(self.read_back(restored), ((self.RESTORE, self.RESTORE), (self.RESTORE, self.RESTORE)))
        self.assertIn(str(restored), (self.home / "preflight.args").read_text())  # restore reached preflight
        # everything else is the configured file, unchanged
        strip = lambda f: [l for l in f.read_text().splitlines() if not l.startswith(("DATABASE_URL=", "SQL_URI="))]
        self.assertEqual(strip(restored), strip(self.home / "services.env"))

    def test_configure_uses_the_sealed_qualification_profile(self):
        (self.home / "bundle/genesis.json").write_text('{"profile":"pq-testnet-3"}')
        result = self.run_step("configure")
        self.assertEqual(result.returncode, 0, result.stderr)
        env = (self.home / "services.env").read_text()
        self.assertIn("ADDRESS_PROFILE=pq-testnet-3", env)
        self.assertIn("EXPECTED_NETWORK_NAME=kaspa-testnet-3", env)
        self.assertIn("EXPECTED_GENESIS_HASH=af0a478802aa948613d3037749d34f143d0304bd5143fac4be950469de1007c5", env)
        self.assertIn("KASPAD_HOST_1=127.0.0.1:26213", env)
        self.assertIn("--pq-testnet-3", (self.home / "preflight.args").read_text())

    def test_configure_refuses_a_url_that_double_quotes_would_change(self):
        for bad in ('postgresql://q:pa"ss@h/q', "postgresql://q:pa$HOME@h/q", "postgresql://q:pa`id`@h/q",
                    "postgresql://q:pa\\ss@h/q", ""):
            with self.subTest(url=bad):
                self.env["QASPA_DATABASE_URL"] = bad
                r = self.run_step("configure")
                self.assertNotEqual(r.returncode, 0)
                self.assertIn("percent-encode them; nothing written", r.stderr)
                self.assertFalse((self.home / "services.env").exists())


def psql(url, *sql):
    args = ["psql", url, "-X", "-q", "-tA", "-v", "ON_ERROR_STOP=1"] + [a for q in sql for a in ("-c", q)]
    return subprocess.run(args, capture_output=True, text=True, check=True, timeout=60).stdout.strip()


@unittest.skipUnless(LINUX and DB_URL, "Linux and PREFLIGHT_TEST_DATABASE_URL required")
class HotBackupReceipt(unittest.TestCase):
    """RUNBOOK.md `backup` with the indexer running: acceptance commits a newer cursor right after pg_dump's snapshot
    (simulated by a pg_dump wrapper). `restore` must accept that dump: its receipt is the dump's own checkpoint."""
    def setUp(self):
        self.NAME = "qaspa_hot_backup_" + os.urandom(8).hex() + "_test"
        base = DB_URL.rsplit("/", 1)[0]
        self.url, self.restored = f"{base}/{self.NAME}", f"{base}/{self.NAME}_restored"
        psql(DB_URL, f"CREATE DATABASE {self.NAME}")
        self.addCleanup(psql, DB_URL, f"DROP DATABASE {self.NAME} WITH (FORCE)")
        psql(self.url, "CREATE TABLE vars (key varchar PRIMARY KEY, value text)",
             "INSERT INTO vars VALUES ('network_name', 'pq-devnet-1'), ('history_start_hash', 'genesis'), "
             "('history_from_genesis', 'true'), ('vspc_last_start_hash', 'cursor-at-dump'), ('other', 'x')")
        self.home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home, ignore_errors=True)
        (self.home / "bundle").symlink_to(ROOT)  # ops.sh and preflight.py paths as installed
        (self.home / "services.env").write_text(f"DATABASE_URL={self.url}\nSQL_URI={self.url}\n")
        (self.home / "backups").mkdir()
        bin_dir = self.home / "bin"
        bin_dir.mkdir()
        (bin_dir / "pg_dump").write_text(textwrap.dedent(f"""\
            #!/bin/sh
            "{shutil.which('pg_dump')}" "$@" || exit
            case " $* " in *" --file="*)
                psql "{self.url}" -X -q -v ON_ERROR_STOP=1 \\
                    -c "UPDATE vars SET value = 'cursor-after-dump' WHERE key = 'vspc_last_start_hash'" ;;
            esac
            """))
        venv = self.home / "venv-indexer" / "bin"
        venv.mkdir(parents=True)
        (venv / "python").write_text(f'#!/bin/sh\necho "$@" >"{self.home}/preflight.args"\n')  # preflight stand-in
        for f in (bin_dir / "pg_dump", venv / "python"):
            f.chmod(0o755)
        self.env = {**os.environ, "QASPA_HOME": str(self.home), "PATH": f"{bin_dir}:{os.environ['PATH']}",
                    "QASPA_RESTORE_DATABASE_URL": self.restored}

    def run_step(self, name):
        restored_name = self.NAME + "_restored"
        if name == "restore":
            self.assertEqual(psql(DB_URL, f"SELECT count(*) FROM pg_database WHERE datname = '{restored_name}'"), "0")
        try:
            return subprocess.run(["bash", "-euo", "pipefail", "-c", step(HERE / "RUNBOOK.md", name)], env=self.env,
                                  capture_output=True, text=True, timeout=120)
        finally:
            # The restore may fail after creating its uniquely named database.
            if name == "restore" and psql(DB_URL, f"SELECT count(*) FROM pg_database WHERE datname = '{restored_name}'") == "1":
                self.addCleanup(psql, DB_URL, f"DROP DATABASE {restored_name} WITH (FORCE)")

    def test_backup_while_acceptance_advances_restores_at_the_dump_checkpoint(self):
        r = self.run_step("backup")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(psql(self.url, "SELECT value FROM vars WHERE key = 'vspc_last_start_hash'"),
                         "cursor-after-dump")  # the live index moved on after the snapshot
        self.assertEqual((self.home / "backups" / "latest-identity.txt").read_text().splitlines(), [
            "history_from_genesis=true", "history_start_hash=genesis", "network_name=pq-devnet-1",
            "vspc_last_start_hash=cursor-at-dump"])
        r = self.run_step("restore")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(psql(self.restored, "SELECT value FROM vars WHERE key = 'vspc_last_start_hash'"),
                         "cursor-at-dump")
        self.assertIn("preflight.py", (self.home / "preflight.args").read_text())  # restore reached preflight

    def test_restore_creates_the_database_the_url_names_without_its_options(self):
        """The restore URL may carry ?options and percent-encoding; libpq connects to the decoded path. Before, the
        step created a database literally named `..._restored?application_name=...` and pg_restore then failed."""
        base = DB_URL.rsplit("/", 1)[0]
        self.env["QASPA_RESTORE_DATABASE_URL"] = f"{base}/{self.NAME}%5Frestored?application_name=qaspa_restore"
        self.assertEqual(self.run_step("backup").returncode, 0)
        r = self.run_step("restore")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertEqual(psql(self.restored, "SELECT value FROM vars WHERE key = 'vspc_last_start_hash'"),
                         "cursor-at-dump")
        self.assertEqual(psql(DB_URL, f"SELECT count(*) FROM pg_database WHERE datname LIKE '{self.NAME}%?%'"), "0")

    def stub_client(self, tool, major):
        """A `tool` that reports another major version and would otherwise run the real one."""
        stub = self.home / "bin" / tool
        stub.unlink(missing_ok=True)
        stub.write_text(f'#!/bin/sh\n[ "$1" = --version ] && {{ echo "{tool} (PostgreSQL) {major}.1"; exit 0; }}\n'
                        f'exec "{shutil.which(tool)}" "$@"\n')
        stub.chmod(0o755)

    def test_backup_and_restore_refuse_client_tools_of_another_major_version(self):
        server = int(psql(self.url, "SHOW server_version_num")) // 10000
        for tool in ("pg_dump", "pg_restore"):
            with self.subTest(step="backup", tool=tool):
                self.stub_client(tool, server + 1)
                r = self.run_step("backup")
                self.assertNotEqual(r.returncode, 0)
                self.assertIn(f"{tool} major version {server + 1} differs from the server's major version {server}",
                              r.stderr)
                self.assertEqual(list((self.home / "backups").iterdir()), [], "a backup was written anyway")
                (self.home / "bin" / tool).unlink()
        self.assertEqual(self.run_step("backup").returncode, 0)  # matching tools: the backup the restore needs
        for tool, major in (("pg_restore", server + 1), ("pg_restore", server - 1), ("pg_dump", server + 1)):
            with self.subTest(step="restore", tool=tool, major=major):
                self.stub_client(tool, major)
                r = self.run_step("restore")
                self.assertNotEqual(r.returncode, 0)
                self.assertIn(f"{tool} major version {major} differs from the server's major version {server}",
                              r.stderr)
                self.assertEqual(psql(DB_URL, "SELECT count(*) FROM pg_database WHERE datname = "
                                              f"'{self.NAME}_restored'"), "0", "the restore target was created")
                (self.home / "bin" / tool).unlink()


if __name__ == "__main__":
    unittest.main()
