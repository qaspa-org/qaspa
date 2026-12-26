#!/usr/bin/env python3
"""`doctor` for the Services bundle (doctor plan, stage D2): one verdict with the reason and the next action of every
check, judged on the one services report (`ops.sh services_report`, the report `pilot.sh status` prints). Read-only:
it creates and changes nothing, reads no credentials (not services.env), and refuses to run as root.

  doctor.py --home QASPA_HOME --layout pilot|runbook [--logs DIR] [--launcher PILOT_PY --launcher-home DIR]
            [--json] -- NODE_RPC...

Output: text on a terminal, `qaspa.doctor.v1` JSON otherwise or with --json. Exit 0 ok, 10 warn, 11 fail,
12 incomplete, 2 invalid arguments or run as root, 1 internal error. Ends within 15 s.
"""
import argparse
import json
import os
from pathlib import Path
import signal
import subprocess
import sys
import threading
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))  # run isolated (-I): only this verified bundle's own modules
import pgconn  # noqa: E402
import services_report  # noqa: E402

SCHEMA = "qaspa.doctor.v1"
DEADLINE_S = 15
PROBE_TIMEOUT_S = 5
GIB = 1 << 30
DISK_MIN_BYTES, DISK_MIN_FRACTION = GIB, 0.05
CATALOG = json.loads((HERE / "doctor_catalog.json").read_text())
EXITS = {"ok": 0, "warn": 10, "fail": 11, "incomplete": 12}
ORDER = ("ok", "info", "not_applicable", "warn", "unavailable", "fail")


def check(id_, status, reason, action=None, cause=None):
    return {"id": id_, "status": status, "cause": cause if status == "unavailable" else None, "reason": reason,
            "action": None if status in ("ok", "info", "not_applicable") else action}


def unavailable(id_, section, action):
    cause = section.get("cause") if section.get("cause") in ("permission", "deadline", "error") else "error"
    return check(id_, "unavailable", section.get("reason") or "not observed", action, cause)


# --- judges: pure functions of the facts; a missing or unreadable fact never yields ok, info or not_applicable ---

def report_of(f):
    r = f.get("report")
    return r if isinstance(r, dict) and r.get("schema") == services_report.SCHEMA else None


def processes(f):
    r = report_of(f)
    if r is None:
        return unavailable("services.processes", f.get("report") or {}, "check_report")
    states = {p.get("name"): p.get("state") for p in r.get("processes") or []}
    missing = [s for s in services_report.SERVICES if states.get(s) not in ("running", "stopped", "unverified")]
    if missing:
        return check("services.processes", "unavailable", f"no process state for {', '.join(missing)}", "check_report", "error")
    unverified = [s for s in services_report.SERVICES if states[s] == "unverified"]
    if unverified:
        return check("services.processes", "fail", f"unverified pid file: {', '.join(unverified)}", "unverified_process")
    stopped = [s for s in services_report.SERVICES if states[s] != "running"]
    if stopped:
        return check("services.processes", "fail", f"stopped: {', '.join(stopped)}", "start_services")
    return check("services.processes", "ok", "indexer, api, socket and explorer run")


def bundle(f):
    r = report_of(f)
    if r is None:
        return unavailable("services.bundle", f.get("report") or {}, "check_report")
    b = r.get("bundle") or {}
    if b.get("status") != "ok":
        return unavailable("services.bundle", b, "check_bundle")
    if not b.get("commit") or b.get("source_txt") != b.get("commit"):
        return check("services.bundle", "fail", f"source.txt {b.get('source_txt')} is not the manifest commit {b.get('commit')}",
                     "verify_installed_bundle")
    root, home = b.get("path") or "", r.get("home") or ""
    expected = {"indexer": ("exe", f"{root}/services/bin/qaspa-indexer"), "api": ("exe", f"{root}/services/bin/api"),
                "socket": ("cwd", f"{root}/services/socket"), "explorer": ("cwd", f"{home}/explorer")}
    running = [p for p in r.get("processes") or [] if p.get("name") in expected and p.get("state") == "running"]
    if not running:
        return check("services.bundle", "unavailable", "no Service runs, so none can be compared (services.processes)",
                     "start_services", "error")
    wrong = []
    for p in running:
        kind, want = expected[p["name"]]
        seen = p.get(kind)
        if not seen:
            return check("services.bundle", "unavailable", f"the {kind} of {p['name']} (pid {p.get('pid')}) is not readable",
                         "check_proc", "permission")
        if os.path.realpath(seen) != os.path.realpath(want):
            wrong.append(f"{p['name']} {kind} {seen}, not {want}")
    if wrong:
        return check("services.bundle", "fail", "; ".join(wrong), "verify_installed_bundle")
    return check("services.bundle", "ok", f"{len(running)} running Service(s) from the installed bundle {b['commit'][:12]}")


def resident(f):
    r = report_of(f)
    if r is None:
        return unavailable("services.bundle_resident", f.get("report") or {}, "check_report")
    residents = r.get("residents") or {}
    if residents.get("status") != "ok" or not isinstance(residents.get("processes"), list):
        return check("services.bundle_resident", "unavailable", "the bundle path could not be resolved", "check_bundle", "error")
    if residents["processes"]:
        named = "; ".join(f"pid {p.get('pid')} {p.get('exe')}" for p in residents["processes"])
        return check("services.bundle_resident", "warn", f"running from inside the bundle: {named}", "move_out_of_bundle")
    return check("services.bundle_resident", "ok", "no other process runs from inside the bundle")


def nodes(f):
    r = report_of(f)
    if r is None:
        return unavailable("services.nodes", f.get("report") or {}, "check_report")
    ns = r.get("nodes")
    if not isinstance(ns, list) or not ns:
        return check("services.nodes", "unavailable", "no node in the report", "check_report", "error")
    foreign = [n for n in ns if n.get("status") == "ok" and (n.get("identity") or {}).get("match") is not True]
    if foreign:
        return check("services.nodes", "fail", "; ".join(
            f"node {n.get('index')} {n.get('endpoint')} serves chain {(n.get('identity') or {}).get('chain_id')}" for n in foreign),
            "wrong_chain")
    down = [n for n in ns if n.get("status") != "ok"]
    if down:
        return check("services.nodes", "fail", "; ".join(
            f"node {n.get('index')} {n.get('endpoint')} does not answer ({n.get('reason')})" for n in down), "pilot_node_down")
    syncing = [n for n in ns if n.get("synced") is not True]
    if syncing:
        return check("services.nodes", "warn", "syncing: " + ", ".join(f"node {n.get('index')}" for n in syncing), "wait_for_sync")
    return check("services.nodes", "ok", f"{len(ns)} node(s) answer, serve this bundle's chain and are synced")


def ready_checks(f, id_):
    """The /ready body's checks, or the unavailable check of `id_` when there is none."""
    r = report_of(f)
    if r is None:
        return None, unavailable(id_, f.get("report") or {}, "check_report")
    ready = r.get("ready") or {}
    body = ready.get("body")
    if not isinstance(body, dict) or not isinstance(body.get("checks"), dict):
        return None, check(id_, "unavailable", f"/ready did not answer ({ready.get('code') or ready.get('error')})",
                           "api_unreachable", "error")
    return body, None


def ready(f):
    body, missing = ready_checks(f, "services.ready")
    if missing:
        return missing
    if body.get("status") == "ready":
        return check("services.ready", "ok", "ready")
    failing = ", ".join(f"{k}={v}" for k, v in sorted(body["checks"].items()) if v != "ok")
    return check("services.ready", "fail", f"{body.get('status')}: {failing or 'no failing check named'}", "ready_not_ready")


def chain(f):
    body, missing = ready_checks(f, "services.chain")
    if missing:
        return missing
    values = (body["checks"].get("chain"), body["checks"].get("node_chain"))
    if "wrong_chain" in values:
        return check("services.chain", "fail", "the index belongs to another chain (chain=wrong_chain)", "wrong_chain")
    if "unconfigured" in values:
        return check("services.chain", "fail", "the API has no expected chain (unconfigured)", "configure_chain")
    if values == ("ok", "ok"):
        return check("services.chain", "ok", "the index and the API's node serve this bundle's chain")
    return check("services.chain", "unavailable", f"chain={values[0]}, node_chain={values[1]}", "check_chain_source", "error")


def lag(f):
    body, missing = ready_checks(f, "services.lag")
    if missing:
        return missing
    freshness = body["checks"].get("freshness")
    cursor = report_of(f).get("cursor")
    if freshness == "ok" and isinstance(cursor, dict) and str(cursor.get("behind")).startswith("error"):
        # pilot.sh status calls this DEGRADED: node 1 did not answer where the cursor is on its chain
        return check("services.lag", "unavailable", f"node 1 did not place the cursor on its chain ({cursor['behind']})",
                     "check_chain_source", "error")
    if freshness == "ok":
        return check("services.lag", "ok", "the index is within READY_MAX_DAA_LAG of the node")
    if freshness == "stale":
        return check("services.lag", "fail", "the index is behind the node by more than READY_MAX_DAA_LAG", "indexer_behind")
    if freshness == "node_behind_index":
        return check("services.lag", "fail", "the node is behind the index", "check_node_behind_index")
    return check("services.lag", "unavailable", f"freshness={freshness}", "check_chain_source", "error")


def schema(f):
    body, missing = ready_checks(f, "services.schema")
    if missing:
        return missing
    value = body["checks"].get("schema")
    if value == "ok":
        return check("services.schema", "ok", "the database schema is the one this bundle reads")
    if value in ("outdated", "newer_than_supported"):
        return check("services.schema", "fail", f"schema={value}", "schema_mismatch")
    return check("services.schema", "unavailable", f"schema={value}; database={body['checks'].get('database')}",
                 "check_database", "error")


def socket(f):
    r = report_of(f)
    if r is None:
        return unavailable("services.socket", f.get("report") or {}, "check_report")
    s = r.get("socket") or {}
    h, rd = s.get("handshake") or {}, s.get("ready") or {}
    if h.get("code") is None and rd.get("code") is None:
        return check("services.socket", "unavailable", f"no answer ({h.get('error') or rd.get('error')})", "socket_down", "error")
    if h.get("ok") is True and rd.get("code") == 200:
        return check("services.socket", "ok", "handshake ok, node subscription ready")
    return check("services.socket", "fail", f"handshake {'ok' if h.get('ok') else h.get('code')}, subscription {rd.get('code')}",
                 "socket_down")


def explorer(f):
    r = report_of(f)
    if r is None:
        return unavailable("services.explorer", f.get("report") or {}, "check_report")
    code = (r.get("explorer") or {}).get("code")
    if code is None:
        return check("services.explorer", "unavailable", f"no answer ({(r.get('explorer') or {}).get('error')})",
                     "explorer_down", "error")
    if code == 200:
        return check("services.explorer", "ok", "HTTP 200")
    return check("services.explorer", "fail", f"HTTP {code}", "explorer_down")


def disk(f):
    d = f.get("disk") or {}
    if d.get("status") != "ok" or not isinstance(d.get("volumes"), list) or not d["volumes"]:
        return unavailable("services.disk", d, "check_disk")
    low = []
    for v in d["volumes"]:
        free, total = v.get("available_bytes"), v.get("total_bytes")
        if not isinstance(free, int) or not isinstance(total, int) or total <= 0:
            return check("services.disk", "unavailable", f"no free space value for {v.get('path')}", "check_disk", "error")
        if free < max(DISK_MIN_BYTES, DISK_MIN_FRACTION * total):
            low.append(f"{v.get('path')}: {free / GIB:.1f} GiB free of {total / GIB:.1f} GiB")
    if low:
        return check("services.disk", "warn", "; ".join(low), "free_disk")
    return check("services.disk", "ok", "; ".join(f"{v['path']}: {v['available_bytes'] / GIB:.1f} GiB free" for v in d["volumes"]))


def db_disk(_):
    # by construction: doctor does not read services.env, so it never knows where the database lives (plan 10.15)
    return check("services.db_disk", "not_applicable",
                 "the database's volume is not visible to doctor (it reads no services.env); check it on the database host")


def miners(f):
    m = f.get("miners") or {}
    if m.get("status") == "not_applicable" and m.get("reason"):
        return check("services.miners", "not_applicable", m["reason"])
    if m.get("status") != "ok" or not isinstance(m.get("miners"), dict):
        return unavailable("services.miners", m, "check_launcher")
    if not m["miners"]:
        return check("services.miners", "info", "the launcher reports no miner")
    idle = []
    for name, miner in sorted(m["miners"].items()):
        state = ((miner or {}).get("process") or {}).get("state")
        accepted = ((miner or {}).get("stats") or {}).get("accepted_submissions")
        if state != "running":
            idle.append(f"{name} {state}")
        elif not isinstance(accepted, int) or accepted < 1:
            idle.append(f"{name} has no accepted submission yet")
    if idle:
        return check("services.miners", "info", "; ".join(idle))
    return check("services.miners", "ok", f"{len(m['miners'])} miner(s) run with accepted submissions")


def host_clock(f):
    c = f.get("clock") or {}
    if c.get("status") == "not_applicable" and c.get("container"):
        return check("host.clock", "not_applicable", f"container ({c['container']}): the host owns the clock")
    if c.get("status") == "ok":
        if c.get("ntp_synchronized") == "yes":
            return check("host.clock", "ok", "NTPSynchronized=yes")
        if c.get("ntp_synchronized") == "no":
            return check("host.clock", "warn", "NTPSynchronized=no", "check_ntp")
        return check("host.clock", "unavailable", "no NTPSynchronized value", "check_clock_source", "error")
    return unavailable("host.clock", c, "check_clock_source")


# (id, judge, the facts it depends on): the property test mutates each dependency
CHECKS = [
    ("services.processes", processes, ["/report/processes"]),
    ("services.bundle", bundle, ["/report/bundle", "/report/processes", "/report/home"]),
    ("services.bundle_resident", resident, ["/report/residents"]),
    ("services.nodes", nodes, ["/report/nodes"]),
    ("services.ready", ready, ["/report/ready"]),
    ("services.chain", chain, ["/report/ready"]),
    ("services.lag", lag, ["/report/ready"]),  # a cursor error only downgrades it (pilot.sh status DEGRADED)
    ("services.schema", schema, ["/report/ready"]),
    ("services.socket", socket, ["/report/socket"]),
    ("services.explorer", explorer, ["/report/explorer"]),
    ("services.disk", disk, ["/disk"]),
    ("services.db_disk", db_disk, []),
    ("services.miners", miners, ["/miners"]),
    ("host.clock", host_clock, ["/clock"]),
]


def judge(facts):
    """Every check; a judge that cannot read a malformed fact is unavailable, never ok."""
    checks = []
    for id_, j, _ in CHECKS:
        try:
            checks.append(j(facts))
        except (AttributeError, KeyError, TypeError, ValueError, IndexError):
            checks.append(check(id_, "unavailable", "the facts are malformed", "check_report", "error"))
    return checks


def verdict(checks):
    statuses = {c["status"] for c in checks}
    for name, status in (("fail", "fail"), ("incomplete", "unavailable"), ("warn", "warn")):
        if status in statuses:
            return name, EXITS[name]
    return "ok", 0


def action_text(key, layout):
    entry = CATALOG["actions"][key]
    text = entry["text"] if isinstance(entry["text"], str) else entry["text"][layout]
    return text, f"{CATALOG['docs'][layout]} {entry['doc'][layout]}"


# --- probes: bounded, read-only ---

def run_bounded(argv, timeout, env=None):
    """stdout of a command in its own process group; the whole group is killed at the timeout."""
    p = subprocess.Popen(argv, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                         start_new_session=True, env=env)
    try:
        out, _ = p.communicate(timeout=max(timeout, 0.1))
    except subprocess.TimeoutExpired:
        os.killpg(p.pid, signal.SIGKILL)
        p.wait()
        raise
    if p.returncode != 0:
        raise RuntimeError(f"exit {p.returncode}")
    return out.decode(errors="replace")


def report_probe(home, node_rpcs, deadline):
    ops = HERE / "ops.sh"
    script = '. "$1"; shift; services_report "$@"'
    env = {**os.environ, "QASPA_HOME": home}
    try:
        out = run_bounded(["bash", "-c", script, "doctor", str(ops), *node_rpcs], deadline - time.monotonic(), env)
        return json.loads(out)
    except subprocess.TimeoutExpired:
        return {"status": "unavailable", "cause": "deadline", "reason": f"the services report did not finish within {DEADLINE_S} s"}
    except (RuntimeError, ValueError, OSError) as e:
        return {"status": "unavailable", "cause": "error", "reason": f"the services report failed ({type(e).__name__}: {e})"}


def disk_probe(home, logs):
    volumes, seen = [], set()
    for path in (home, f"{home}/backups", logs or f"{home}/logs"):
        if not os.path.isdir(path):
            continue  # nothing written there yet: its volume is the one of QASPA_HOME, checked above
        try:
            st = os.statvfs(path)
            device = os.stat(path).st_dev
        except OSError as e:
            return {"status": "unavailable", "cause": "error", "reason": f"statvfs {path}: {e.strerror}"}
        if device in seen:
            continue
        seen.add(device)
        volumes.append({"path": path, "available_bytes": st.f_bavail * st.f_frsize, "total_bytes": st.f_blocks * st.f_frsize})
    if not volumes:
        return {"status": "unavailable", "cause": "error", "reason": f"{home} is not a directory"}
    return {"status": "ok", "volumes": volumes}


def clock_probe():
    container = None
    try:
        name = run_bounded(["systemd-detect-virt", "--container"], PROBE_TIMEOUT_S).strip()
        container = name if name and name != "none" else None
    except (OSError, RuntimeError, subprocess.TimeoutExpired):
        container = next((f"marker {m}" for m in ("/.dockerenv", "/run/.containerenv") if os.path.exists(m)), None)
    if container:
        return {"status": "not_applicable", "container": container}
    try:
        value = run_bounded(["timedatectl", "show", "--property", "NTPSynchronized", "--value"], PROBE_TIMEOUT_S)
        return {"status": "ok", "ntp_synchronized": value.strip()}
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as e:
        return {"status": "unavailable", "cause": "error", "reason": f"timedatectl: {type(e).__name__}"}


def miners_probe(launcher, launcher_home):
    if not launcher:
        return {"status": "not_applicable", "reason": "no C/N launcher on this host (PILOT_LAUNCHER is not set)"}
    try:
        out = run_bounded([sys.executable, "-I", launcher, "--home", launcher_home or "", "status", "--json"], PROBE_TIMEOUT_S)
        return {"status": "ok", "miners": json.loads(out).get("miners")}
    except subprocess.TimeoutExpired:
        return {"status": "unavailable", "cause": "deadline", "reason": "pilot.py status --json did not answer in time"}
    except (OSError, RuntimeError, ValueError, AttributeError) as e:
        return {"status": "unavailable", "cause": "error", "reason": f"pilot.py status --json failed ({type(e).__name__})"}


def redact_json(value):
    if isinstance(value, str):
        return pgconn.redact(value)
    if isinstance(value, list):
        return [redact_json(v) for v in value]
    if isinstance(value, dict):
        return {k: redact_json(v) for k, v in value.items()}
    return value


def result(facts, layout, started):
    checks = judge(facts)
    name, code = verdict(checks)
    rows = []
    for c in checks:
        text, doc = action_text(c["action"], layout) if c["action"] else (None, None)
        rows.append({"id": c["id"], "status": c["status"], "cause": c["cause"], "reason": c["reason"],
                     "next_action": text, "doc": doc})
    report = facts.get("report")
    commit = ((report or {}).get("bundle") or {}).get("commit") if report_of(facts) else None
    doc = {"schema": SCHEMA, "tool": f"services-bundle {commit or 'unknown'}",
           "observed_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()),
           "deadline_ms": DEADLINE_S * 1000, "elapsed_ms": int((time.monotonic() - started) * 1000),
           "verdict": name, "checks": rows, "observation": report if isinstance(report, dict) else {}}
    return redact_json(doc), code


def text(doc):
    lines = []
    for c in doc["checks"]:
        lines.append(f"{c['id']:<26} {c['status']:<15} {services_report.terminal_field(c['reason'])}")
        if c["next_action"]:
            lines.append(f"{'':<26} {'':<15} → {c['next_action']} ({c['doc']})")
    lines.append(f"doctor: {doc['verdict']} (exit {EXITS[doc['verdict']]})")
    return pgconn.redact("\n".join(lines))


class RenderTimeout(Exception):
    pass


def render(facts, layout, started, deadline, as_json):
    def format_result(observations):
        doc, code = result(observations, layout, started)
        return (json.dumps(doc, sort_keys=True) if as_json else text(doc)), code

    def expire(*_):
        raise RenderTimeout

    previous = signal.signal(signal.SIGALRM, expire)
    try:
        remaining = deadline - time.monotonic()
        if remaining > 0:
            try:
                signal.setitimer(signal.ITIMER_REAL, remaining)
                rendered = format_result(facts)
            finally:
                signal.setitimer(signal.ITIMER_REAL, 0)
            if time.monotonic() < deadline:
                return rendered
    except RenderTimeout:
        pass
    finally:
        signal.signal(signal.SIGALRM, previous)
    # Keep the normal schema, verdict and actions without touching any of the collected data.
    expired = {"status": "unavailable", "cause": "deadline", "reason": "diagnostic rendering exceeded its time budget"}
    return format_result(dict.fromkeys(("report", "disk", "clock", "miners"), expired))


def main(argv=None):
    parser = argparse.ArgumentParser(prog="doctor.py", description=__doc__.split("\n\n")[0])
    parser.add_argument("--home", required=True)
    parser.add_argument("--layout", choices=("pilot", "runbook"), required=True)
    parser.add_argument("--logs")
    parser.add_argument("--launcher")
    parser.add_argument("--launcher-home")
    parser.add_argument("--json", action="store_true")
    parser.add_argument("nodes", nargs="*")
    args = parser.parse_args(argv)
    if os.geteuid() == 0:
        print("doctor: refused as root; run it as the owner of QASPA_HOME (root would run that user's files)", file=sys.stderr)
        return 2
    started = time.monotonic()
    deadline = started + DEADLINE_S
    facts, threads = {}, []

    def probe(key, fn, *a):
        def run():
            facts[key] = fn(*a)
        t = threading.Thread(target=run, daemon=True)
        t.start()
        threads.append((key, t))

    probe("report", report_probe, args.home, args.nodes, deadline - 0.5)
    probe("disk", disk_probe, args.home, args.logs)
    probe("clock", clock_probe)
    probe("miners", miners_probe, args.launcher, args.launcher_home)
    # Reserve time to render the result, with a final margin for the small fallback.
    render_deadline = deadline - 0.1
    for key, t in threads:
        t.join(max(deadline - 0.25 - time.monotonic(), 0))
        if t.is_alive():
            facts[key] = {"status": "unavailable", "cause": "deadline", "reason": f"not observed within {DEADLINE_S} s"}
    out, code = render(dict(facts), args.layout, started, render_deadline, args.json or not sys.stdout.isatty())
    sys.stdout.write(out + "\n")
    sys.stdout.flush()
    os._exit(code)  # a probe thread stuck past the deadline must not hold the process


if __name__ == "__main__":
    try:
        sys.exit(main())
    except SystemExit:
        raise
    except BaseException:
        print("doctor: internal error", file=sys.stderr)  # no traceback: it could carry a value (plan §5)
        sys.stdout.flush()
        os._exit(1)
