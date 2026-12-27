"""services_report.py: the one observer of the Services (doctor plan 2.7). `pilot.sh status` prints its text with the
lines and the STATUS=OK|DEGRADED verdict it printed before the report existed; response bodies never enter the report;
`pilot.sh status` creates nothing in QASPA_HOME."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import unittest
from unittest.mock import patch
from types import SimpleNamespace

import services_report

HERE = Path(__file__).resolve().parent
BOOT_ID = Path("/proc/sys/kernel/random/boot_id")
MARKER = "BODY-MARKER-5f1c"
CHECKS = {"chain": "ok", "freshness": "ok", "node_chain": "ok", "schema": "ok"}
COVERAGE = {"history_from_genesis": True, "history_start_hash": "aa" * 32, "network_name": "kaspa-devnet",
            "views": {"blocks": "full"}, "cursor": "bb" * 32, "cursor_daa_score": 120}


def report(**changes):
    base = {
        "schema": services_report.SCHEMA, "observed_at": "2026-12-20T10:00:00Z", "home": "/h",
        "bundle": {"status": "ok", "path": "/h/bundle", "commit": "c" * 40, "source_txt": "c" * 40,
                   "profile": {"chain_id": "11", "genesis_hash": "22", "admission_contract": 2, "network": "kaspa-devnet"}},
        "processes": [{"name": n, "pid": str(100 + i), "state": "running", "rss_mib": 10 + i, "exe": None, "cwd": None}
                      for i, n in enumerate(services_report.SERVICES)],
        "residents": {"status": "ok", "processes": []},
        "nodes": [{"index": i, "endpoint": f"127.0.0.1:{16610 + 100 * (i - 1)}", "status": "ok", "network": "kaspa-devnet",
                   "blocks": 130, "virtual_daa": 125, "pruning_point": "ee" * 32, "synced": True,
                   "identity": {"chain_id": "11", "genesis_hash": "22", "payment_version": 2, "match": True}}
                  for i in (1, 2, 3)],
        "ready": {"code": 200, "error": None, "body": {"status": "ready", "checks": CHECKS, "coverage": COVERAGE}},
        "cursor": {"cursor": "bb" * 32, "cursor_daa": 120, "behind": 0},
        "socket": {"handshake": {"code": 200, "ok": True, "error": None}, "ready": {"code": 200, "error": None}},
        "explorer": {"code": 200, "error": None},
    }
    for key, value in changes.items():
        base[key] = value
    return base


class Text(unittest.TestCase):
    """The text of `pilot.sh status` from the report: the format strings of the former heredoc, line by line."""

    def test_node_strings_are_escaped_only_in_text(self):
        dag = {"networkName": "réseau\n\x1b", "pruningPointHash": "a\b\x9b\u202e" + "f" * 20,
               "blockCount": 130, "virtualDaaScore": 125}
        with patch.object(services_report, "rpc", side_effect=[dag, {}]):
            node = services_report.node_view(1, "127.0.0.1:16610", {})
        self.assertEqual(node["network"], dag["networkName"])
        self.assertEqual(node["pruning_point"], dag["pruningPointHash"])
        r = report(nodes=[node])
        lines = services_report.text(r).splitlines()
        self.assertEqual(next(line for line in lines if line.startswith("  node 1 ")),
                         r"  node 1 127.0.0.1:16610: réseau\n\x1b blocks 130 virtual_daa 125 "
                         r"pruning_point a\x08\x9b\u202effffffffffff")
        self.assertFalse(services_report.healthy(r))

    def test_a_healthy_instance(self):
        self.assertEqual(services_report.text(report()), "\n".join([
            "  process          pid      state    rss_mib",
            "  indexer          100      running  10",
            "  api              101      running  11",
            "  socket           102      running  12",
            "  explorer         103      running  13",
            f"  node 1 127.0.0.1:16610: kaspa-devnet blocks 130 virtual_daa 125 pruning_point {'ee' * 8}",
            f"  node 2 127.0.0.1:16710: kaspa-devnet blocks 130 virtual_daa 125 pruning_point {'ee' * 8}",
            f"  node 3 127.0.0.1:16810: kaspa-devnet blocks 130 virtual_daa 125 pruning_point {'ee' * 8}",
            f"  /ready: ready checks {json.dumps(CHECKS, sort_keys=True)}",
            f"  coverage: history_from_genesis True start {'aa' * 32} network kaspa-devnet views {{\"blocks\": \"full\"}}",
            f"  cursor {'bb' * 32} daa 120; node 1 virtual daa 125; chain blocks between cursor and node 1 sink: 0 "
            "(cursor is the sink)",
            "  socket.io: handshake ok",
            "  socket.io node subscription: ready",
            "  explorer: HTTP 200",
        ]))
        self.assertTrue(services_report.healthy(report()))

    def test_every_degraded_source_makes_status_degraded(self):
        stopped = report()
        stopped["processes"][1] = {"name": "api", "pid": "-", "state": "stopped", "rss_mib": None, "exe": None, "cwd": None}
        lines = services_report.text(stopped).splitlines()
        self.assertEqual(lines[2], "  api              -        stopped ")
        unreachable = report()
        unreachable["nodes"][2] = {"index": 3, "endpoint": "127.0.0.1:16810", "status": "unavailable", "reason": "AioRpcError"}
        self.assertIn("  node 3 127.0.0.1:16810: UNREACHABLE (AioRpcError)", services_report.text(unreachable))
        no_ready = report(ready={"code": 502, "error": None, "body": None}, cursor=None)
        self.assertIn("  /ready: no answer (502)", services_report.text(no_ready))
        not_ready = report(ready={"code": 503, "error": None, "body": {"status": "not_ready", "checks": CHECKS,
                                                                        "coverage": COVERAGE}})
        cases = {
            "stopped service": stopped, "unreachable node": unreachable, "no /ready": no_ready, "not ready": not_ready,
            "cursor error": report(cursor={"cursor": "bb" * 32, "cursor_daa": 120, "behind": "error AioRpcError"}),
            "no handshake": report(socket={"handshake": {"code": 200, "ok": False, "error": None},
                                           "ready": {"code": 200, "error": None}}),
            "socket not subscribed": report(socket={"handshake": {"code": 200, "ok": True, "error": None},
                                                    "ready": {"code": 503, "error": None}}),
            "explorer down": report(explorer={"code": None, "error": "URLError"}),
        }
        for case, r in cases.items():
            self.assertFalse(services_report.healthy(r), case)
        self.assertIn("  socket.io: NO HANDSHAKE (200)", services_report.text(cases["no handshake"]))
        self.assertIn("  socket.io node subscription: NOT READY (503)", services_report.text(cases["socket not subscribed"]))
        self.assertIn("  explorer: HTTP None", services_report.text(cases["explorer down"]))

    def test_residents_and_extra_pid_files_are_shown_and_do_not_degrade(self):
        r = report(residents={"status": "ok", "processes": [{"pid": "77", "exe": "/h/bundle/built-cli/kaspad"}]})
        r["processes"].append({"name": "indexer-restored", "pid": "-", "state": "stopped", "rss_mib": None, "exe": None,
                               "cwd": None})
        text = services_report.text(r)
        self.assertIn("  WARNING: pid 77 runs /h/bundle/built-cli/kaspad from inside the Services bundle; move the pilot's "
                      "binary_dir outside /h/bundle", text)
        self.assertIn("  indexer-restored -        stopped ", text)
        self.assertTrue(services_report.healthy(r))


class Handler(BaseHTTPRequestHandler):
    routes = {}

    def do_GET(self):
        code, body = self.routes.get(self.path.split("?")[0], (404, b"none"))
        if code is None:
            time.sleep(30)  # a stuck source
            return
        self.send_response(code)
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *_):
        pass


class Collect(unittest.TestCase):
    def test_status_follows_selected_admission_on_every_node(self):
        for network, admission in (("devnet", 2), ("testnet-3", 3)):
            profile = {"chain_id": "ab" * 32, "genesis_hash": "cd" * 32, "admission_contract": admission,
                       "network": "kaspa-" + network}
            for observed in (None, 1, 2, 3):
                server = {"pqChainId": profile["chain_id"], "genesisHash": profile["genesis_hash"],
                          "pqPaymentVersion": observed, "networkId": network}
                with patch.object(services_report, "rpc", side_effect=[{"networkName": profile["network"]}, server]):
                    node = services_report.node_view(1, "node:1", profile)
                self.assertEqual(services_report.healthy(report(nodes=[node])), observed == admission)

    def test_node_identity_drops_oversized_hashes_without_matching_their_prefix(self):
        server = {"pqChainId": "AB" * 32, "genesisHash": "CD" * 32, "pqPaymentVersion": 2, "networkId": "devnet"}
        profile = {"chain_id": "ab" * 32, "genesis_hash": "cd" * 32, "admission_contract": 2, "network": "kaspa-devnet"}
        with patch.object(services_report, "rpc", side_effect=[{"networkName": "kaspa-devnet"}, server]):
            view = services_report.node_view(1, "node:1", profile)
        self.assertTrue(view["identity"]["match"])
        for field, key in (("chain_id", "pqChainId"), ("genesis_hash", "genesisHash")):
            with self.subTest(field=field), patch.object(services_report, "rpc", side_effect=[{}, {
                **server, key: server[key] + "0",
            }]):
                view = services_report.node_view(1, "node:1", profile)
                self.assertIsNone(view["identity"][field])
                self.assertFalse(view["identity"]["match"])

    def serve(self, routes):
        handler = type("H", (Handler,), {"routes": routes})
        server = ThreadingHTTPServer(("127.0.0.1", 0), handler)
        server.daemon_threads = True
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.shutdown)
        return f"http://127.0.0.1:{server.server_port}"

    def bundle(self):
        root = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, root, True)
        (root / "release-manifest.json").write_text(json.dumps(
            {"source": {"commit": "c" * 40}, "profile": {"chain_id": "11", "genesis_hash": "22", "admission_contract": 2, "network": "kaspa-devnet"}}))
        (root / "source.txt").write_text("c" * 40 + "\n")
        return root

    def collect(self, api, socket, explorer, lines=(), nodes=("127.0.0.1:1",)):
        args = SimpleNamespace(bundle=str(self.bundle()), home="/h", api=api, socket=socket, explorer=explorer,
                               nodes=list(nodes))
        return services_report.collect(args, list(lines))

    def test_bodies_never_enter_the_report(self):
        ready = {"status": "ready", "checks": CHECKS, "coverage": COVERAGE, "detail": MARKER}
        api = self.serve({"/ready": (200, json.dumps(ready).encode())})
        socket = self.serve({"/ws/socket.io/": (200, b'0{"sid":"abc","x":"' + MARKER.encode() + b'"}'),
                             "/ready": (503, MARKER.encode())})
        explorer = self.serve({"/": (200, MARKER.encode())})
        r = self.collect(api, socket, explorer, ["process indexer - stopped\n", "resident 77 /h/bundle/x\n"])
        self.assertNotIn(MARKER, json.dumps(r))
        self.assertEqual(r["ready"]["body"], {"status": "ready", "checks": CHECKS, "coverage": COVERAGE})
        self.assertEqual((r["socket"]["handshake"]["ok"], r["socket"]["ready"]["code"], r["explorer"]["code"]),
                         (True, 503, 200))
        self.assertEqual(r["processes"], [{"name": "indexer", "pid": "-", "state": "stopped", "rss_mib": None,
                                           "exe": None, "cwd": None}])
        self.assertEqual(r["residents"], {"status": "ok", "processes": [{"pid": "77", "exe": "/h/bundle/x"}]})
        self.assertEqual(r["nodes"][0]["status"], "unavailable")
        self.assertEqual(r["bundle"]["commit"], "c" * 40)

    def test_sources_are_asked_in_parallel_and_bounded(self):
        stuck = self.serve({"/ready": (None, b""), "/ws/socket.io/": (None, b""), "/": (None, b"")})
        started = time.monotonic()
        r = self.collect(stuck, stuck, stuck, ["resident-error\n"])
        self.assertLess(time.monotonic() - started, services_report.HTTP_TIMEOUT + 5)
        self.assertEqual((r["ready"]["code"], r["explorer"]["code"]), (None, None))
        self.assertEqual(r["residents"]["status"], "unavailable")


@unittest.skipUnless(BOOT_ID.exists(), "Linux /proc required (the bundle's platform)")
class PilotStatusWritesNothing(unittest.TestCase):
    """`pilot.sh status` on a home without run/, logs/ or backups/: it reports and creates nothing (plan 2.7, §5)."""

    def test_status_creates_nothing(self):
        home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, home, True)
        tool = home / "bundle/services/release-bundle"
        tool.mkdir(parents=True)
        shutil.copy(HERE / "services_report.py", tool)
        (home / "bundle/services/indexer").symlink_to(HERE.parent / "indexer")
        (home / "bundle/release-manifest.json").write_text(json.dumps(
            {"source": {"commit": "c" * 40}, "profile": {"chain_id": "11", "genesis_hash": "22", "admission_contract": 2, "network": "kaspa-devnet"}}))
        (home / "bundle/source.txt").write_text("c" * 40 + "\n")
        (home / "venv-indexer/bin").mkdir(parents=True)
        (home / "venv-indexer/bin/python").symlink_to(sys.executable)
        (home / "pilot.env").write_text("PILOT_INSTANCE=t1\nPILOT_NODE1_RPC=127.0.0.1:1\nPILOT_NODE1_BORSH=127.0.0.1:2\n"
                                        "PILOT_NODE2_RPC=127.0.0.1:3\nPILOT_NODE3_RPC=127.0.0.1:4\n"
                                        "PILOT_NODE1_APPDIR=/nonexistent\n")
        before = sorted(p.relative_to(home).as_posix() for p in home.rglob("*"))
        r = subprocess.run(["bash", str(HERE / "pilot.sh"), "status"], env={**os.environ, "QASPA_HOME": str(home)},
                           capture_output=True, text=True, timeout=120)
        self.assertEqual(r.returncode, 1, r.stdout + r.stderr)
        lines = r.stdout.splitlines()
        self.assertEqual(lines[0], f"instance t1 (QASPA_HOME {home})")
        self.assertEqual(lines[1], "  process          pid      state    rss_mib")
        self.assertIn("  indexer          -        stopped ", lines)
        self.assertIn("  node 1 127.0.0.1:1: UNREACHABLE", r.stdout)
        self.assertEqual(lines[-1], "STATUS=DEGRADED t1")
        after = sorted(p.relative_to(home).as_posix() for p in home.rglob("*") if "__pycache__" not in p.parts)
        self.assertEqual(after, before, "pilot.sh status created files")


if __name__ == "__main__":
    unittest.main()
