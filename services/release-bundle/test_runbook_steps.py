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
        # defense in depth: the bundled verifier never has its own directory on the import path
        self.assertIn('\n    python3.11 -I -B "$destination/services/release-bundle/release.py" verify', runbook[0])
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

    def fetch(self, archive, seal=None, shell=("bash", "-euo", "pipefail"), guarded=False):
        """RUNBOOK.md `fetch`, then (as a human pasting on would) the first line of `install`. guarded: the call is an
        `if` condition, where bash suspends errexit even inside the function's own `set -e`."""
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
        r = self.fetch(self.tar(files=dict(self.files)))
        self.assertTrue(self.marker.exists(), r.stderr)
        self.assertEqual((self.home / "bundle" / "payload.txt").read_bytes(), b"payload\n")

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
    STUB = (b'. "$QASPA_HOME/bundle/services/release-bundle/ops.sh"\n'
            b'case $1 in stop) stop_service api 10 ;; start) echo "$1" >>"$QASPA_HOME/pilot-start" ;; esac\n')

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.home = self.tmp / "home"
        self.procs = []
        manifest = b'{"profile": {"genesis_hash": "g", "chain_id": "c"}}\n'
        sleep = Path(shutil.which("sleep")).read_bytes()
        installed = {
            "services/release-bundle/ops.sh": (HERE / "ops.sh").read_bytes(),
            "services/release-bundle/RUNBOOK.md": (HERE / "RUNBOOK.md").read_bytes(),
            "services/release-bundle/pilot.sh": self.STUB,
            "release-manifest.json": manifest,
            "built-cli/kaspad": sleep,
            "services/bin/api": sleep,
            "marker": b"A\n",
        }
        for name, data in installed.items():
            (self.home / "bundle" / name).parent.mkdir(parents=True, exist_ok=True)
            (self.home / "bundle" / name).write_bytes(data)
        for name in ("built-cli/kaspad", "services/bin/api"):
            (self.home / "bundle" / name).chmod(0o755)
        files, self.seal = sealed({
            "services/release-bundle/release.py": b"pass\n",  # the verifier stand-in
            "services/release-bundle/ops.sh": (HERE / "ops.sh").read_bytes(),
            "services/release-bundle/RUNBOOK.md": (HERE / "RUNBOOK.md").read_bytes(),
            "services/release-bundle/pilot.sh": self.STUB,
            "services/indexer/requirements.txt": b"",
            "services/socket/requirements.txt": b"",
            "services/explorer/package.json": b"{}\n",
            "release-manifest.json": manifest,
            "marker": b"B\n",
        })
        self.tar = self.tmp / "b.tar"
        make_tar(self.tar, files)
        stubs = [self.home / "venv-indexer/bin/pip", self.home / "venv-socket/bin/pip", self.tmp / "bin/npm"]
        for stub in stubs:
            stub.parent.mkdir(parents=True, exist_ok=True)
            stub.write_text("#!/bin/sh\nexit 0\n")
            stub.chmod(0o755)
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
                if "SHOW server_version_num" in sys.argv:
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
        self.env = {**os.environ, "QASPA_HOME": str(self.home), "NEW_BUNDLE_TAR": str(self.tar), "NEW_SEAL": self.seal,
                    "NEW_COMMIT": self.COMMIT, "PATH": f"{self.tmp / 'bin'}:{os.environ['PATH']}"}
        # the Services' own api runs from the bundle and is stopped by the update itself
        r = self.ops('mkdir -p "$RUN" "$LOGS"; start_service api "$QASPA_HOME" "$B/services/bin/api" 300')
        self.assertEqual(r.returncode, 0, r.stderr)
        self.api = int((self.home / "run" / "api.pid").read_text())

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
            b"stop) stop_service api 10 ;;",
            b'stop) stop_service api 10 || exit $?; touch "$QASPA_HOME/update-stopped"; '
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
        self.assertEqual((self.home / "pilot-start").read_text(), "start\n")
        self.assertEqual(self.ops("service_state api").stdout.strip(), "stopped")
        self.assertTrue((self.home / "backups/latest.dump").is_file())
        self.assertIn("vspc_last_start_hash=retained-cursor",
                      (self.home / "backups/latest-identity.txt").read_text())
        calls = (self.home / "backup-calls").read_text()
        self.assertIn("pg_dump --format=custom", calls)
        self.assertIn("pg_restore --list", calls)
        self.assertIsNone(node.poll(), "the update stopped the node")
        self.assertEqual(os.path.realpath(f"/proc/{node.pid}/exe"), str(binary.resolve()))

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

    def test_pilot_harness_delegates_only_after_external_binary_verification(self):
        """Adapter contract only: a stub records delegation, while real launcher/process qualification is in CI."""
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
        self.assertIn("from inside the Services bundle", (HERE / "pilot.sh").read_text())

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
