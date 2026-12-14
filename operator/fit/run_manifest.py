#!/usr/bin/env python3
"""Run manifest for the operator fit (Goal §5: cleanup works by the manifest of one run).

Every resource a fit run creates is recorded right after creation, with a fingerprint. `cleanup` removes exactly
the open entries of this run, newest first, and nothing else: no globs, no patterns, no daemon. It refuses an
unknown kind, anything outside the fit namespace or on a product path, and an entry whose fingerprint changed since
it was recorded; a refused entry is left in place for inspection and the run directory is kept.

  run_manifest.py init RUN_ID                  create /var/tmp/qaspa-fit-run-RUN_ID/manifest.jsonl, print the dir
  run_manifest.py add RUN_DIR KIND VALUE       record an existing resource and its fingerprint
  run_manifest.py release RUN_DIR KIND VALUE   its creator removed it itself
  run_manifest.py list RUN_DIR                 open entries, one JSON line each
  run_manifest.py cleanup RUN_DIR              remove the open entries, one JSON line each; exit 1 if any was refused
                                               or failed; on success the run directory itself is removed
  run_manifest.py absent LIST                  LIST is the output of `list` taken before a cleanup: one JSON line per
                                               entry that still exists; exit 1 if any does (a process counts only
                                               while it is the same process, by PID and start time)

Kinds and what cleanup may remove:
  dir, file  paths under /var/tmp/qaspa-fit-*, /var/tmp/qaspa-node-role-<40 hex>, /opt/qaspa-fit; never another
             run's directory and never a product path (/opt/qaspa, /etc/qaspa, /var/lib/qaspa*, the helper link, the
             Cockpit page, the qaspa-node/qaspa-bridge units)
  unit       qaspa-fit-*.service loaded from /etc/systemd/system or /run/systemd/system: stopped, disabled, file removed
  mount      a tmpfs whose source is qaspa-fit-*: unmounted only (the mount point is not removed)
  user       qaspa-fit-* accounts: sessions ended, account and home removed
  process    a process of the invoking non-root user, identified by PID and start time: terminated
"""
import json
import os
import pwd
import re
import signal
import subprocess
import sys
import time

RUN_PREFIX = "/var/tmp/qaspa-fit-run-"
PATHS = re.compile(r"^(/var/tmp/qaspa-fit-[A-Za-z0-9._-]+(/.*)?|/var/tmp/qaspa-node-role-[0-9a-f]{40}|/opt/qaspa-fit(/.*)?)$")
PROTECTED = ("/opt/qaspa", "/etc/qaspa", "/var/lib/qaspa", "/var/lib/qaspa-operator", "/usr/local/bin/qaspa-operator",
             "/usr/local/share/cockpit/qaspa", "/etc/systemd/system/qaspa-node.service",
             "/etc/systemd/system/qaspa-bridge.service")
UNIT = re.compile(r"^qaspa-fit-[A-Za-z0-9-]+\.service$")
USER = re.compile(r"^qaspa-fit-[a-z0-9-]+$")
KINDS = ("dir", "file", "unit", "mount", "user", "process")


class Refused(Exception):
    pass


def sh(*cmd, check=True):
    try:
        r = subprocess.run(cmd, capture_output=True, text=True)
    except FileNotFoundError as e:
        r = subprocess.CompletedProcess(cmd, 127, "", str(e))
    if check and r.returncode != 0:
        raise Refused(f"{' '.join(cmd)}: exit {r.returncode}: {r.stderr.strip()}")
    return r


def sudo(*cmd, check=True):
    return sh("sudo", "-n", *cmd, check=check)


def protected(path):
    return any(path == p or path.startswith(p + "/") for p in PROTECTED)


def fingerprint(kind, value):
    """The identity of an existing resource, or None if it is absent."""
    if kind in ("dir", "file"):
        if not value.startswith("/") or os.path.normpath(value) != value:
            raise Refused("not a normalized absolute path")
        r = sudo("stat", "-c", "%F %d:%i", "--", value, check=False)
        if r.returncode != 0:
            # Only a confirmed nonexistence is absence; any other inspection error keeps the entry for a retry.
            if "No such file or directory" in r.stderr or "Not a directory" in r.stderr:
                return None
            raise Refused(f"cannot inspect: {r.stderr.strip() or 'stat exit ' + str(r.returncode)}")
        if sudo("realpath", "--", value).stdout.strip() != value:
            raise Refused("a path component is a symbolic link")
        ftype, ident = r.stdout.strip().rsplit(" ", 1)
        if ftype not in {"dir": ("directory",), "file": ("regular file", "regular empty file")}[kind]:
            raise Refused(f"is a {ftype}")
        return ident
    if kind == "unit":
        props = dict(l.split("=", 1) for l in sh("systemctl", "show", value, "-p", "LoadState", "-p", "FragmentPath")
                     .stdout.splitlines() if "=" in l)
        if props.get("LoadState") == "not-found" and not props.get("FragmentPath"):
            return None
        frag = props.get("FragmentPath", "")
        return frag + " sha256:" + (sudo("sha256sum", "--", frag).stdout.split()[0] if frag else "-")
    if kind == "mount":
        r = sh("findmnt", "-n", "-o", "SOURCE,FSTYPE", "--mountpoint", value, check=False)
        if r.returncode == 0 and r.stdout.strip():
            return r.stdout.strip()
        # findmnt exits 1 with no output when nothing is mounted there; any other result (no findmnt, an error) is not
        # a confirmed absence, and the entry is kept for a retry (review 4911462528).
        if r.returncode == 1 and not r.stdout.strip() and not r.stderr.strip():
            return None
        raise Refused(f"cannot inspect the mount table: findmnt exit {r.returncode}: {r.stderr.strip()}")
    if kind == "user":
        try:
            u = pwd.getpwnam(value)
        except KeyError:
            return None
        return f"uid:{u.pw_uid} home:{u.pw_dir}"
    if kind == "process":
        try:
            with open(f"/proc/{int(value)}/stat") as f:
                start = f.read().rsplit(")", 1)[1].split()[19]
            return f"uid:{os.stat(f'/proc/{int(value)}').st_uid} start:{start}"
        except (FileNotFoundError, ProcessLookupError, ValueError):
            return None
    raise Refused(f"unknown kind {kind!r}")


def residue(kind, recorded):
    """A user entry's recorded home that still exists after the account is gone (userdel can remove the account and
    fail on the home); None when there is none."""
    if kind != "user" or "home:" not in (recorded or ""):
        return None
    home = recorded.split("home:", 1)[1]
    return home if home_exists(home) else None


# lstat, not `test -e` (review 4912853305): a remaining symlink, dangling or looping, is still residue; only ENOENT is
# a confirmed absence, and any other lookup error (ELOOP in a component, EACCES, ENOTDIR) is not.
HOME_PROBE = """
import os, sys
try:
    os.lstat(sys.argv[1])
except FileNotFoundError:
    print("absent")
except OSError as e:
    sys.exit(f"lstat: errno {e.errno}: {e.strerror}")
else:
    print("present")
"""


def home_exists(home):
    """Whether HOME exists; raises Refused when that cannot be established (review 4907728789): a failed probe
    (sudo refused, a lookup error other than ENOENT) is not an absent home."""
    if not home.startswith("/"):
        raise Refused(f"recorded home {home!r} is not an absolute path")
    r = sudo("python3", "-I", "-c", HOME_PROBE, home, check=False)
    if r.returncode != 0 or r.stdout.strip() not in ("present", "absent"):
        raise Refused(f"cannot inspect home {home}: exit {r.returncode}: {r.stderr.strip()}")
    return r.stdout.strip() == "present"


def admissible(kind, value, fp):
    """Namespace rules for removal; raises Refused."""
    if kind not in KINDS:
        raise Refused(f"unknown kind {kind!r}")
    if kind in ("dir", "file"):
        if protected(value):
            raise Refused("product path; never removed by a fit cleanup")
        if os.path.normpath(value) != value or not PATHS.match(value) or value.startswith(RUN_PREFIX):
            raise Refused("outside the fit namespace or another run's directory")
    elif kind == "unit":
        if not UNIT.match(value) or not re.match(r"^/(etc|run)/systemd/system/" + re.escape(value) + " ", fp or ""):
            raise Refused("not a qaspa-fit-*.service from /etc or /run/systemd/system")
    elif kind == "mount":
        if not re.match(r"^qaspa-fit-[a-z0-9-]+\s+tmpfs$", fp or ""):
            raise Refused("not a qaspa-fit-* tmpfs")
    elif kind == "user":
        if not USER.match(value):
            raise Refused("not a qaspa-fit-* account")
    elif kind == "process":
        if os.getuid() == 0 or not (fp or "").startswith(f"uid:{os.getuid()} "):
            raise Refused("not a process of the invoking non-root user")


def remove(kind, value, fp):
    if kind in ("dir", "file"):
        sudo("chmod", "-R", "u+w", "--", value, check=False)
        sudo("rm", "-rf", "--one-file-system", "--", value)
    elif kind == "unit":
        stop = sudo("systemctl", "stop", value, check=False)
        state = sh("systemctl", "show", value, "-p", "ActiveState", "-p", "Job", check=False).stdout
        stopped = re.search(r"^ActiveState=(inactive|failed)$", state, re.M) is not None
        if (stop.returncode != 0 and not stopped) or re.search(r"^Job=[1-9]", state, re.M):
            # The fragment and its recorded fingerprint stay, so a later cleanup can retry.
            raise Refused(f"the unit did not stop ({stop.stderr.strip()}; {' '.join(state.split())}); fragment kept")
        if sh("systemctl", "is-enabled", value, check=False).stdout.strip() == "enabled":
            sudo("systemctl", "disable", value)
        sudo("rm", "-f", "--", fp.split(" ", 1)[0])
        sudo("systemctl", "daemon-reload")
        sudo("systemctl", "reset-failed", value, check=False)
    elif kind == "mount":
        sudo("umount", "--", value)
    elif kind == "user":
        if sh("loginctl", "show-user", value, check=False).returncode == 0:
            sudo("loginctl", "terminate-user", value, check=False)
        for _ in range(20):
            if sudo("userdel", "-r", value, check=False).returncode in (0, 6) and fingerprint(kind, value) is None:
                break
            time.sleep(1)
        home = fp.split("home:", 1)[1]
        if home_exists(home):
            raise Refused(f"home {home} remains")
    elif kind == "process":
        try:
            os.kill(int(value), signal.SIGTERM)
        except ProcessLookupError:
            return
        for _ in range(50):
            if fingerprint(kind, value) != fp:
                break
            time.sleep(0.1)


def run_dir(arg):
    if not re.match(r"^/var/tmp/qaspa-fit-run-[A-Za-z0-9._-]{1,64}$", arg) or not os.path.isfile(arg + "/manifest.jsonl"):
        sys.exit(f"not a run directory: {arg}")
    return arg


def entries(rdir):
    open_ = {}
    with open(rdir + "/manifest.jsonl") as f:
        for line in f:
            e = json.loads(line)
            key = (e.get("kind"), e.get("value"))
            if e.get("op") == "add":
                open_.pop(key, None)
                open_[key] = e
            elif e.get("op") == "release":
                open_.pop(key, None)
    return list(open_.values())


def append(rdir, rec):
    with open(rdir + "/manifest.jsonl", "a") as f:
        f.write(json.dumps(rec, sort_keys=True) + "\n")


def main(argv):
    cmd = argv[1] if len(argv) > 1 else ""
    if cmd == "init" and len(argv) == 3:
        if not re.match(r"^[A-Za-z0-9._-]{1,64}$", argv[2]):
            sys.exit("RUN_ID: 1-64 of [A-Za-z0-9._-]")
        rdir = RUN_PREFIX + argv[2]
        os.mkdir(rdir, 0o700)  # fails if the ID is taken: a run never adopts another run's manifest
        append(rdir, {"op": "init", "run": argv[2], "t": time.time()})
        print(rdir)
        return 0
    if cmd in ("add", "release") and len(argv) == 5:
        rdir, kind, value = run_dir(argv[2]), argv[3], argv[4]
        if kind not in KINDS:
            sys.exit(f"unknown kind {kind!r}")
        rec = {"op": cmd, "kind": kind, "value": value, "t": time.time()}
        if cmd == "add":
            try:
                rec["fp"] = fingerprint(kind, value)
            except Refused as e:
                sys.exit(f"add {kind} {value}: {e}")
            if rec["fp"] is None:
                sys.exit(f"add {kind} {value}: does not exist")
        append(rdir, rec)
        return 0
    if cmd == "list" and len(argv) == 3:
        for e in entries(run_dir(argv[2])):
            print(json.dumps(e, sort_keys=True))
        return 0
    if cmd == "cleanup" and len(argv) == 3:
        rdir, bad = run_dir(argv[2]), 0
        for e in reversed(entries(rdir)):
            kind, value, recorded = e.get("kind"), e.get("value"), e.get("fp")
            out = {"kind": kind, "value": value, "recorded": recorded}
            try:
                admissible(kind, value, recorded)
                now = fingerprint(kind, value)
                if now is None and residue(kind, recorded):
                    raise Refused(f"the account is gone but its recorded home {residue(kind, recorded)} remains")
                if now is None:
                    out["result"] = "absent"
                elif now != recorded:
                    raise Refused(f"changed since it was recorded (now {now}); left in place for inspection")
                else:
                    remove(kind, value, recorded)
                    out["result"] = "removed" if fingerprint(kind, value) is None else "failed"
            except Refused as err:
                out.update(result="refused", reason=str(err))
            except Exception as err:  # noqa: BLE001 - one entry's error must not stop the others
                out.update(result="failed", reason=repr(err))
            bad += out["result"] in ("refused", "failed")
            print(json.dumps(out, sort_keys=True), flush=True)
        if bad == 0:
            sh("rm", "-rf", "--", rdir)
        return 1 if bad else 0
    if cmd == "absent" and len(argv) == 3:
        left = 0
        with open(argv[2]) as f:
            for line in f:
                if not line.strip():
                    continue
                e = json.loads(line)
                kind, value, recorded = e.get("kind"), e.get("value"), e.get("fp")
                try:
                    now = fingerprint(kind, value)
                    if now is None and residue(kind, recorded):
                        now = f"account gone, home remains: {residue(kind, recorded)}"
                except Refused as err:
                    now = f"unverifiable: {err}"
                if now is not None and (kind != "process" or now == recorded):
                    left += 1
                    print(json.dumps({"kind": kind, "value": value, "recorded": recorded, "now": now}, sort_keys=True))
        return 1 if left else 0
    sys.exit(__doc__)


if __name__ == "__main__":
    sys.exit(main(sys.argv))
