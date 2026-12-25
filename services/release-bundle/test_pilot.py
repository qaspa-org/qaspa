"""
ops.sh process identity and pilot.sh lifecycle lock, with disposable subprocesses only (no node, no database).

A pid file is trusted only together with its identity record (boot ID, pid, process start time): a stale pid file
after a crash, a host restart or pid reuse must never be treated as the service or signalled. configure, start, stop
and reset of one instance are serialized by one lock, held by reset from before its confirmation to the end.
Linux only (/proc, util-linux flock), like the bundle.
"""
import json
import os
import shutil
import signal
import socket
import subprocess
import sys
import tempfile
import time
import unittest
from unittest.mock import patch
from pathlib import Path

from pilot_crash import crash_service

HERE = Path(__file__).resolve().parent
BOOT_ID = Path("/proc/sys/kernel/random/boot_id")


def alive(pid):
    try:
        return Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[0] != "Z"
    except FileNotFoundError:
        return False


def start_time(pid):
    return Path(f"/proc/{pid}/stat").read_text().rsplit(")", 1)[1].split()[19]


@unittest.skipUnless(BOOT_ID.exists() and hasattr(os, "pidfd_open"), "Linux pidfds required")
class HostCrashSession(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.processes = []
        self.worker_handles = []

    def tearDown(self):
        for fd in self.worker_handles:
            try:
                signal.pidfd_send_signal(fd, signal.SIGKILL)
            except ProcessLookupError:
                pass
            finally:
                os.close(fd)
        for process in self.processes:
            process.kill()
            process.wait()
        self.temp.cleanup()

    def process(self, *args, private=True):
        process = subprocess.Popen(args, start_new_session=private)
        self.processes.append(process)
        return process

    def test_crash_ends_worker_listener_but_not_an_unrelated_process(self):
        ready = Path(self.temp.name, "worker.json")
        worker = (
            "import json, os, socket, sys, time; from pathlib import Path; "
            "os.setpgrp(); listener = socket.socket(); listener.bind(('127.0.0.1', 0)); listener.listen(); "
            "ready = Path(sys.argv[1]); pending = ready.with_suffix('.tmp'); "
            "pending.write_text(json.dumps(dict(pid=os.getpid(), port=listener.getsockname()[1]))); "
            "pending.replace(ready); "
            "time.sleep(300)"
        )
        leader = self.process(
            sys.executable, "-c",
            "import signal, subprocess, sys, time; signal.signal(signal.SIGCHLD, signal.SIG_IGN); "
            "subprocess.Popen([sys.executable, '-c', sys.argv[1], sys.argv[2]]); time.sleep(300)",
            worker, str(ready),
        )
        unrelated = self.process("sleep", "300")
        deadline = time.monotonic() + 5
        while not ready.exists() and time.monotonic() < deadline:
            time.sleep(0.01)
        self.assertTrue(ready.exists(), "disposable worker did not open its listener")
        info = json.loads(ready.read_text())
        self.worker_handles.append(os.pidfd_open(info["pid"]))
        members = crash_service(leader.pid, BOOT_ID.read_text().strip(), start_time(leader.pid))
        self.assertEqual(members, sorted([leader.pid, info["pid"]]))
        self.assertFalse(alive(leader.pid))
        self.assertFalse(alive(info["pid"]))
        self.assertIsNone(unrelated.poll(), "an unrelated process was signalled")
        with socket.socket() as replacement:
            replacement.bind(("127.0.0.1", info["port"]))
            replacement.listen()

    def test_stale_record_never_signals_the_live_service(self):
        leader = self.process("sleep", "300")
        boot, birth = BOOT_ID.read_text().strip(), start_time(leader.pid)
        for expected_boot, expected_birth in (("stale-boot", birth), (boot, str(int(birth) + 1))):
            with self.assertRaisesRegex(ValueError, "identity changed; nothing signalled"):
                crash_service(leader.pid, expected_boot, expected_birth)
            self.assertIsNone(leader.poll())
            self.assertNotIn(Path(f"/proc/{leader.pid}/stat").read_text().rsplit(") ", 1)[1].split()[0],
                             ("T", "t"), "a stale identity suspended a live process")

    def test_non_private_session_is_refused_without_signalling(self):
        process = self.process("sleep", "300", private=False)
        with self.assertRaisesRegex(ValueError, "not its private session leader; nothing signalled"):
            crash_service(process.pid, BOOT_ID.read_text().strip(), start_time(process.pid))
        self.assertIsNone(process.poll())
        self.assertNotIn(Path(f"/proc/{process.pid}/stat").read_text().rsplit(") ", 1)[1].split()[0], ("T", "t"))

    def test_reused_worker_pid_refuses_false_crash_success_and_thaws_leader(self):
        # Deterministic kernel observations: child 101 exits just before STOP;
        # another child in the same session then appears at that numeric PID.
        # Its old pidfd 201 remains exited and must not hide the new process.
        states, births, exited, signals = {100: "S", 101: "S"}, {100: "1", 101: "2"}, set(), []

        def stat(pid):
            fields = ["0"] * 20
            fields[0], fields[2], fields[3], fields[19] = states[pid], str(pid), "100", births[pid]
            return fields

        def send(fd, sig):
            signals.append((fd, sig))
            if fd in exited:
                raise ProcessLookupError()
            if (fd, sig) == (201, signal.SIGSTOP):
                exited.add(fd)
                births[101] = "3"
                raise ProcessLookupError()
            if sig == signal.SIGKILL:
                exited.add(fd)
            elif sig in (signal.SIGSTOP, signal.SIGCONT):
                states[fd - 100] = "T" if sig == signal.SIGSTOP else "S"

        with patch("pilot_crash._stat", side_effect=stat), \
             patch("pilot_crash.Path.glob", return_value=[Path("/proc/100"), Path("/proc/101")]), \
             patch("pilot_crash.Path.read_text", return_value="boot"), \
             patch("pilot_crash.os.pidfd_open", side_effect=lambda pid: pid + 100), \
             patch("pilot_crash.os.close"), \
             patch("pilot_crash.select.select", side_effect=lambda read, *_: ([fd for fd in read if fd in exited], [], [])), \
             patch("pilot_crash.signal.pidfd_send_signal", side_effect=send):
            with self.assertRaisesRegex(RuntimeError, "PID reused inside its session; controlled host crash refused"):
                crash_service(100, "boot", "1")
        self.assertFalse(any(sig == signal.SIGKILL for _, sig in signals), "a changed session reached destructive signals")
        self.assertEqual(states[100], "S", "the verified leader remained suspended after refusal")
        self.assertEqual(births[101], "3")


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

    def test_interactive_job_control_records_the_detached_service(self):
        r = self.ops('set -m; start_service svc "$QASPA_HOME" sleep 300; [[ $- == *m* ]]')
        self.assertEqual(r.returncode, 0, r.stderr)
        pid = int((self.run_dir / "svc.pid").read_text())
        for _ in range(100):
            if alive(pid) and os.getsid(pid) == pid:
                break
            time.sleep(0.02)
        else:
            self.fail("recorded pid did not become the detached service")
        self.assertEqual(self.state(), "running")
        self.assertEqual(self.ops("stop_service svc 10").returncode, 0)
        self.assertFalse(alive(pid))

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
        # reset names its database before the prompt; these lock cases need no server: a stand-in psql answers
        Path(self.home, "services.env").write_text("DATABASE_URL=postgresql://stub@127.0.0.1:1/stub\n")
        stub = Path(self.home, "stub-bin")
        stub.mkdir()
        (stub / "psql").write_text('#!/bin/sh\ncase " $* " in *" -f - "*) cat >/dev/null ;; esac\n'
                                   'echo "stub (oid 1) on 127.0.0.1:1"\n')
        (stub / "psql").chmod(0o755)
        self.env = {**os.environ, "QASPA_HOME": self.home, "PATH": f"{stub}:{os.environ['PATH']}"}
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


@unittest.skipUnless(BOOT_ID.exists(), "Linux /proc required (the bundle's platform)")
class CatchUpProbeDeadline(unittest.TestCase):
    """pilot.sh caught_up: PILOT_CATCHUP_SECONDS bounds the whole probe. Before, the deadline was checked only between
    attempts, so a read of `vars` blocked on a lock (or a stuck RPC) kept `start`, and its lifecycle lock, waiting."""

    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        indexer = self.home / "bundle/services/indexer"
        for name, text in {
            "helper/__init__.py": "",
            "helper/KeyValueStore.py": "import time\ndef get(key):\n    time.sleep(300)  # a read blocked on a lock\n",
            "tests/__init__.py": "",
            "tests/live_check.py": "def rpc(command, params=None):\n    raise AssertionError('not reached')\n",
        }.items():
            (indexer / name).parent.mkdir(parents=True, exist_ok=True)
            (indexer / name).write_text(text)

    def tearDown(self):
        subprocess.run(["rm", "-rf", str(self.home)])

    def test_a_blocked_database_read_ends_at_the_deadline(self):
        text = (HERE / "pilot.sh").read_text()
        start = text.index("caught_up() {\n")
        function = text[start:text.index("\nPY\n}\n", start) + len("\nPY\n}\n")]
        script = (f'B="{self.home}/bundle"; PY_INDEXER=python3\n'
                  'indexer_py() { (cd "$B/services/indexer" && "$PY_INDEXER" "$@"); }\n'
                  f'{function}caught_up 2 $$')
        began = time.monotonic()
        try:
            r = subprocess.run(["bash", "-c", script], capture_output=True, text=True, timeout=30)
        except subprocess.TimeoutExpired:
            self.fail("caught_up blocked past PILOT_CATCHUP_SECONDS on a blocked database read")
        self.assertNotEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertLess(time.monotonic() - began, 10)


WRITER_LOCK_ID = 0x7161737061_00
MIGRATION_LOCK_ID = 4097083626
DB_URL = os.getenv("PREFLIGHT_TEST_DATABASE_URL")


def psql(url, *sql, check=True):
    args = ["psql", url, "-X", "-q", "-tA", "-v", "ON_ERROR_STOP=1"] + [a for q in sql for a in ("-c", q)]
    return subprocess.run(args, capture_output=True, text=True, check=check, timeout=60).stdout.strip()


@unittest.skipUnless(BOOT_ID.exists() and DB_URL, "Linux, util-linux flock and PREFLIGHT_TEST_DATABASE_URL required")
class ResetDatabaseOwnership(unittest.TestCase):
    """
    `pilot.sh reset` empties a database, so the per-home lock is not enough: two installations (homes) configured with
    one database, or a separately started indexer, must make it refuse, before the prompt and again inside the DDL
    transaction, without changing any row or the schema. A disposable database on PREFLIGHT_TEST_DATABASE_URL's server.
    """
    def setUp(self):
        self.NAME = "qaspa_reset_" + os.urandom(8).hex() + "_test"
        self.holders = []
        self.url = DB_URL.rsplit("/", 1)[0] + "/" + self.NAME
        psql(DB_URL, f"CREATE DATABASE {self.NAME}")
        self.addCleanup(psql, DB_URL, f"DROP DATABASE {self.NAME} WITH (FORCE)")
        psql(self.url, "CREATE TABLE vars (key varchar PRIMARY KEY, value text)",
             "INSERT INTO vars VALUES ('vspc_last_start_hash', 'cursor-1'), ('network_name', 'pq-devnet-1')",
             "CREATE TABLE blocks (hash text PRIMARY KEY)", "INSERT INTO blocks VALUES ('b1'), ('b2')")
        self.before = self.fingerprint()
        self.homes = {name: self.home(name) for name in ("a", "b")}

    def tearDown(self):
        for p in self.holders:
            p.kill()
            p.wait()

    def home(self, instance):
        home = Path(tempfile.mkdtemp())
        (home / "run").mkdir()
        (home / "pilot.env").write_text(
            f"PILOT_INSTANCE={instance}\nPILOT_NODE1_RPC=127.0.0.1:1\nPILOT_NODE1_BORSH=127.0.0.1:2\n"
            "PILOT_NODE2_RPC=127.0.0.1:3\nPILOT_NODE3_RPC=127.0.0.1:4\nPILOT_NODE1_APPDIR=/nonexistent\n")
        (home / "services.env").write_text(f"DATABASE_URL={self.url}\n")
        return home

    def fingerprint(self):
        return psql(self.url, "SELECT coalesce(string_agg(table_name, ',' ORDER BY table_name), '') FROM "
                    "information_schema.tables WHERE table_schema = 'public'",
                    "SELECT string_agg(key || '=' || value, ',' ORDER BY key) FROM vars",
                    "SELECT string_agg(hash, ',' ORDER BY hash) FROM blocks")

    def reset(self, instance, typed=None):
        return subprocess.run(["bash", str(HERE / "pilot.sh"), "reset", instance], input=f"{typed or instance}\n",
                              env={**os.environ, "QASPA_HOME": str(self.homes[instance])},
                              capture_output=True, text=True, timeout=120)

    def hold(self, lock, lock_id=WRITER_LOCK_ID):
        """Another installation's session: its indexer, migration command, or API."""
        sql = [f"SELECT pg_advisory_lock({lock_id})"] if lock else []
        p = subprocess.Popen(["psql", self.url, "-X", "-q", "-v", "ON_ERROR_STOP=1",
                              *[a for q in sql + ["SELECT pg_sleep(600)"] for a in ("-c", q)]],
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        self.holders.append(p)
        query = ("SELECT count(*) FROM pg_locks WHERE locktype = 'advisory' AND granted "
                 "AND database = (SELECT oid FROM pg_database WHERE datname = current_database()) "
                 f"AND ((classid::bigint << 32) | objid::bigint) = {lock_id}" if lock else
                 "SELECT count(*) FROM pg_stat_activity WHERE datname = current_database() AND pid <> pg_backend_pid()"
                 " AND wait_event = 'PgSleep'")
        for _ in range(100):
            if psql(self.url, query) != "0":
                return p
            time.sleep(0.1)
        self.fail("the other session never started")

    def assert_unchanged(self):
        self.assertEqual(self.fingerprint(), self.before)

    def test_writer_lock_id_is_the_indexers(self):
        source = (HERE.parent / "indexer" / "dbsession.py").read_text()
        self.assertRegex(source, r"\nWRITER_LOCK_ID = 0x7161737061_00\n")
        # the installed writer (services/bin/qaspa-indexer) is the Rust one: the same lock, so reset still excludes it
        rust = (HERE.parent / "indexer" / "rust" / "database" / "src" / "client.rs").read_text()
        self.assertRegex(rust, r"\npub const WRITER_LOCK_ID: i64 = 0x7161737061_00;\n")
        self.assertIn(f"WRITER_LOCK_ID={WRITER_LOCK_ID}\n", (HERE / "pilot.sh").read_text())

    def test_unused_database_is_named_in_the_confirmation_and_emptied(self):
        r = self.reset("a")
        self.assertEqual(r.returncode, 0, r.stdout + r.stderr)
        oid = psql(DB_URL, f"SELECT oid FROM pg_database WHERE datname = '{self.NAME}'")
        self.assertIn(f"service database: {self.NAME} (oid {oid}) on ", r.stdout)
        self.assertIn("RESET=DONE a", r.stdout)
        self.assertEqual(psql(self.url, "SELECT to_regclass('public.vars') IS NULL"), "t")
        self.assertEqual(len(list((self.homes["a"] / "backups").glob("qaspa-a-pre-reset-*.dump"))), 1)

    def test_shared_database_with_another_installations_indexer_is_refused_before_the_prompt(self):
        self.hold(lock=True)  # home b's indexer writes the database home a is configured with
        r = self.reset("a")
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("an indexer holds the writer lock of this database", r.stderr)
        self.assertIn("is not exclusively this instance's; nothing changed", r.stderr)
        self.assertNotIn("Type the instance name", r.stdout)
        self.assert_unchanged()
        self.assertFalse(list((self.homes["a"] / "backups").glob("*.dump")))

    def test_shared_database_with_a_migration_is_refused_before_the_prompt(self):
        self.hold(lock=True, lock_id=MIGRATION_LOCK_ID)
        r = self.reset("a")
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("a migration holds the migration lock of this database", r.stderr)
        self.assertNotIn("Type the instance name", r.stdout)
        self.assert_unchanged()
        self.assertFalse(list((self.homes["a"] / "backups").glob("*.dump")))

    def test_shared_database_used_by_another_session_is_refused(self):
        self.hold(lock=False)  # e.g. home b's API, configured with the same database
        r = self.reset("a")
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        self.assertIn("other sessions use this database", r.stderr)
        self.assert_unchanged()

    def test_writer_lock_covers_dump_and_failed_dump_keeps_database(self):
        bin_dir = self.homes["a"] / "bin"
        bin_dir.mkdir()
        wrapper = bin_dir / "pg_dump"
        real_dump = shutil.which("pg_dump")
        self.assertIsNotNone(real_dump)
        wrapper.write_text(
            '#!/bin/sh\n'
            'if [ "$1" = --version ]; then exec "$REAL_DUMP" "$@"; fi\n'
            'locked=$(psql "$DATABASE_URL" -X -qAt -v ON_ERROR_STOP=1 '
            f'-c "SELECT pg_try_advisory_lock({WRITER_LOCK_ID})") || exit 91\n'
            '[ "$locked" = f ] || exit 92\n'
            'printf "writer lock held during dump\\n" >"$LOCK_RECEIPT"\n'
            '[ "${FAIL_DUMP:-0}" = 0 ] || exit 93\n'
            'exec "$REAL_DUMP" "$@"\n')
        wrapper.chmod(0o755)
        receipt = self.homes["a"] / "lock-receipt"
        with patch.dict(os.environ, {"PATH": f"{bin_dir}:{os.environ['PATH']}",
                                     "REAL_DUMP": real_dump, "LOCK_RECEIPT": str(receipt),
                                     "FAIL_DUMP": "1"}):
            r = self.reset("a")
        self.assertNotEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("pre-reset dump failed or unreadable", r.stderr)
        self.assertIn("reset failed before commit; the service database is unchanged", r.stderr)
        self.assertEqual(receipt.read_text().strip(), "writer lock held during dump")
        self.assert_unchanged()
        self.assertEqual(psql(self.url, f"SELECT pg_try_advisory_lock({WRITER_LOCK_ID})"), "t")

    def test_lost_commit_response_leaves_stopped_services_and_reports_an_unconfirmed_reset(self):
        home = self.homes["a"]
        bin_dir = home / "bin"
        bin_dir.mkdir()
        wrapper = bin_dir / "psql"
        wrapper.write_text(
            '#!/bin/sh\n'
            'case " $* " in *" -f - "*)\n'
            '    input=$(mktemp) || exit 1\n'
            "    trap 'rm -f \"$input\"' EXIT\n"
            '    cat >"$input"\n'
            '    "$REAL_PSQL" "$@" <"$input" || exit $?\n'
            '    if grep -q "DROP SCHEMA public CASCADE" "$input"; then\n'
            '        printf "committed\\n" >>"$COMMIT_RECEIPT"\n'
            '        echo "unit fixture: connection lost after COMMIT" >&2\n'
            '        exit 2\n'
            '    fi ;;\n'
            '*) exec "$REAL_PSQL" "$@" ;;\n'
            'esac\n')
        wrapper.chmod(0o755)
        receipt = home / "commit-receipt"
        with patch.dict(os.environ, {"PATH": f"{bin_dir}:{os.environ['PATH']}",
                                     "REAL_PSQL": shutil.which("psql"), "COMMIT_RECEIPT": str(receipt)}):
            r = self.reset("a")
        self.assertNotEqual(r.returncode, 0, r.stdout + r.stderr)
        self.assertIn("reset outcome is unconfirmed; Services remain stopped", r.stderr)
        self.assertIn("Do not retry reset, restore, or start Services", r.stderr)
        self.assertNotIn("unchanged", r.stderr)
        self.assertNotIn("RESET=DONE", r.stdout)
        self.assertEqual(receipt.read_text().splitlines(), ["committed"], "reset was automatically retried")
        self.assertEqual(psql(self.url, "SELECT to_regclass('public.vars') IS NULL"), "t")
        self.assertFalse(list((home / "run").glob("*.pid")), "a service was started after the reset failure")
        diagnostics = list(home.glob("reset-a-*"))
        self.assertEqual(len(diagnostics), 1)
        self.assertTrue((diagnostics[0] / "RESET_UNCONFIRMED.txt").is_file())
        self.assertFalse((diagnostics[0] / "RESET.txt").exists())
        dumps = list((home / "backups").glob("qaspa-a-pre-reset-*.dump"))
        self.assertEqual(len(dumps), 1)
        subprocess.run(["pg_restore", "--list", str(dumps[0])], check=True, capture_output=True, timeout=60)

    def test_writer_started_during_the_confirmation_is_refused_inside_the_ddl_transaction(self):
        out = Path(self.homes["a"], "reset.out")
        with out.open("w") as stdout:
            reset = subprocess.Popen(["bash", str(HERE / "pilot.sh"), "reset", "a"], text=True,
                                     env={**os.environ, "QASPA_HOME": str(self.homes["a"])},
                                     stdin=subprocess.PIPE, stdout=stdout, stderr=subprocess.PIPE)
            try:
                for _ in range(300):
                    if "Type the instance name" in out.read_text():
                        break
                    time.sleep(0.1)
                else:
                    self.fail("no prompt: " + out.read_text())
                self.hold(lock=True)  # an indexer of another installation starts after the checks, before the DDL
                _, err = reset.communicate("a\n", timeout=120)
            finally:
                reset.kill()
        self.assertEqual(reset.returncode, 1, out.read_text() + err)
        self.assertIn("an indexer holds the writer lock of this database", err)
        self.assertIn("is not exclusively this instance's; nothing changed", err)
        self.assert_unchanged()
        self.assertFalse(list((self.homes["a"] / "backups").glob("qaspa-a-pre-reset-*.dump")))


if __name__ == "__main__":
    unittest.main()
