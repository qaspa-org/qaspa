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



class OwnershipVerdictBeforeEverySignal(unittest.TestCase):
    """procs.sh stop_pids with its observations stubbed (start_of, pid_state, group_members, owner_of, pids_alive) and
    `kill`, `wait` and `sleep` mocked: no real process is signalled. Record 4242 was spawned with start time 100 and
    owner token tok. Each stub answers its n-th call from the n-th scripted answer (the last one repeats), so a leader
    that disappears between two observations is a sequence of answers. Only process-group signals may be attempted,
    and only on positive evidence that the group is still ours; never a bare pid, never a fallback to one."""

    DRIVER = textwrap.dedent("""\
        set -euo pipefail
        T=$1
        source "$2"
        answer() {  # answer name: exit status and output of the name's next scripted answer
            local n f
            n=$(( $(cat "$T/$1.n" 2>/dev/null || echo 0) + 1 )); echo "$n" >"$T/$1.n"
            f=$T/$1.$n; [ -e "$f" ] || f=$T/$1.last
            [ -e "$f" ] || { echo "unscripted call: $1" >&2; exit 97; }
            tail -n +2 "$f"
            return "$(head -n 1 "$f")"
        }
        start_of() { answer start_of; }
        pid_state() { answer pid_state; }
        group_members() { answer group_members; }
        owner_of() { answer "owner_of_$1"; }
        pids_alive() { answer pids_alive; }
        kill() { echo "$*" >>"$T/kill.log"; ! grep -qxF -- "$1" "$T/kill_fails"; }
        wait() { :; }
        sleep() { :; }
        : >"$T/kill.log"
        [ -e "$T/kill_fails" ] || : >"$T/kill_fails"
        pids=(4242)
        owned_start_4242=100
        owned_token_4242=tok
        stop_pids "${pids[@]}"
        echo "remaining=${pids[*]-}"
        """)

    def drive(self, kill_fails=(), **answers):
        """kill_fails: signals (-TERM, -KILL) whose group kill fails; answers: stub name -> list of (status, output),
        whose last entry repeats"""
        tmp = Path(tempfile.mkdtemp())
        (tmp / "driver.sh").write_text(self.DRIVER)
        (tmp / "kill_fails").write_text("".join(f"{sig}\n" for sig in kill_fails))
        for name, seq in answers.items():
            for i, (status, out) in enumerate(seq, 1):
                text = f"{status}\n" + "".join(f"{line}\n" for line in out.split()) if out else f"{status}\n"
                (tmp / f"{name}.{i}").write_text(text)
            (tmp / f"{name}.last").write_text(text)
        r = subprocess.run(["bash", str(tmp / "driver.sh"), str(tmp), str(LIVE / "procs.sh")],
                           capture_output=True, text=True, timeout=60)
        self.assertEqual(r.returncode, 0, r.stderr)
        return r, (tmp / "kill.log").read_text().splitlines()

    def assert_group_only(self, attempts):
        for a in attempts:
            self.assertRegex(a, r"^-(TERM|KILL) -- -4242$", f"a signal other than to the recorded group: {a}")

    def test_unknown_identity_is_never_signalled(self):
        # the leader's start time is unreadable and its existence cannot be established either
        r, attempts = self.drive(start_of=[(1, "")], pid_state=[(0, "unknown")], pids_alive=[(0, "")])
        self.assertEqual(attempts, [])
        self.assertIn("cannot be verified", r.stderr)
        self.assertIn("remaining=4242\n", r.stdout, "an unverifiable record must be kept for a human, not retired")

    def test_unreadable_but_existing_leader_is_never_signalled(self):
        # start time unreadable while the pid exists: may be ours, may be a reused standalone pid
        r, attempts = self.drive(start_of=[(1, "")], pid_state=[(0, "exists")], pids_alive=[(0, "")])
        self.assertEqual(attempts, [])
        self.assertIn("cannot be verified", r.stderr)

    def test_leader_gone_with_only_foreign_members_is_not_signalled(self):
        # the leader vanished before the process list was read; the group id now holds processes that are not ours
        r, attempts = self.drive(start_of=[(1, "")], pid_state=[(0, "gone")], group_members=[(0, "5000 5001")],
                                 owner_of_5000=[(0, "")], owner_of_5001=[(0, "other-run.7")], pids_alive=[(0, "")])
        self.assertEqual(attempts, [])
        self.assertIn("remaining=\n", r.stdout, "a group shown not ours must be retired")

    def test_leader_gone_with_unreadable_members_is_not_signalled(self):
        r, attempts = self.drive(start_of=[(1, "")], pid_state=[(0, "gone")], group_members=[(0, "5000")],
                                 owner_of_5000=[(1, "")], pids_alive=[(0, "")])
        self.assertEqual(attempts, [])
        self.assertIn("cannot be verified", r.stderr)

    def test_leader_reappearing_between_checks_is_not_signalled(self):
        # kill -0 said gone, then the process list shows the pid again as a group member: a reuse in the window
        r, attempts = self.drive(start_of=[(1, "")], pid_state=[(0, "gone")], group_members=[(0, "4242")],
                                 owner_of_4242=[(0, "tok")], pids_alive=[(0, "")])
        self.assertEqual(attempts, [])

    def test_leader_disappearing_between_term_and_kill(self):
        # TERM while the leader is verified; before KILL the leader is gone and its group id holds only foreign
        # processes: no KILL to that group, and no KILL to the bare pid
        r, attempts = self.drive(start_of=[(0, "100"), (1, "")], pid_state=[(0, "gone")],
                                 group_members=[(0, "6000")], owner_of_6000=[(0, "")], pids_alive=[(0, "")])
        self.assertEqual(attempts, ["-TERM -- -4242"])
        self.assertIn("remaining=\n", r.stdout)

    def test_reused_pid_is_never_signalled(self):
        r, attempts = self.drive(start_of=[(0, "999")], pids_alive=[(0, "")])
        self.assertEqual(attempts, [])
        self.assertIn("remaining=\n", r.stdout)

    def test_failed_group_signal_is_not_retried_on_the_pid(self):
        r, attempts = self.drive(kill_fails=("-TERM", "-KILL"), start_of=[(0, "100")], pids_alive=[(0, "")])
        self.assert_group_only(attempts)
        self.assertEqual(attempts, ["-TERM -- -4242"])
        self.assertIn("not retried on the pid", r.stderr)

    def test_failed_group_kill_after_term_is_not_retried_on_the_pid(self):
        # TERM succeeds, the group survives the grace period, KILL to the group fails
        r, attempts = self.drive(kill_fails=("-KILL",), start_of=[(0, "100")], pids_alive=[(0, "")])
        self.assertEqual(attempts, ["-TERM -- -4242", "-KILL -- -4242"])
        self.assertIn("SIGKILL to process group 4242 failed; not retried on the pid", r.stderr)

    def test_owned_descendants_of_an_exited_leader_are_stopped(self):
        # the leader exited; a descendant that carries the token keeps the group: TERM, then KILL, to the group
        r, attempts = self.drive(start_of=[(1, "")], pid_state=[(0, "gone")], group_members=[(0, "7000 7001")],
                                 owner_of_7000=[(0, "")], owner_of_7001=[(0, "tok")],
                                 pids_alive=[(0, "")])
        self.assertEqual(attempts, ["-TERM -- -4242", "-KILL -- -4242"])

    def test_live_owned_leader_gets_term(self):
        # the verified leader exits on TERM: no KILL
        r, attempts = self.drive(start_of=[(0, "100")], pids_alive=[(1, "")])
        self.assertEqual(attempts, ["-TERM -- -4242"])
        self.assertIn("remaining=\n", r.stdout)


class ExitedLeaderWithDescendants(unittest.TestCase):
    """Real processes: a spawned launcher exits and leaves a descendant in its group. On Linux the descendant carries
    the owner token, so stop_pids stops it through the group. Elsewhere the token cannot be read: the group is
    reported and left alone (fail closed), and the test removes the descendant itself."""

    def test_descendant_of_exited_leader(self):
        tmp = Path(tempfile.mkdtemp())
        (tmp / "driver.sh").write_text(textwrap.dedent("""\
            set -euo pipefail
            T=$1
            source "$2"
            kill() { [ "$1" = -0 ] || echo "$*" >>"$T/kill.log"; builtin kill "$@"; }
            : >"$T/kill.log"
            pids=()
            spawn sh -c 'sleep 300 >/dev/null 2>&1 & echo $! >"$0/child.pid"' "$T"
            leader=$!
            pids+=($leader)
            echo $leader >"$T/leader.pid"
            for _ in $(seq 100); do [ -s "$T/child.pid" ] && ! builtin kill -0 "$leader" 2>/dev/null && break; sleep 0.05; done
            stop_pids "${pids[@]}"
            echo "remaining=${pids[*]-}"
            """))
        r = subprocess.run(["bash", str(tmp / "driver.sh"), str(tmp), str(LIVE / "procs.sh")],
                           capture_output=True, text=True, timeout=60)
        child = int((tmp / "child.pid").read_text())
        self.addCleanup(lambda: gone(child) or os.kill(child, signal.SIGKILL))
        leader = int((tmp / "leader.pid").read_text())
        self.assertEqual(r.returncode, 0, r.stderr)
        attempts = (tmp / "kill.log").read_text().splitlines()
        if Path("/proc/self/environ").exists():
            self.assertEqual(attempts, [f"-TERM -- -{leader}"])
            self.assertTrue(wait(lambda: gone(child), 5), "the owned descendant of the exited leader still runs")
            self.assertIn("remaining=\n", r.stdout)
        else:
            self.assertEqual(attempts, [], "a group whose ownership cannot be read was signalled")
            self.assertFalse(gone(child))
            self.assertIn("cannot be verified", r.stderr)


if __name__ == "__main__":
    unittest.main()
