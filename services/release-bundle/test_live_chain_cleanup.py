"""Cleanup of the live-chain runners (services/e2e-tests/live-chain): it stops what the run started, with every
descendant, and nothing else. A port that was free at startup is not ownership of whoever listens on it later.

Each case runs the runner's own cleanup lines (the process part of integrated.sh `finish` and run.sh `cleanup`, taken
from the script) after the scenario of the review finding: a launched process starts a listener and a descendant,
the owned listener exits, an unrelated sentinel binds the same port, then cleanup runs. Afterwards the sentinel is
still alive and listening, and the launcher, the owned listener and the descendant are gone.
"""
import os
import re
import signal
import socket
import subprocess
import sys
import tempfile
import textwrap
import time
import unittest
from pathlib import Path

LIVE = Path(__file__).resolve().parent.parent / "e2e-tests" / "live-chain"

LISTEN = ("import socket, sys, time; s = socket.socket(); s.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1); "
          "s.bind(('127.0.0.1', int(sys.argv[1]))); s.listen(8); open(sys.argv[2], 'w').write('up'); time.sleep(300)")


def cleanup_section(script: str, function: str) -> str:
    """The runner's process cleanup: from its `stop_pids "${pids[@]}"` line up to the docker or scratch cleanup."""
    body = re.search(rf"^{function}\(\) \{{\n(.*?)^\}}", script, re.S | re.M).group(1).splitlines()
    start = next(i for i, l in enumerate(body) if 'stop_pids "${pids[@]}"' in l)
    end = next(i for i in range(start + 1, len(body)) if re.search(r'socket_container|rm -rf "\$work"', body[i]))
    return "\n".join(body[start:end])


def process_helpers(script: str) -> str:
    """How the runner starts and stops processes: procs.sh when it sources it, else its own stop_pids and a plain
    background launch (`command &`), as before procs.sh existed."""
    if re.search(r'^source "\$(live|here)/procs\.sh"', script, re.M):
        return f'source "{LIVE / "procs.sh"}"'
    own = re.search(r"^stop_pids\(\) \{\n.*?^\}", script, re.S | re.M).group(0)
    return own + '\nspawn() { "$@" </dev/null & }'


def gone(pid: int) -> bool:
    r = subprocess.run(["ps", "-o", "stat=", "-p", str(pid)], capture_output=True, text=True)
    return r.returncode != 0 or r.stdout.strip().startswith("Z")


def listening(port: int) -> bool:
    with socket.socket() as s:
        s.settimeout(1)
        return s.connect_ex(("127.0.0.1", port)) == 0


def wait(predicate, seconds=30) -> bool:
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        if predicate():
            return True
        time.sleep(0.1)
    return predicate()


class CleanupSignalsOnlyOwnedProcesses(unittest.TestCase):
    def run_case(self, runner: str, function: str):
        script = (LIVE / runner).read_text()
        tmp = Path(tempfile.mkdtemp())
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            port = s.getsockname()[1]
        driver = textwrap.dedent("""\
            set -euo pipefail
            T=$1; PORT=$2; LISTEN=$3; PY=$4
            {helpers}
            ports=($PORT)
            pids=()
            # a launcher (like react-router-serve's) whose listener and another descendant run in children
            spawn sh -c '"$0" -c "$1" "$2" "$3/owned.up" & echo $! >"$3/owned.pid"
                         sleep 300 & echo $! >"$3/child.pid"; wait' "$PY" "$LISTEN" "$PORT" "$T"
            pids+=($!)
            echo $! >"$T/launcher.pid"
            for _ in $(seq 300); do [ -s "$T/owned.up" ] && [ -s "$T/child.pid" ] && break; sleep 0.1; done
            # the owned listener exits during the run; the port is free again
            kill -KILL "$(cat "$T/owned.pid")"
            for _ in $(seq 300); do (exec 3<>"/dev/tcp/127.0.0.1/$PORT") 2>/dev/null || break; sleep 0.1; done
            touch "$T/stopped"
            for _ in $(seq 300); do [ -e "$T/sentinel" ] && break; sleep 0.1; done
            [ -e "$T/sentinel" ]
            set +e
            {cleanup}
            exit 0
            """).format(helpers=process_helpers(script), cleanup=cleanup_section(script, function))
        (tmp / "driver.sh").write_text(driver)
        # output to a file, not a pipe: a descendant that survives cleanup would hold a pipe open
        with open(tmp / "driver.log", "w") as log:
            proc = subprocess.Popen(["bash", str(tmp / "driver.sh"), str(tmp), str(port), LISTEN, sys.executable],
                                    stdout=log, stderr=subprocess.STDOUT)
        self.addCleanup(lambda: proc.poll() is None and (proc.kill(), proc.wait()))
        self.assertTrue(wait(lambda: (tmp / "stopped").exists()), "the owned listener never started and stopped")

        # an unrelated listener, not started by the runner, binds the same port before cleanup
        sentinel = subprocess.Popen([sys.executable, "-c", LISTEN, str(port), str(tmp / "sentinel.up")],
                                    start_new_session=True)
        self.addCleanup(lambda: sentinel.poll() is None and (sentinel.kill(), sentinel.wait()))
        self.assertTrue(wait(lambda: (tmp / "sentinel.up").exists() and listening(port)), "sentinel not listening")
        (tmp / "sentinel").touch()

        proc.wait(timeout=60)
        out = (tmp / "driver.log").read_text()
        owned = {name: int((tmp / f"{name}.pid").read_text()) for name in ("launcher", "owned", "child")}
        for pid in owned.values():
            self.addCleanup(lambda p=pid: gone(p) or os.kill(p, signal.SIGKILL))
        self.assertEqual(proc.returncode, 0, out)
        self.assertIsNone(sentinel.poll(), f"{runner} cleanup signalled the unrelated listener on port {port}")
        self.assertTrue(listening(port), "the unrelated listener no longer accepts")
        for name, pid in owned.items():
            self.assertTrue(wait(lambda: gone(pid), 5), f"{runner} cleanup left the owned {name} (pid {pid}) running")

    def test_integrated_finish(self):
        self.run_case("integrated.sh", "finish")

    def test_run_cleanup(self):
        self.run_case("run.sh", "cleanup")


class RepeatedCleanupAfterReapedChild(unittest.TestCase):
    """procs.sh stop_pids with a record whose child has already exited and been reaped (nobody retired it): no signal
    is attempted for it, however often cleanup runs, and the record is retired; when its number has meanwhile been
    reused by an unrelated process (start time differs), that process is not signalled. `kill` is wrapped to log
    every signal attempt (all but `kill -0`)."""

    PRELUDE = textwrap.dedent("""\
        set -euo pipefail
        T=$1
        source "$2"
        kill() { [ "$1" = -0 ] || echo "$*" >>"$T/kill.log"; builtin kill "$@"; }
        : >"$T/kill.log"
        pids=()
        # a spawned child exits on its own; the shell reaps it, the record stays in pids
        spawn sh -c 'exit 0'
        dead=$!
        pids+=($dead)
        for _ in $(seq 100); do builtin kill -0 "$dead" 2>/dev/null || break; sleep 0.05; done
        ! builtin kill -0 "$dead" 2>/dev/null
        """)

    def drive(self, body: str, *args: str):
        tmp = Path(tempfile.mkdtemp())
        (tmp / "driver.sh").write_text(self.PRELUDE + textwrap.dedent(body))
        r = subprocess.run(["bash", str(tmp / "driver.sh"), str(tmp), str(LIVE / "procs.sh"), *args],
                           capture_output=True, text=True, timeout=60)
        return r, (tmp / "kill.log").read_text().splitlines()

    def test_no_signal_to_an_exited_and_reaped_child(self):
        r, attempts = self.drive("""\
            stop_pids "${pids[@]}"
            stop_pids ${pids[@]+"${pids[@]}"}
            echo "remaining=${pids[*]-}"
            """)
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(attempts, [], "signals attempted for a child that had already exited and been reaped")
        self.assertIn("remaining=\n", r.stdout, "the record of the exited child was not retired")

    def test_reused_identity_is_not_signalled(self):
        sentinel = subprocess.Popen(["sleep", "300"], start_new_session=True)  # leads its own group, like spawn
        self.addCleanup(lambda: sentinel.poll() is None and (sentinel.kill(), sentinel.wait()))
        # the dead child's record now names the sentinel's number: what a reuse of that pid/pgid looks like
        r, attempts = self.drive("""\
            rec=owned_start_$dead
            stale=${!rec-}
            unset "$rec"
            pids=($3)
            printf -v "owned_start_$3" '%s' "$stale"
            stop_pids "${pids[@]}"
            stop_pids ${pids[@]+"${pids[@]}"}
            """, str(sentinel.pid))
        self.assertEqual(r.returncode, 0, r.stderr)
        self.assertEqual(attempts, [], f"signals attempted for a reused identity (pid {sentinel.pid})")
        self.assertIsNone(sentinel.poll(), "the unrelated process that reused the identity was signalled")


if __name__ == "__main__":
    unittest.main()
