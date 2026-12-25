#!/usr/bin/env python3.11
"""Upgrade lock holder (docs/product/execution/SERVICES_UPGRADE_TECH_PLAN.md 4.8).

Takes flock(LOCK_EX | LOCK_NB) on $QASPA_HOME/pilot.lock, the lock every pilot.sh takes with `flock -n 9`, reports
"locked <pid>" on stdout and then waits until it is signalled. Started in its own session without inherited
descriptors, it outlives a killed upgrade tool, so no older pilot.sh can start, stop or reset the instance meanwhile.
Exit 1 with "busy" when another pilot.sh holds the lock.

    python3.11 -I -B holder.py <QASPA_HOME>
"""
import fcntl
import os
import signal
import sys


def main():
    home = sys.argv[1]
    lock = os.open(os.path.join(home, "pilot.lock"), os.O_WRONLY | os.O_CREAT | os.O_APPEND | os.O_CLOEXEC, 0o600)
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        print("busy", flush=True)
        return 1
    signal.signal(signal.SIGTERM, lambda *_: os._exit(0))
    print(f"locked {os.getpid()}", flush=True)
    os.close(1)   # the starter reads one line; nothing else is ever written
    while True:
        signal.pause()


if __name__ == "__main__":
    sys.exit(main())
