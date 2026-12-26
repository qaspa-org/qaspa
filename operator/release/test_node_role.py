#!/usr/bin/env python3
"""Hermetic tests for build-node-role.py and verify-node-role.sh; no cargo, standard library only.

  python3 operator/release/test_node_role.py        (from the repository root; from elsewhere pass the script's
                                                    absolute path. `python3 -m unittest` with this path would
                                                    import the directory `operator` and clash with the stdlib module)

The artifact is built from a temporary git repository holding copies of the genesis/profile sources plus synthetic
operator files, with fake x86_64 ELF binaries and fake rustc/cargo on PATH. The verifier cases need GNU find
(-printf), coreutils sha256sum and an x86_64 host, so they are skipped elsewhere (they run in CI on Ubuntu 24.04).
"""
import hashlib
import io
import json
import os
from pathlib import Path
import platform
import shutil
import stat
import subprocess
import sys
import tarfile
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
BUILD, VERIFY = HERE / "build-node-role.py", HERE / "verify-node-role.sh"
PROFILE_SOURCES = ("testing/fixtures/pq_genesis_reference.py", "consensus/core/src/config/genesis.rs",
                   "consensus/core/src/config/params.rs", "kaspad/src/daemon.rs", "kaspad/src/args.rs")
COPIED = ("Cargo.lock", "consensus/src/consensus/factory.rs", "consensus/core/src/constants.rs", "crypto/muhash/src/lib.rs") + PROFILE_SOURCES
SYNTHETIC = {
    "operator/cockpit/qaspa/index.html": "<!doctype html><title>qaspa</title>\n",
    "operator/cockpit/qaspa/manifest.json": '{"version": 0}\n',
    "operator/cockpit/qaspa/qaspa.css": "body {}\n",
    "operator/cockpit/qaspa/qaspa.js": "\"use strict\";\n",
    "operator/systemd/qaspa-node.service": "[Service]\nExecStart=@NODE_BIN@/kaspad --pq-devnet\n# @INSTANCE_ID@\n",
    "operator/systemd/qaspa-bridge.service": "[Service]\nExecStart=@NODE_BIN@/stratum-bridge\n# @INSTANCE_ID@\n",
    "operator/config/operator.json": '{"profile": "pq-devnet"}\n',
    "operator/config/node.env": "QASPA_OUTPEERS=8\nQASPA_MAXINPEERS=16\nQASPA_RAM_SCALE=0.3\nQASPA_LOG_LEVEL=info\n",
}
FAKE_TOOLS = {
    "rustc": "rustc 1.93.0 (000000000 2026-01-01)\nbinary: rustc\nhost: x86_64-unknown-linux-gnu\nrelease: 1.93.0\n",
    "cargo": "cargo 1.93.0 (000000000 2026-01-01)\n",
}
EPOCH = 1796515200
CAN_VERIFY = sys.platform.startswith("linux") and platform.machine() == "x86_64" and shutil.which("sha256sum")
linux_only = unittest.skipUnless(CAN_VERIFY, "verifier needs GNU find/sha256sum on an x86_64 Linux host")


def fake_elf(tag):
    head = bytearray(64)
    head[:7] = b"\x7fELF\x02\x01\x01"
    head[18:20] = (0x3E).to_bytes(2, "little")
    return bytes(head) + tag.encode()


def sha256(data):
    return hashlib.sha256(data).hexdigest()


def run(*cmd, **kw):
    return subprocess.run([str(c) for c in cmd], capture_output=True, text=True, **kw)


def read_tar(path):
    with tarfile.open(path) as tar:
        return [(m, tar.extractfile(m).read() if m.isfile() else None) for m in tar.getmembers()]


def write_tar(path, members):
    with tarfile.open(path, "w", format=tarfile.GNU_FORMAT) as tar:
        for info, data in members:
            tar.addfile(info, io.BytesIO(data) if data is not None else None)


class NodeRoleTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmpdir = tempfile.TemporaryDirectory(prefix="node-role-test-")
        cls.tmp = Path(cls.tmpdir.name)
        cls.repo, tools, cls.bins = cls.tmp / "repo", cls.tmp / "tools", cls.tmp / "bin"
        for rel in COPIED:
            (cls.repo / rel).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(REPO / rel, cls.repo / rel)
        for rel, text in SYNTHETIC.items():
            (cls.repo / rel).parent.mkdir(parents=True, exist_ok=True)
            (cls.repo / rel).write_text(text)
        (cls.repo / "operator/release").mkdir(parents=True)
        shutil.copyfile(VERIFY, cls.repo / "operator/release/verify-node-role.sh")
        os.chmod(cls.repo / "operator/release/verify-node-role.sh", 0o755)
        env = {**os.environ, "GIT_AUTHOR_DATE": f"@{EPOCH} +0000", "GIT_COMMITTER_DATE": f"@{EPOCH} +0000"}
        git = ("git", "-C", cls.repo, "-c", "user.name=test", "-c", "user.email=test@invalid",
               "-c", "commit.gpgsign=false")
        for args in (("init", "-q"), ("add", "-A"), ("commit", "-q", "-m", "fixture")):
            subprocess.run([str(a) for a in git + args], check=True, env=env, capture_output=True)
        tools.mkdir()
        for name, text in FAKE_TOOLS.items():
            (tools / name).write_text(f"#!/bin/sh\ncat <<'EOF'\n{text}EOF\n")
            os.chmod(tools / name, 0o755)
        cls.env = {**os.environ, "PATH": f"{tools}{os.pathsep}{os.environ['PATH']}"}
        cls.bins.mkdir()
        for name in ("kaspad", "kaspa-cli", "qaspa-operator", "stratum-bridge"):
            (cls.bins / name).write_bytes(fake_elf(name))
        cls.counter = 0
        cls.commit, cls.seal, cls.tar = cls.build(cls.tmp / "out")

    @classmethod
    def tearDownClass(cls):
        for root, dirs, _ in os.walk(cls.tmp):  # verified extractions are read-only
            for d in dirs:
                os.chmod(Path(root) / d, 0o755)
        cls.tmpdir.cleanup()

    @classmethod
    def build(cls, out):
        proc = run(sys.executable, "-B", BUILD, "--repo", cls.repo, "--bin-dir", cls.bins, "--out", out, env=cls.env)
        assert proc.returncode == 0, proc.stderr
        return cls.parse_env(out, proc)

    @staticmethod
    def parse_env(out, proc):
        values = dict(line.split("=", 1) for line in (Path(out) / "node-role.env").read_text().splitlines())
        assert proc.stdout.startswith(f"NODE_ROLE=BUILT {values['QASPA_EXPECT_COMMIT']} seal "), proc.stdout
        return values["QASPA_EXPECT_COMMIT"], values["QASPA_EXPECT_SEAL"], Path(values["QASPA_NODE_ROLE_TAR"])

    def fresh(self, name):
        type(self).counter += 1
        return self.tmp / f"{name}-{self.counter}"

    def verify(self, tar, seal=None, commit=None, *extra, dest=None):
        dest = dest or self.fresh("dest")
        args = (tar, dest, seal or self.seal, commit or self.commit) + (extra or ("pq-devnet",))
        return run("bash", VERIFY, *args), dest

    def assert_rejected(self, proc, dest, reason):
        self.assertEqual(proc.returncode, 1, proc.stdout + proc.stderr)
        last = proc.stderr.strip().splitlines()[-1]
        self.assertTrue(last.startswith("NODE_ROLE=REJECTED "), last)
        self.assertIn(reason, last)
        self.assertFalse(dest.exists() or dest.is_symlink(), "DEST must be removed on rejection")
        self.assertNotIn("NODE_ROLE=VERIFIED", proc.stdout)

    def tampered(self, edit):
        """Rewrite the tar through edit(members) while keeping the original artifact-inputs.sha256."""
        path = self.fresh("tampered").with_suffix(".tar")
        write_tar(path, edit(read_tar(self.tar)))
        return path

    def resealed(self, edit):
        """Extract (trusted, our own tar), edit the tree, reseal it with `reseal`; returns (tar, new seal)."""
        tree, out = self.fresh("tree"), self.fresh("reseal-out")
        with tarfile.open(self.tar) as tar:
            tar.extractall(tree, filter="data")
        edit(tree)
        proc = run(sys.executable, "-B", BUILD, "reseal", "--dir", tree, "--out", out)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        _, seal, tar = self.parse_env(out, proc)
        return tar, seal

    # ---- generator (runs everywhere) ----

    def test_tar_is_deterministic_and_normalised(self):
        _, seal, tar = self.build(self.fresh("out"))
        self.assertEqual((seal, tar.read_bytes()), (self.seal, self.tar.read_bytes()))
        self.assertEqual(self.tar.name, f"qaspa-node-role-{self.commit}.tar")
        members = read_tar(self.tar)
        names = [m.name for m, _ in members]
        self.assertEqual(names, sorted(names))
        for m, _ in members:
            self.assertFalse(m.name.startswith(("./", "/")), m.name)
            self.assertEqual((m.uid, m.gid, m.uname, m.gname, m.mtime), (0, 0, "", "", EPOCH), m.name)
            self.assertTrue(m.isdir() or m.isfile(), m.name)
            executable = m.name.startswith("built-cli/") or m.name == "operator/release/verify-node-role.sh"
            self.assertEqual(m.mode, 0o755 if m.isdir() or executable else 0o644, m.name)
        files = {m.name: data for m, data in members if m.isfile()}
        seal_text = files.pop("artifact-inputs.sha256")
        self.assertEqual(sha256(seal_text), self.seal)
        self.assertEqual(seal_text.decode(), "".join(f"{sha256(files[n])}  {n}\n" for n in sorted(files)))

    def test_manifest_binds_sources(self):
        files = {m.name: data for m, data in read_tar(self.tar) if m.isfile()}
        manifest, genesis = json.loads(files["release-manifest.json"]), json.loads(files["genesis.json"])
        inputs = {line[66:]: line[:64] for line in files["source-inputs.sha256"].decode().splitlines()}
        self.assertEqual(set(inputs), set(COPIED) - {"crypto/muhash/src/lib.rs"})
        material = {"genesis": genesis, "sources": {p: inputs[p] for p in PROFILE_SOURCES}}
        digest = sha256(json.dumps(material, sort_keys=True, separators=(",", ":")).encode())
        self.assertEqual(manifest["profile"], {
            "name": "pq-devnet-1", "operator_profile": "pq-devnet", "chain_id": genesis["chain_id"],
            "genesis_hash": genesis["genesis_hash"], "node_flag": "--pq-devnet", "digest": digest})
        self.assertEqual(manifest["source"]["commit"], self.commit)
        self.assertEqual(manifest["build"]["source_date_epoch"], EPOCH)
        self.assertEqual(manifest["toolchain"], {"rustc": "1.93.0", "rust_host": "x86_64-unknown-linux-gnu",
                                                 "cargo": "1.93.0"})
        self.assertIsInstance(manifest["node_db_version"], int)
        self.assertEqual([c["name"] for c in manifest["components"]],
                         ["kaspad", "kaspa-cli", "qaspa-operator", "stratum-bridge", "cockpit", "systemd", "config",
                          "verifier"])
        self.assertEqual(manifest["components"][4]["files"], sorted(f for f in SYNTHETIC if "cockpit" in f))

    def test_dirty_checkout_is_refused(self):
        stray = self.repo / "stray.txt"
        stray.write_text("dirty\n")
        try:
            proc = run(sys.executable, "-B", BUILD, "--repo", self.repo, "--bin-dir", self.bins,
                       "--out", self.fresh("out"), env=self.env)
        finally:
            stray.unlink()
        self.assertEqual(proc.returncode, 1)
        self.assertIn("NODE_ROLE=BUILD_FAILED source checkout is not clean", proc.stderr)

    def test_malformed_arguments_are_usage_errors(self):
        dest = self.fresh("dest")
        for args in ((self.tar, dest, self.seal.upper(), self.commit), (self.tar, dest, self.seal, self.commit[:39]),
                     (self.tar, dest, self.seal), (self.tar, dest, self.seal, self.commit, "")):
            proc = run("bash", VERIFY, *args)
            self.assertEqual(proc.returncode, 2, args)
            self.assertFalse(dest.exists())

    # ---- verifier (x86_64 Linux) ----

    @linux_only
    def test_valid_artifact_is_verified_read_only(self):
        proc, dest = self.verify(self.tar)
        self.assertEqual(proc.returncode, 0, proc.stderr)
        db = json.loads((dest / "release-manifest.json").read_text())["node_db_version"]
        self.assertEqual(proc.stdout.strip().splitlines()[-1],
                         f"NODE_ROLE=VERIFIED {self.commit} profile pq-devnet-1 operator_profile pq-devnet "
                         f"seal {self.seal} db {db}")
        for path in [dest, *dest.rglob("*")]:
            self.assertEqual(path.stat().st_mode & 0o222, 0, path)
        self.assertTrue(os.stat(dest / "built-cli/kaspad").st_mode & stat.S_IXUSR)

    @linux_only
    def test_existing_destination_is_left_alone(self):
        dest = self.fresh("dest")
        dest.mkdir()
        (dest / "keep").write_text("x")
        proc, _ = self.verify(self.tar, dest=dest)
        self.assertEqual(proc.returncode, 1)
        self.assertIn("already exists", proc.stderr)
        self.assertTrue((dest / "keep").exists())

    @linux_only
    def test_wrong_seal_is_rejected(self):
        proc, dest = self.verify(self.tar, seal=sha256(b"other"))
        self.assert_rejected(proc, dest, "trust-anchor mismatch")

    @linux_only
    def test_flipped_byte_is_rejected(self):
        def flip(members):
            out = []
            for m, data in members:
                if m.name == "built-cli/kaspad":
                    data = data[:-1] + bytes([data[-1] ^ 1])
                out.append((m, data))
            return out
        proc, dest = self.verify(self.tampered(flip))
        self.assert_rejected(proc, dest, "differ from artifact-inputs.sha256")

    @linux_only
    def test_unlisted_file_is_rejected(self):
        def extra(members):
            info = tarfile.TarInfo("operator/release/sitecustomize.py")
            info.size, info.mode = 6, 0o644
            return members + [(info, b"pass\n\n")]
        proc, dest = self.verify(self.tampered(extra))
        self.assert_rejected(proc, dest, "unlisted artifact file(s): operator/release/sitecustomize.py")

    @linux_only
    def test_symlink_entry_is_rejected(self):
        def link(members):
            info = tarfile.TarInfo("built-cli/kaspad-link")
            info.type, info.linkname = tarfile.SYMTYPE, "/etc/passwd"
            return members + [(info, None)]
        proc, dest = self.verify(self.tampered(link))
        self.assert_rejected(proc, dest, "unsupported artifact entry: built-cli/kaspad-link")

    @linux_only
    def test_parent_path_is_rejected(self):
        escape = f"../escape-{os.getpid()}"
        def climb(members):
            info = tarfile.TarInfo(escape)
            info.size, info.mode = 1, 0o644
            return [(info, b"x")] + members
        proc, dest = self.verify(self.tampered(climb))
        self.assert_rejected(proc, dest, "unsafe artifact path")
        # Extraction is rooted at DEST: "../escape-PID" would land next to it (review 6323590102).
        self.assertFalse((dest.parent / Path(escape).name).exists())

    # The verifier's python3, wrapped by an audit hook that logs every file write, mkdir and chmod under DEST.
    WRITE_HOOK = """
import os, sys
def install(dest, log):
    def hook(event, args):
        if event not in ("open", "os.mkdir", "os.chmod") or not args:
            return
        if not isinstance(args[0], (str, bytes, os.PathLike)):
            return
        flags = args[2] if len(args) > 2 and isinstance(args[2], int) else 0
        if event == "open" and not (set(str(args[1] or "")) & set("wxa+")
                                    or flags & (os.O_WRONLY | os.O_RDWR | os.O_CREAT)):
            return
        path = os.path.realpath(os.fsdecode(args[0]))
        if path.startswith(dest + os.sep):
            log.write(f"{event} {path}\\n")
            log.flush()
    sys.addaudithook(hook)
install(os.path.realpath(os.environ["QASPA_TEST_DEST"]), open(os.environ["QASPA_TEST_WRITE_LOG"], "a"))
del install
"""

    def verify_logging_writes(self, tar, setup=""):
        """Run the verifier with python3 replaced by a shim that logs writes under DEST; returns (proc, dest, log)."""
        shim, dest, log = self.fresh("write-shim"), self.fresh("dest"), self.fresh("writes")
        shim.mkdir()
        log.write_text("")
        (shim / "hook.py").write_text(self.WRITE_HOOK + setup + '\nexec(compile(sys.stdin.read(), "<stdin>", "exec"))\n')
        real = shutil.which("python3")
        # The verifier runs `python3 -I - ARGS` with the program on stdin; the shim keeps ARGS and that stdin.
        (shim / "python3").write_text(f'#!/bin/sh\n[ "$1" = -I ] && [ "$2" = - ] || exit 99\nshift 2\n'
                                      f'exec {real} -I -c "$(cat {shim}/hook.py)" "$@"\n')
        os.chmod(shim / "python3", 0o755)
        env = {**os.environ, "PATH": f"{shim}{os.pathsep}{os.environ['PATH']}", "QASPA_TEST_DEST": str(dest),
               "QASPA_TEST_WRITE_LOG": str(log)}
        proc = run("bash", VERIFY, tar, dest, self.seal, self.commit, "pq-devnet", env=env)
        return proc, dest, log.read_text().splitlines()

    @linux_only
    def test_write_log_records_a_valid_extraction(self):
        """The write log used below sees the files a valid artifact writes, so an empty log means nothing written."""
        proc, dest, writes = self.verify_logging_writes(self.tar)
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertIn(f"open {os.path.realpath(dest)}/built-cli/kaspad", writes)

    @linux_only
    def test_later_invalid_member_rejects_before_any_write(self):
        """Review 4912855365: every member is validated before the first is written, so valid members followed by
        an invalid one (a symlink, a duplicate) leave nothing written under DEST before the rejection."""
        def link(members):
            info = tarfile.TarInfo("zz-link")
            info.type, info.linkname = tarfile.SYMTYPE, "/etc/passwd"
            return members + [(info, None)]
        def duplicate(members):
            return members + [m for m in members if m[0].name == "built-cli/kaspad"]
        for edit, reason in ((link, "unsupported artifact entry: zz-link"),
                             (duplicate, "duplicate artifact path: built-cli/kaspad")):
            with self.subTest(reason=reason):
                proc, dest, writes = self.verify_logging_writes(self.tampered(edit))
                self.assert_rejected(proc, dest, reason)
                self.assertEqual(writes, [], "members were written before the archive was rejected")

    @linux_only
    def test_invalid_member_metadata_rejects_before_any_write(self):
        for change, reason in (("member.size = -1", "negative artifact size"),
                               ("member.sparse = []", "sparse artifact entry")):
            with self.subTest(reason=reason):
                proc, dest, writes = self.verify_logging_writes(self.tar, f"""
import tarfile
original_iter = tarfile.TarFile.__iter__
def members(bundle):
    for member in original_iter(bundle):
        if member.name == "built-cli/kaspad":
            {change}
        yield member
tarfile.TarFile.__iter__ = members
""")
                self.assert_rejected(proc, dest, f"{reason}: built-cli/kaspad")
                self.assertEqual(writes, [], "members were written before the archive was rejected")

    @linux_only
    def test_output_budget_counts_bytes_across_files(self):
        proc, dest, _ = self.verify_logging_writes(self.tar, """
import io, tarfile
original_extractfile = tarfile.TarFile.extractfile
def extractfile(bundle, member):
    source = original_extractfile(bundle, member)
    if member.name == "built-cli/kaspad":
        with source:
            return io.BytesIO(source.read() + b"x")
    return source
tarfile.TarFile.extractfile = extractfile
""")
        self.assert_rejected(proc, dest, "extraction budget")

    @linux_only
    def test_option_like_destination_is_verified(self):
        """Review 4912122122: a valid artifact at a relative DEST starting with "-" verifies and is made read-only."""
        work = self.fresh("dash-ok")
        work.mkdir()
        proc = run("bash", VERIFY, self.tar, "-dest", self.seal, self.commit, "pq-devnet", cwd=work)
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        self.assertTrue(proc.stdout.strip().splitlines()[-1].startswith("NODE_ROLE=VERIFIED "), proc.stdout)
        for path in [work / "-dest", *(work / "-dest").rglob("*")]:
            self.assertEqual(path.stat().st_mode & 0o222, 0, path)

    @linux_only
    def test_option_like_destination_is_removed_on_rejection(self):
        """Review 4911462753: a relative DEST starting with "-" is still removed, and the footer says so."""
        work = self.fresh("dash-cwd")
        work.mkdir()
        proc = run("bash", VERIFY, self.tar, "-dest", "0" * 64, self.commit, "pq-devnet", cwd=work)
        self.assert_rejected(proc, work / "-dest", "trust-anchor mismatch")
        self.assertTrue(proc.stderr.strip().endswith("; -dest removed"), proc.stderr)

    @linux_only
    def test_compressed_tar_is_rejected_before_extraction(self):
        """Review of ddad64ba, P2-6: only the sealer's plain tar is read; no decompression."""
        import gzip
        path = self.fresh("compressed").with_suffix(".tar.gz")
        path.write_bytes(gzip.compress(self.tar.read_bytes()))
        proc, dest = self.verify(path)
        self.assert_rejected(proc, dest, "extraction failed: ReadError")

    @linux_only
    def test_oversized_artifact_is_rejected_before_extraction(self):
        """Review P2-6: declared sizes are bounded before any byte is written (cap lowered for the test)."""
        dest = self.fresh("dest")
        args = (self.tar, dest, self.seal, self.commit, "pq-devnet")
        proc = run("bash", VERIFY, *args, env={**os.environ, "QASPA_VERIFY_MAX_BYTES": "1024"})
        self.assert_rejected(proc, dest, "more than the 1024-byte limit")
        proc = run("bash", VERIFY, *args[:1], self.fresh("dest"), *args[2:],
                   env={**os.environ, "QASPA_VERIFY_MAX_BYTES": str(1 << 40)})
        self.assertEqual(proc.returncode, 0, "a larger value must still verify a valid artifact: " + proc.stderr)
        # A larger value does not raise the cap (review 4911462745): an archive declaring 600 MiB (sparse on disk) is
        # rejected by the default 512 MiB limit under QASPA_VERIFY_MAX_BYTES=2^40. Its first entry is a symlink, so a
        # verifier that let the override raise the cap would reject it later, for that entry, and never write the bytes.
        big = self.fresh("big").with_suffix(".tar")
        link = tarfile.TarInfo("link")
        link.type, link.linkname = tarfile.SYMTYPE, "x"
        member = tarfile.TarInfo("big")
        member.size, member.mode = 600 << 20, 0o644
        with open(big, "wb") as f:
            f.write(link.tobuf(tarfile.GNU_FORMAT) + member.tobuf(tarfile.GNU_FORMAT))
            f.truncate(f.tell() + (600 << 20) + 1024)
        dest = self.fresh("dest")
        proc = run("bash", VERIFY, big, dest, *args[2:], env={**os.environ, "QASPA_VERIFY_MAX_BYTES": str(1 << 40)})
        self.assert_rejected(proc, dest, f"more than the {512 << 20}-byte limit")

    @linux_only
    def test_member_limit_is_enforced_while_parsing(self):
        """Review 4911462766: the 4,096-entry limit stops header parsing; nothing after entry 4,097 is read. The archive
        continues with a corrupt GNU long-name record, which reading every header first would report instead."""
        path = self.fresh("many").with_suffix(".tar")
        with open(path, "wb") as f:
            for i in range(4097):
                info = tarfile.TarInfo(f"m{i}")
                info.mode = 0o644
                f.write(info.tobuf(tarfile.GNU_FORMAT))
            longname = tarfile.TarInfo("././@LongLink")
            longname.type, longname.size = tarfile.GNUTYPE_LONGNAME, 8
            f.write(longname.tobuf(tarfile.GNU_FORMAT) + b"longname".ljust(512, b"\0") + b"\xff" * 512 + b"\0" * 1024)
        proc, dest = self.verify(path)
        self.assert_rejected(proc, dest, "artifact has more than 4096 entries")

    @linux_only
    def test_directory_flood_is_rejected_before_extraction(self):
        """Review 6323590102: implicit parent directories count against a budget checked before any mkdir."""
        def flood(members):
            extra = []
            for i in range(40):
                info = tarfile.TarInfo("/".join(f"flood{i}-{d}" for d in range(10)) + "/x")
                info.size, info.mode = 0, 0o644
                extra.append((info, b""))
            return extra + members
        proc, dest = self.verify(self.tampered(flood))
        self.assert_rejected(proc, dest, "directories, more than 256")
        self.assertFalse(dest.exists())

    @linux_only
    def test_deep_path_is_rejected_before_its_prefixes_are_built(self):
        """Review 4907728799: one zero-byte member nesting thousands of directories is rejected by its depth."""
        def deep(members):
            info = tarfile.TarInfo("/".join(["d"] * 8000) + "/x")
            info.size, info.mode = 0, 0o644
            return [(info, b"")] + members
        proc, dest = self.verify(self.tampered(deep))
        self.assert_rejected(proc, dest, "nests 8000 directories, more than 256")
        self.assertFalse(dest.exists())

    @linux_only
    def test_wrong_commit_is_rejected(self):
        proc, dest = self.verify(self.tar, None, "0" * 40)
        self.assert_rejected(proc, dest, "is not the expected " + "0" * 40)

    @linux_only
    def test_wrong_profile_is_rejected(self):
        proc, dest = self.verify(self.tar, None, None, "mainnet")
        self.assert_rejected(proc, dest, "is not the expected 'mainnet'")

    @linux_only
    def test_reseal_of_unchanged_tree_still_verifies(self):
        tar, seal = self.resealed(lambda tree: None)  # guards the negative reseal cases below
        proc, _ = self.verify(tar, seal)
        self.assertEqual(proc.returncode, 0, proc.stderr)

    @linux_only
    def test_resealed_wrong_chain_id_is_rejected(self):
        def mutate(tree):
            path = tree / "release-manifest.json"
            manifest = json.loads(path.read_text())
            manifest["profile"]["chain_id"] = "00" * 32
            path.write_text(json.dumps(manifest, indent=2, sort_keys=True) + "\n")
        tar, seal = self.resealed(mutate)
        self.assertNotEqual(seal, self.seal)
        proc, dest = self.verify(tar, seal)
        self.assert_rejected(proc, dest, "Genesis/Chain ID disagrees with manifest")

    @linux_only
    def test_resealed_non_elf_kaspad_is_rejected(self):
        tar, seal = self.resealed(lambda tree: (tree / "built-cli/kaspad").write_text("#!/bin/sh\necho hi\n"))
        proc, dest = self.verify(tar, seal)
        self.assert_rejected(proc, dest, "kaspad is not an ELF executable")


if __name__ == "__main__":
    unittest.main()
