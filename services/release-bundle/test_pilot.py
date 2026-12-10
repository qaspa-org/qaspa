"""
ops.sh process identity and pilot.sh lifecycle lock, with disposable subprocesses only (no node, no database).

A pid file is trusted only together with its identity record (boot ID, pid, process start time): a stale pid file
after a crash, a host restart or pid reuse must never be treated as the service or signalled. configure, start, stop
and reset of one instance are serialized by one lock, held by reset from before its confirmation to the end.
Linux only (/proc, util-linux flock), like the bundle.
"""
import os
import subprocess
import tempfile
import time
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
BOOT_ID = Path("/proc/sys/kernel/random/boot_id")


def alive(pid):
    try:
        return Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0] != "Z"
    except FileNotFoundError:
        return False


def start_time(pid):
    return Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[19]


@unittest.skipUnless(BOOT_ID.exists(), "Linux /proc required (the bundle's platform)")
class ProcessIdentity(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp()
        self.run_dir = Path(self.home, "run")
        self.run_dir.mkdir()
        Path(self.home, "logs").mkdir()
        self.others = []

    def tearDown(self):
        for p in self.others:
            p.kill()
            p.wait()
        pid_file = self.run_dir / "svc.pid"
        if pid_file.exists() and alive(int(pid_file.read_text())) and (self.run_dir / "svc.id").exists():
            self.ops("stop_service svc 5 kill")

    def ops(self, script):
        return subprocess.run(["bash", "-euo", "pipefail", "-c", f'. "{HERE}/ops.sh"; {script}'],
                              env={**os.environ, "QASPA_HOME": self.home}, capture_output=True, text=True, timeout=60)

    def state(self):
        return self.ops("service_state svc").stdout.strip()

    def unrelated(self):
        """A live process this instance did not start (as after a reboot or pid reuse)."""
        p = subprocess.Popen(["sleep", "300"])
        self.others.append(p)
        return p

    def write(self, pid, record=None):
        (self.run_dir / "svc.pid").write_text(f"{pid}\n")
        if record is not None:
            (self.run_dir / "svc.id").write_text(record + "\n")

    def assert_stale_and_not_signalled(self, other):
        self.assertEqual(self.state(), "stopped")
        r = self.ops("stop_service svc 5 kill")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("nothing signalled", r.stdout)
        time.sleep(0.2)
        self.assertIsNone(other.poll(), "an unrelated process was signalled")
        self.assertFalse((self.run_dir / "svc.pid").exists())
        self.assertFalse((self.run_dir / "svc.id").exists())

    def test_owned_service_is_running_refused_twice_and_stopped(self):
        r = self.ops('start_service svc "$QASPA_HOME" sleep 300')
        self.assertEqual(r.returncode, 0, r.stderr)
        pid = int((self.run_dir / "svc.pid").read_text())
        self.assertEqual((self.run_dir / "svc.id").read_text().split(),
                         ["svc", str(pid), BOOT_ID.read_text().strip(), start_time(pid)])
        self.assertEqual(self.state(), "running")
        r = self.ops('start_service svc "$QASPA_HOME" sleep 300')
        self.assertEqual(r.returncode, 1)
        self.assertIn("already running", r.stderr)
        r = self.ops("stop_service svc 10")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("stopped svc", r.stdout)
        self.assertFalse(alive(pid))
        self.assertEqual(self.state(), "stopped")
        self.assertFalse((self.run_dir / "svc.pid").exists())

    def test_reused_pid_is_stale_never_signalled_and_replaced_by_a_new_start(self):
        other = self.unrelated()
        boot = BOOT_ID.read_text().strip()
        self.write(other.pid, f"svc {other.pid} {boot} {int(start_time(other.pid)) + 1}")
        self.assert_stale_and_not_signalled(other)
        # start does not mistake the reused pid for the service: it starts a new one
        self.write(other.pid, f"svc {other.pid} {boot} {int(start_time(other.pid)) + 1}")
        r = self.ops('start_service svc "$QASPA_HOME" sleep 300')
        self.assertEqual(r.returncode, 0, r.stderr)
        pid = int((self.run_dir / "svc.pid").read_text())
        self.assertNotEqual(pid, other.pid)
        self.assertEqual(self.state(), "running")
        self.assertIsNone(other.poll())

    def test_host_restart_record_is_stale_and_never_signalled(self):
        other = self.unrelated()
        # the same pid and start time, recorded under another boot
        self.write(other.pid, f"svc {other.pid} 00000000-0000-0000-0000-000000000000 {start_time(other.pid)}")
        self.assert_stale_and_not_signalled(other)

    def test_exited_process_is_stale(self):
        p = subprocess.Popen(["sleep", "300"])
        record = f"svc {p.pid} {BOOT_ID.read_text().strip()} {start_time(p.pid)}"
        p.kill()
        p.wait()
        self.write(p.pid, record)
        self.assertEqual(self.state(), "stopped")
        self.assertEqual(self.ops("stop_service svc 5").returncode, 0)

    def test_pid_reused_between_identity_check_and_signal_is_never_signalled(self):
        """The record passes service_state's check, then the pid names another process before the signal is sent
        (simulated: the first check reports the owned process). Only a pidfd checked after opening is signalled."""
        other = self.unrelated()
        boot = BOOT_ID.read_text().strip()
        self.write(other.pid, f"svc {other.pid} {boot} {int(start_time(other.pid)) + 1}")
        r = self.ops('eval "real_$(declare -f service_state)"\n'
                     'service_state() { [ -e "$QASPA_HOME/checked" ] || { touch "$QASPA_HOME/checked"; echo running;'
                     ' return 0; }; real_service_state "$@"; }\n'
                     'stop_service svc 5 kill')
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("nothing signalled", r.stdout)
        time.sleep(0.2)
        self.assertIsNone(other.poll(), "a process that replaced the service after the check was signalled")
        self.assertFalse((self.run_dir / "svc.pid").exists())

    def test_stop_reports_stopped_only_after_the_exit_is_observed(self):
        """A signal that does not end the process (simulated: delivery stubbed out) never yields "stopped": the
        records are kept and stop fails, also with SIGKILL escalation."""
        r = self.ops('start_service svc "$QASPA_HOME" sleep 300')
        self.assertEqual(r.returncode, 0, r.stderr)
        pid = int((self.run_dir / "svc.pid").read_text())
        r = self.ops('kill() { :; }; pidfd_signal() { return 0; }; stop_service svc 1 kill')
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertNotIn("stopped svc", r.stdout)
        self.assertIn("still the process this instance started", r.stderr)
        self.assertTrue(alive(pid))
        self.assertTrue((self.run_dir / "svc.pid").exists() and (self.run_dir / "svc.id").exists())
        self.assertEqual(self.state(), "running")

    def test_term_ignoring_service_is_kept_or_killed_with_confirmed_exit(self):
        ignore = "import signal, time; signal.signal(signal.SIGTERM, signal.SIG_IGN); time.sleep(300)"
        r = self.ops(f'start_service svc "$QASPA_HOME" python3.11 -c "{ignore}"')
        self.assertEqual(r.returncode, 0, r.stderr)
        pid = int((self.run_dir / "svc.pid").read_text())
        time.sleep(0.5)  # the handler is installed
        r = self.ops("stop_service svc 1")
        self.assertEqual(r.returncode, 1, r.stdout)
        self.assertIn("did not stop within 1s", r.stderr)
        self.assertTrue(alive(pid))
        self.assertEqual(self.state(), "running")
        r = self.ops("stop_service svc 1 kill")
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertIn("stopped svc with SIGKILL after 1s", r.stdout)
        self.assertFalse(alive(pid))
        self.assertFalse((self.run_dir / "svc.pid").exists())

    def test_live_pid_without_identity_record_is_refused_and_kept(self):
        other = self.unrelated()
        for record in (None, f"other {other.pid} {BOOT_ID.read_text().strip()} {start_time(other.pid)}"):
            (self.run_dir / "svc.id").unlink(missing_ok=True)
            self.write(other.pid, record)
            self.assertEqual(self.state(), "unverified")
            r = self.ops("stop_service svc 5 kill")
            self.assertEqual(r.returncode, 1)
            self.assertIn("nothing signalled", r.stderr)
            r = self.ops('start_service svc "$QASPA_HOME" sleep 300')
            self.assertEqual(r.returncode, 1)
            self.assertIn("refusing to start a second copy", r.stderr)
            self.assertEqual(int((self.run_dir / "svc.pid").read_text()), other.pid)
            self.assertIsNone(other.poll())


@unittest.skipUnless(BOOT_ID.exists(), "Linux /proc and util-linux flock required (the bundle's platform)")
class LifecycleLock(unittest.TestCase):
    def setUp(self):
        self.home = tempfile.mkdtemp()
        Path(self.home, "run").mkdir()
        Path(self.home, "pilot.env").write_text(
            "PILOT_INSTANCE=t1\nPILOT_NODE1_RPC=127.0.0.1:1\nPILOT_NODE1_BORSH=127.0.0.1:2\n"
            "PILOT_NODE2_RPC=127.0.0.1:3\nPILOT_NODE3_RPC=127.0.0.1:4\nPILOT_NODE1_APPDIR=/nonexistent\n")
        self.env = {**os.environ, "QASPA_HOME": self.home}
        self.lock = Path(self.home, "pilot.lock")

    def pilot(self, *args, stdin=""):
        return subprocess.run(["bash", str(HERE / "pilot.sh"), *args], env=self.env, input=stdin,
                              capture_output=True, text=True, timeout=60)

    def held(self):
        return subprocess.run(["flock", "-n", str(self.lock), "true"]).returncode != 0

    def wait_held(self):
        for _ in range(100):
            if self.lock.exists() and self.held():
                return
            time.sleep(0.1)
        self.fail("the lifecycle lock was never taken")

    def assert_refused(self, *args, stdin=""):
        r = self.pilot(*args, stdin=stdin)
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("another pilot.sh configure/start/stop/reset of t1 is running; nothing changed", r.stderr)

    def test_start_stop_configure_and_reset_are_refused_while_a_reset_waits_for_confirmation(self):
        reset = subprocess.Popen(["bash", str(HERE / "pilot.sh"), "reset", "t1"], env=self.env, text=True,
                                 stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        try:
            self.wait_held()  # the reset holds the lock while it waits at its prompt
            self.assert_refused("start")
            self.assert_refused("stop")
            self.assert_refused("configure")
            self.assert_refused("reset", "t1", stdin="t1\n")
            out, err = reset.communicate("wrong\n", timeout=30)
        finally:
            reset.kill()
        self.assertEqual(reset.returncode, 1)
        self.assertIn("Type the instance name to confirm", out)
        self.assertIn("confirmation did not match; nothing changed", err)
        self.assertFalse(list(Path(self.home).glob("reset-*")))
        self.assertFalse(self.held())  # released on exit
        r = self.pilot("stop")
        self.assertEqual(r.returncode, 0, r.stderr)

    def test_reset_is_refused_before_its_confirmation_while_another_command_runs(self):
        holder = subprocess.Popen(["flock", str(self.lock), "sleep", "30"])
        try:
            self.wait_held()
            r = self.pilot("reset", "t1", stdin="t1\n")
            self.assertEqual(r.returncode, 1)
            self.assertIn("is running; nothing changed", r.stderr)
            self.assertNotIn("Type the instance name", r.stdout)
            self.assertFalse(list(Path(self.home).glob("reset-*")))
        finally:
            holder.kill()
            holder.wait()

    def test_a_started_service_does_not_inherit_the_lock(self):
        r = subprocess.run(["bash", "-euo", "pipefail", "-c",
                            f'. "{HERE}/ops.sh"; mkdir -p "$LOGS"; exec 9>>"$QASPA_HOME/pilot.lock"; flock -n 9; '
                            'start_service svc "$QASPA_HOME" sleep 300'],
                           env=self.env, capture_output=True, text=True, timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)
        pid = int(Path(self.home, "run", "svc.pid").read_text())
        try:
            self.assertTrue(alive(pid))
            self.assertFalse(self.held(), "the service holds the lifecycle lock")
        finally:
            os.kill(pid, 9)


if __name__ == "__main__":
    unittest.main()
