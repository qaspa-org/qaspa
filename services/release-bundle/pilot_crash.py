"""Crash one verified private Services session in the disposable host-restart rehearsal.

Normal lifecycle remains in ops.sh. A simulated host crash must also end workers:
killing only a Gunicorn master leaves its old listener alive across the update.
Pin every signal to a pidfd, and freeze the owned session before ending its members.
"""
import json
import os
from pathlib import Path
import select
import signal
import sys
import time


def _stat(pid):
    return Path(f"/proc/{pid}/stat").read_text().rsplit(") ", 1)[1].split()


def crash_service(pid, boot, birth, timeout=15):
    deadline = time.monotonic() + timeout
    handles = {}
    frozen = set()

    def exited(fd):
        return bool(select.select([fd], [], [], 0)[0])

    def freeze(member, fd):
        if exited(fd):
            return
        signal.pidfd_send_signal(fd, signal.SIGSTOP)
        frozen.add(member)
        while not exited(fd):
            if _stat(member)[0] in ("T", "t"):
                return
            if time.monotonic() >= deadline:
                raise TimeoutError("service member did not stop for the controlled host crash")
            time.sleep(0.01)

    try:
        handles[pid] = os.pidfd_open(pid)
        fields = _stat(pid)
        actual = Path("/proc/sys/kernel/random/boot_id").read_text().strip(), fields[19]
        if exited(handles[pid]) or fields[0] in ("Z", "X") or actual != (boot, str(birth)):
            raise ValueError("service identity changed; nothing signalled")
        # start_service uses setsid. No unrelated process can join this private session.
        if (int(fields[2]), int(fields[3])) != (pid, pid):
            raise ValueError("service is not its private session leader; nothing signalled")
        freeze(pid, handles[pid])
        while True:
            added = False
            for proc in Path("/proc").glob("[0-9]*"):
                member = int(proc.name)
                if member in handles and not exited(handles[member]):
                    continue
                fd = None
                try:
                    fields = _stat(member)
                    if fields[0] in ("Z", "X") or int(fields[3]) != pid:
                        continue
                    if member in handles:
                        raise RuntimeError("service PID reused inside its session; controlled host crash refused")
                    fd = os.pidfd_open(member)
                    fields = _stat(member)
                    if exited(fd) or fields[0] in ("Z", "X") or int(fields[3]) != pid:
                        continue
                    handles[member], fd = fd, None
                    added = True
                    freeze(member, handles[member])
                except (FileNotFoundError, ProcessLookupError):
                    continue
                finally:
                    if fd is not None:
                        os.close(fd)
            # Every observed member is stopped. Another pass captures any worker
            # forked before its parent stopped, without relying on a numeric killpg.
            if not added:
                break
            if time.monotonic() >= deadline:
                raise TimeoutError("service session did not settle for the controlled host crash")
        for member in [member for member in handles if member != pid] + [pid]:
            try:
                signal.pidfd_send_signal(handles[member], signal.SIGKILL)
            except ProcessLookupError:
                pass
        pending = set(handles.values())
        while pending:
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise TimeoutError("service session did not exit after the controlled host crash")
            pending.difference_update(select.select(list(pending), [], [], remaining)[0])
        return sorted(handles)
    finally:
        # If discovery fails, never leave an owned process suspended.
        for member in frozen:
            try:
                signal.pidfd_send_signal(handles[member], signal.SIGCONT)
            except ProcessLookupError:
                pass
        for fd in handles.values():
            os.close(fd)


if __name__ == "__main__":
    pid, boot, birth, timeout = sys.argv[1:]
    members = crash_service(int(pid), boot, birth, float(timeout))
    print(json.dumps({"host_crash_service_leader": int(pid), "exited_session_members": members}))
