#!/usr/bin/env python3
"""Hermetic tests for run_manifest.py's home probe; standard library only, no root.

  python3 operator/fit/test_run_manifest.py

`sudo` is a PATH stub that drops `-n` and runs the command as the invoking user (or exits 1 for a refused sudo), so
the probe runs as it does under `sudo -n` on the fit host.
"""
import importlib.util
import os
from pathlib import Path
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("run_manifest", HERE / "run_manifest.py")
rm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(rm)


class HomeProbeTest(unittest.TestCase):
    def setUp(self):
        self.tmpdir = tempfile.TemporaryDirectory(prefix="run-manifest-test-")
        self.addCleanup(self.tmpdir.cleanup)
        self.tmp = Path(self.tmpdir.name)
        self.stubs = self.tmp / "stubs"
        self.stubs.mkdir()
        self.sudo('[ "$1" = -n ] && shift; exec "$@"')
        path = os.environ["PATH"]
        os.environ["PATH"] = f"{self.stubs}{os.pathsep}{path}"
        self.addCleanup(os.environ.__setitem__, "PATH", path)

    def sudo(self, body):
        (self.stubs / "sudo").write_text(f"#!/bin/sh\n{body}\n")
        os.chmod(self.stubs / "sudo", 0o755)

    def test_existing_home_is_present(self):
        (self.tmp / "home").mkdir()
        self.assertTrue(rm.home_exists(str(self.tmp / "home")))

    def test_missing_home_is_absent(self):
        self.assertFalse(rm.home_exists(str(self.tmp / "gone")))
        self.assertIsNone(rm.residue("user", f"uid:1001 home:{self.tmp / 'gone'}"))

    def test_remaining_symlink_is_residue(self):
        """Review 4912853305: a home left as a self-referential (ELOOP) or dangling symlink still exists."""
        loop, dangling = self.tmp / "loop", self.tmp / "dangling"
        os.symlink("loop", loop)
        os.symlink("nowhere", dangling)
        for home in (loop, dangling):
            with self.subTest(home=home.name):
                self.assertTrue(rm.home_exists(str(home)))
                self.assertEqual(rm.residue("user", f"uid:1001 home:{home}"), str(home))

    def test_lookup_error_is_refused(self):
        """Review 4912853305: a lookup error other than ENOENT (ELOOP in a path component) is not an absent home."""
        os.symlink("loop", self.tmp / "loop")
        with self.assertRaisesRegex(rm.Refused, "cannot inspect home"):
            rm.home_exists(str(self.tmp / "loop" / "home"))
        with self.assertRaises(rm.Refused):
            rm.residue("user", f"uid:1001 home:{self.tmp / 'loop' / 'home'}")

    def test_refused_sudo_is_refused(self):
        """Review 4907728789: a probe that cannot run is not an absent home."""
        self.sudo("echo 'sudo: a password is required' >&2; exit 1")
        with self.assertRaisesRegex(rm.Refused, "cannot inspect home"):
            rm.home_exists(str(self.tmp / "gone"))

    def test_relative_home_is_refused(self):
        with self.assertRaises(rm.Refused):
            rm.home_exists("home")


if __name__ == "__main__":
    unittest.main()
