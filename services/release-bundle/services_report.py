#!/usr/bin/env python3
"""The one observer of this installation's Services (doctor plan 2.7): `pilot.sh status` prints it as text and
`doctor.py` judges it. Read-only: it creates and changes nothing.

  services_report.py collect --bundle B --home QASPA_HOME --api URL --socket URL --explorer URL -- NODE_RPC...
      reads `process NAME PID STATE` and `resident PID EXE` lines (ops.sh services_report) on stdin and prints the
      JSON report. Every source has its own timeout and they are asked in parallel, so the report is bounded in time.
  services_report.py text
      reads the report on stdin and prints the lines `pilot.sh status` printed before the report existed; exit 0 when
      the Services are healthy, 1 when degraded (`STATUS=OK|DEGRADED`).

Response bodies never enter the report: only status codes and parsed fields (plan §5).
"""
import argparse
import asyncio
from concurrent.futures import ThreadPoolExecutor
import json
import os
from pathlib import Path
import sys
import time
import urllib.error
import urllib.request

SCHEMA = "qaspa.services.report.v1"
SERVICES = ("indexer", "api", "socket", "explorer")
HTTP_TIMEOUT = 10
RPC_TIMEOUT = 10
INDEXER = Path(__file__).resolve().parents[1] / "indexer"


def http_get(url, marker=None):
    """(code, parsed JSON or None, short error, whether the body holds `marker`); the body itself is never kept."""
    try:
        with urllib.request.urlopen(url, timeout=HTTP_TIMEOUT) as r:
            code, body = r.status, r.read()
    except urllib.error.HTTPError as e:
        code, body = e.code, e.read()
    except Exception as e:  # unreachable, timeout, protocol error
        return None, None, type(e).__name__, False
    found = marker is not None and marker in body
    try:
        return code, json.loads(body), None, found
    except ValueError:
        return code, None, None, found


def rpc(endpoint, command, params=None):
    sys.path.insert(0, str(INDEXER))
    from kaspad.KaspadClient import KaspadClient
    host, port = endpoint.rsplit(":", 1)
    response = asyncio.run(KaspadClient(host, port).request(command, params or {}, timeout=RPC_TIMEOUT))
    body = response[command[:-7] + "Response"]
    if body.get("error"):
        raise RuntimeError(f"{command}: {body['error'].get('message', 'error')}")
    return body


def identity_hash(value):
    # GetServerInfo sends RpcHash as hex (32 bytes); never retain an oversized field or a prefix of it.
    if isinstance(value, str) and 0 < len(value) <= 64 and value.isascii():
        return value.lower()
    return None


def node_view(index, endpoint, profile):
    try:
        dag = rpc(endpoint, "getBlockDagInfoRequest")
        server = rpc(endpoint, "getServerInfoRequest")
    except Exception as e:
        return {"index": index, "endpoint": endpoint, "status": "unavailable", "reason": type(e).__name__}
    theirs = {"chain_id": identity_hash(server.get("pqChainId")),
              "genesis_hash": identity_hash(server.get("genesisHash")),
              "payment_version": int(server["pqPaymentVersion"]) if server.get("pqPaymentVersion") else None}
    expected = (profile.get("chain_id"), profile.get("genesis_hash"), profile.get("admission_contract"))
    observed = (theirs["chain_id"], theirs["genesis_hash"], theirs["payment_version"])
    return {"index": index, "endpoint": endpoint, "status": "ok", "network": dag.get("networkName"),
            "blocks": int(dag.get("blockCount") or 0), "virtual_daa": int(dag.get("virtualDaaScore") or 0),
            "pruning_point": dag.get("pruningPointHash") or "", "synced": bool(server.get("isSynced")),
            "identity": {**theirs, "match": None not in observed and observed == expected
                         and not any(server.get(k) for k in ("hasStealthSupport", "hasMldsaMaster", "mldsaMasterEnabled"))
                         and server.get("mldsaMasterActivationDaa") is None
                         and dag.get("networkName") == profile.get("network")
                         and server.get("networkId") == profile.get("network", "").removeprefix("kaspa-")}}


def cursor_view(node, cursor):
    try:
        r = rpc(node, "getVirtualSelectedParentChainFromBlockRequest",
                {"startHash": cursor, "includeAcceptedTransactionIds": False})
        return len(r.get("addedChainBlockHashes") or [])
    except Exception as e:
        return f"error {type(e).__name__}"


def proc_view(name, pid, state):
    view = {"name": name, "pid": pid, "state": state, "rss_mib": None, "exe": None, "cwd": None}
    if state == "running" and pid.isdigit():
        try:
            rss = next(l for l in Path(f"/proc/{pid}/status").read_text().splitlines() if l.startswith("VmRSS:"))
            view["rss_mib"] = int("%.0f" % (int(rss.split()[1]) / 1024))
        except (OSError, StopIteration, ValueError):
            pass
        for key, link in (("exe", "exe"), ("cwd", "cwd")):
            try:
                view[key] = os.readlink(f"/proc/{pid}/{link}")
            except OSError:
                pass
    return view


def collect(args, lines):
    bundle = Path(args.bundle)
    try:
        manifest = json.loads((bundle / "release-manifest.json").read_text())
        source_txt = (bundle / "source.txt").read_text().strip()
        bundle_view = {"status": "ok", "path": str(bundle), "commit": manifest["source"]["commit"],
                       "source_txt": source_txt, "profile": {k: manifest["profile"][k] for k in ("chain_id", "genesis_hash", "admission_contract", "network")}}
    except (OSError, ValueError, KeyError) as e:
        bundle_view = {"status": "unavailable", "path": str(bundle), "reason": f"{type(e).__name__} reading the bundle manifest"}
    processes, residents, residents_status = [], [], "ok"
    for line in lines:
        parts = line.rstrip("\n").split(" ", 3)
        if parts[0] == "process" and len(parts) == 4:
            processes.append(proc_view(*parts[1:]))
        elif parts[0] == "resident" and len(parts) >= 3:
            residents.append({"pid": parts[1], "exe": " ".join(parts[2:])})
        elif parts[0] == "resident-error":
            residents_status = "unavailable"
    profile = bundle_view.get("profile", {})
    with ThreadPoolExecutor(max_workers=8) as pool:
        nodes = [pool.submit(node_view, i, n, profile) for i, n in enumerate(args.nodes, 1)]
        ready = pool.submit(http_get, f"{args.api}/ready")
        # a socket.io open packet: only whether it carries a session id is kept
        handshake = pool.submit(http_get, f"{args.socket}/ws/socket.io/?EIO=4&transport=polling", b'"sid"')
        socket_ready = pool.submit(http_get, f"{args.socket}/ready")
        explorer = pool.submit(http_get, f"{args.explorer}/")
        nodes = [n.result() for n in nodes]
        code, parsed, error, _ = ready.result()
        ready_view = {"code": code, "error": error,
                      "body": ({k: parsed.get(k) for k in ("status", "checks", "coverage")} if isinstance(parsed, dict)
                               else None)}
        cursor = (ready_view["body"] or {}).get("coverage", {}) if ready_view["body"] else {}
        behind = None
        if cursor.get("cursor") and nodes and nodes[0]["status"] == "ok":
            behind = pool.submit(cursor_view, nodes[0]["endpoint"], cursor["cursor"]).result()
        h_code, _, h_error, sid = handshake.result()
        s_code, _, s_error, _ = socket_ready.result()
        e_code, _, e_error, _ = explorer.result()
    handshake_ok = h_code == 200 and sid
    return {
        "schema": SCHEMA, "observed_at": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "home": args.home,
        "bundle": bundle_view, "processes": processes,
        "residents": {"status": residents_status, "processes": residents},
        "nodes": nodes, "ready": ready_view,
        "cursor": None if behind is None else {"cursor": cursor.get("cursor"), "cursor_daa": cursor.get("cursor_daa_score"),
                                               "behind": behind},
        "socket": {"handshake": {"code": h_code, "ok": handshake_ok, "error": h_error},
                   "ready": {"code": s_code, "error": s_error}},
        "explorer": {"code": e_code, "error": e_error},
    }


def healthy(report):
    """The verdict `pilot.sh status` always printed as STATUS=OK|DEGRADED."""
    by_name = {p["name"]: p for p in report["processes"]}
    return (all(by_name.get(s, {}).get("state") == "running" for s in SERVICES)
            and bool(report["nodes"])
            and all(n["status"] == "ok" and n["identity"]["match"] for n in report["nodes"])
            and (report["ready"]["body"] or {}).get("status") == "ready"
            and not (report["cursor"] and str(report["cursor"]["behind"]).startswith("error "))
            and report["socket"]["handshake"]["ok"] and report["socket"]["ready"]["code"] == 200
            and report["explorer"]["code"] == 200)


def terminal_field(value):
    """Show control characters as literal escapes without changing printable text."""
    return "".join(c if c.isprintable() else repr(c)[1:-1] for c in str(value))


def text(report):
    """The `pilot.sh status` lines between its first line and STATUS=: one renderer for the one report."""
    out = ["  %-16s %-8s %-8s %s" % ("process", "pid", "state", "rss_mib")]
    for p in report["processes"]:
        if p["state"] == "running":
            out.append("  %-16s %-8s %-8s %s" % (p["name"], p["pid"], "running", "" if p["rss_mib"] is None else p["rss_mib"]))
        else:
            out.append("  %-16s %-8s %-8s" % (p["name"], p["pid"], p["state"]))
    for r in report["residents"]["processes"]:
        out.append(f"  WARNING: pid {r['pid']} runs {r['exe']} from inside the Services bundle; move the pilot's "
                   f"binary_dir outside {report['bundle']['path']}")
    virtual = {}
    for n in report["nodes"]:
        if n["status"] == "ok":
            virtual[n["index"]] = n["virtual_daa"]
            out.append(f"  node {n['index']} {n['endpoint']}: {terminal_field(n['network'])} "
                       f"blocks {n['blocks']} virtual_daa {n['virtual_daa']} "
                       f"pruning_point {terminal_field(n['pruning_point'][:16])}")
        else:
            out.append(f"  node {n['index']} {n['endpoint']}: UNREACHABLE ({n['reason']})")
    ready = report["ready"]["body"]
    if not ready:
        out.append(f"  /ready: no answer ({report['ready']['code']})")
    else:
        c = ready.get("coverage") or {}
        out.append(f"  /ready: {terminal_field(ready.get('status'))} checks {json.dumps(ready.get('checks'), sort_keys=True)}")
        out.append(f"  coverage: history_from_genesis {terminal_field(c.get('history_from_genesis'))} "
                   f"start {terminal_field(c.get('history_start_hash'))} network {terminal_field(c.get('network_name'))} "
                   f"views {json.dumps(c.get('views'), sort_keys=True)}")
        cursor = report["cursor"]
        if cursor and 1 in virtual:
            behind = cursor["behind"]
            out.append(f"  cursor {terminal_field(cursor['cursor'])} daa {terminal_field(cursor['cursor_daa'])}; "
                       f"node 1 virtual daa {virtual[1]}; "
                       f"chain blocks between cursor and node 1 sink: {behind}" + (" (cursor is the sink)" if behind == 0 else ""))
    h, s = report["socket"]["handshake"], report["socket"]["ready"]
    out.append("  socket.io: " + ("handshake ok" if h["ok"] else f"NO HANDSHAKE ({h['code']})"))
    out.append("  socket.io node subscription: " + ("ready" if s["code"] == 200 else f"NOT READY ({s['code']})"))
    out.append(f"  explorer: HTTP {report['explorer']['code']}")
    return "\n".join(out)


def main(argv=None):
    parser = argparse.ArgumentParser(prog="services_report.py", description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    c = sub.add_parser("collect")
    for name in ("bundle", "home", "api", "socket", "explorer"):
        c.add_argument(f"--{name}", required=True)
    c.add_argument("nodes", nargs="*")
    sub.add_parser("text")
    args = parser.parse_args(argv)
    if args.command == "collect":
        print(json.dumps(collect(args, sys.stdin.readlines()), sort_keys=True))
        return 0
    report = json.load(sys.stdin)
    print(text(report))
    return 0 if healthy(report) else 1


if __name__ == "__main__":
    sys.exit(main())
