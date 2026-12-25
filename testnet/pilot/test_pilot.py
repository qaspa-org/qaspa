"""Launcher behavior with real disposable processes; no node/mining qualification."""
import copy
import json
import os
from pathlib import Path
import signal
import socket
import subprocess
import sys
import tempfile
import time
import unittest
from unittest import mock

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(ROOT / "testing/fixtures"))
import pilot
from pq_payment_v1 import bech32m

PROFILE = json.loads(subprocess.check_output(
    [sys.executable, str(ROOT / "testing/fixtures/pq_genesis_reference.py")], text=True))
PORTS = (16610, 16620, 16630)


def fake_rpc(port, command, params=None):
    """Only the public RPC seam is synthetic; process management is real."""
    replies = {
        "getServerInfoRequest": {"pqChainId": PROFILE["chain_id"],
                                 "genesisHash": PROFILE["genesis_hash"], "pqPaymentVersion": pilot.PQ_PAYMENT_CONTRACT_VERSION,
                                 "hasUtxoIndex": True, "isSynced": True},
        "getInfoRequest": {"p2pId": f"node-{port}", "isSynced": True},
        "getBlockDagInfoRequest": {"virtualDaaScore": "1", "tipHashes": [PROFILE["genesis_hash"]]},
        "getConnectedPeerInfoRequest": {"infos": [{"id": f"node-{p}"} for p in PORTS if p != port]},
    }
    return {command.replace("Request", "Response"): replies[command]}


def open_pilot(home):
    home = Path(home)
    return pilot.Pilot(home, json.loads((home / "pilot.json").read_text()), rpc=fake_rpc)


STUB = r'''
import json, os, signal, sys, time
from pathlib import Path
if "--help" in sys.argv:
    print("--pq-devnet --appdir --logdir --listen --rpclisten --rpclisten-borsh "
          "--utxoindex --enable-unsynced-mining --disable-upnp --nodnsseed --addpeer --ram-scale "
          "--async-threads --mining-mode --node-url --payout-address --threads "
          "--target-bps --extra-data --stats-host --stats-port")
    sys.exit(0)
root = Path(sys.argv[0]).resolve().parent.parent
birth = Path(f"/proc/{os.getpid()}/stat").read_text().rsplit(") ", 1)[1].split()[19]
record = {"pid": os.getpid(), "birth": birth, "argv": sys.argv}
with (root / "events.jsonl").open("a") as f:
    f.write(json.dumps(record) + "\n")
failure = root / "fail-containing"
if failure.exists() and failure.read_text() in " ".join(sys.argv):
    sys.exit(42)
stats = next((int(a.split("=", 1)[1]) for a in sys.argv if a.startswith("--stats-port=")), 0)
if stats:
    from http.server import BaseHTTPRequestHandler, HTTPServer
    from threading import Thread
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self):
            body = b'{"blocks_found":1,"hashes_computed":3,"hashrate":2.0}'
            self.send_response(200)
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            self.wfile.write(body)
        def log_message(self, *_):
            pass
    server = HTTPServer(("127.0.0.1", stats), Handler)
    Thread(target=server.serve_forever, daemon=True).start()
signal.signal(signal.SIGTERM, lambda *_: sys.exit(0))
while True:
    time.sleep(0.05)
'''


def live(record):
    try:
        fields = Path(f"/proc/{record['pid']}/stat").read_text().rsplit(") ", 1)[1].split()
        return fields[0] != "Z" and fields[19] == str(record["birth"])
    except FileNotFoundError:
        return False


@unittest.skipUnless(hasattr(os, "pidfd_open"), "Linux pidfds are required")
class PilotTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="qaspa-pilot-test-")
        self.addCleanup(temporary.cleanup)
        self.root = Path(temporary.name)
        self.home = self.root / "instance"
        self.home.mkdir()
        self.bin = self.root / "bin"
        self.bin.mkdir()
        for name in ("kaspad", "miner-agent"):
            binary = self.bin / name
            binary.write_text(f"#!{sys.executable}\n" + STUB)
            binary.chmod(0o700)
        self.config = {"binary_dir": str(self.bin), "miner_count": 2, "mining_threads": 2,
                       "target_bps": 10, "startup_timeout": 2, "stop_timeout": 2,
                       "payout_addresses": [bech32m(b"\x03" + bytes([n]) * 32) for n in (1, 2, 3)]}
        self.write_config()
        self.addCleanup(self.cleanup_processes)
        self.p = open_pilot(self.home)

    def write_config(self):
        (self.home / "pilot.json").write_text(json.dumps(self.config))

    def events(self):
        path = self.root / "events.jsonl"
        return [json.loads(line) for line in path.read_text().splitlines()] if path.exists() else []

    def running(self):
        return {e["pid"] for e in self.events() if live(e)}

    def call(self, method, **kwargs):
        with self.p.locked():
            return getattr(self.p, method)(**kwargs)

    def wait_running(self, count):
        deadline = time.monotonic() + 3
        while len(self.running()) != count and time.monotonic() < deadline:
            time.sleep(0.02)
        self.assertEqual(len(self.running()), count, self.events())
        return self.running()

    def cleanup_processes(self):
        try:
            self.p.stop()
        except (OSError, RuntimeError):
            pass
        # Match the recorded birth time, then signal a stable handle, never a reused PID.
        for record in self.events():
            try:
                fd = os.pidfd_open(record["pid"])
            except ProcessLookupError:
                continue
            try:
                if live(record):
                    signal.pidfd_send_signal(fd, signal.SIGTERM)
            finally:
                os.close(fd)
        deadline = time.monotonic() + 3
        while self.running() and time.monotonic() < deadline:
            time.sleep(0.02)

    def test_rpc_identity_rejects_old_payload_admission_contract(self):
        self.p.identity = PROFILE
        self.assertTrue(self.p._node_rpc("node-a")["identity_ok"])
        for version in (None, 1, pilot.PQ_PAYMENT_CONTRACT_VERSION + 1):
            with self.subTest(version=version):
                def incompatible_rpc(port, command, params=None):
                    reply = fake_rpc(port, command, params)
                    if command == "getServerInfoRequest":
                        reply["getServerInfoResponse"]["pqPaymentVersion"] = version
                    return reply
                self.p.rpc = incompatible_rpc
                self.assertFalse(self.p._node_rpc("node-a")["identity_ok"])
        self.assertEqual(self.events(), [])

    def test_persistent_repeated_start_stop_restart_and_command_budget(self):
        sentinel = self.home / "wallet-backup.keep"
        sentinel.write_text("private-test-state")
        self.call("start")
        first = self.wait_running(5)
        for event in self.events():
            if Path(event["argv"][0]).name == "kaspad":
                peers = [a for a in event["argv"] if a.startswith("--addpeer=127.0.0.1:")]
                self.assertEqual(len(peers), 2)
                self.assertFalse(any(a.startswith("--connect") for a in event["argv"]))
        self.call("start")
        self.assertEqual(self.wait_running(5), first)
        miners = [e["argv"] for e in self.events() if Path(e["argv"][0]).name == "miner-agent"]
        def value(argv, flag):
            return next((a.split("=", 1)[1] for a in argv if a.startswith(flag + "=")),
                        argv[argv.index(flag) + 1] if flag in argv else None)
        self.assertEqual(sum(int(value(a, "--threads")) for a in miners), 2)
        self.assertAlmostEqual(sum(float(value(a, "--target-bps")) for a in miners), 10)
        self.assertEqual(len({value(a, "--payout-address") for a in miners}), 2)
        self.assertTrue(all(value(a, "--stats-host") == "127.0.0.1" for a in miners))
        self.call("stop")
        self.wait_running(0)
        self.call("start")
        self.assertTrue(first.isdisjoint(self.wait_running(5)))
        self.assertEqual(sentinel.read_text(), "private-test-state")
        self.call("stop")
        self.config["mining_threads"] = 4
        self.p = pilot.Pilot(self.home, self.config, rpc=fake_rpc)
        self.call("start", count=3)
        self.wait_running(6)
        miners = [e["argv"] for e in self.events() if Path(e["argv"][0]).name == "miner-agent"][-3:]
        self.assertEqual(sum(int(value(a, "--threads")) for a in miners), 4)
        self.assertAlmostEqual(sum(float(value(a, "--target-bps")) for a in miners), 10)

    def test_status_json_endpoints_are_the_spawned_endpoints(self):
        self.config["mining_threads"] = 3
        self.write_config()
        self.p = open_pilot(self.home)
        self.call("start", count=3)
        self.wait_running(6)
        status = json.loads(json.dumps(self.p.status()))  # what `status --json` prints
        def flag(argv, name):
            return next(a.split("=", 1)[1] for a in argv if a.startswith(name + "="))
        def component(argv):
            if any(a.startswith("--appdir=") for a in argv):
                return "node-a" if Path(flag(argv, "--appdir")).name == "node" else Path(flag(argv, "--appdir")).name
            return flag(argv, "--extra-data").split("-", 2)[2]  # pilot-<instance>-miner-N
        spawned = {component(e["argv"]): e["argv"] for e in self.events()}
        self.assertEqual(set(spawned), {*status["nodes"], *status["miners"]})
        for name, row in status["nodes"].items():
            argv = spawned[name]
            self.assertEqual(row["ports"], {"grpc": int(flag(argv, "--rpclisten").rsplit(":", 1)[1]),
                                            "p2p": int(flag(argv, "--listen").rsplit(":", 1)[1]),
                                            "wallet": int(flag(argv, "--rpclisten-borsh").rsplit(":", 1)[1])})
            self.assertEqual(row["grpc"], flag(argv, "--rpclisten"))
            self.assertEqual(row["p2p"], flag(argv, "--listen"))
        self.assertEqual(list(status["miners"]), ["miner-1", "miner-2", "miner-3"])
        for name, row in status["miners"].items():
            argv = spawned[name]
            self.assertEqual(row["stats_endpoint"], f"{flag(argv, '--stats-host')}:{flag(argv, '--stats-port')}")
            self.assertEqual(row["ports"], {"stats": int(flag(argv, "--stats-port"))})
            self.assertEqual("grpc://" + row["node_grpc"], flag(argv, "--node-url"))
            self.assertEqual(row["node_grpc"], status["nodes"][row["node"]]["grpc"])
            self.assertEqual(row["stats"]["accepted_submissions"], 1)  # read from that same stats endpoint

    def test_concurrent_start_creates_only_one_node_set(self):
        code = ("import sys; from test_pilot import open_pilot; p=open_pilot(sys.argv[1]); "
                "exec('with p.locked():\\n p.start(nodes_only=True)')")
        children = [subprocess.Popen([sys.executable, "-c", code, str(self.home)], cwd=HERE,
                                     stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True) for _ in range(2)]
        for child in children:
            out, err = child.communicate(timeout=15)
            self.assertEqual(child.returncode, 0, out + err)
        self.wait_running(3)
        self.assertEqual(len(self.events()), 3)

    def test_failed_new_miner_preserves_existing_nodes(self):
        self.call("start", nodes_only=True)
        nodes = self.wait_running(3)
        (self.root / "fail-containing").write_text("19091")
        with self.assertRaises(RuntimeError):
            self.call("start")
        self.assertEqual(self.wait_running(3), nodes)

    def test_pid_record_write_failure_does_not_leave_an_orphan(self):
        self.call("start", nodes_only=True)
        nodes = self.wait_running(3)
        replace = os.replace
        def fail_record(source, destination):
            if Path(destination).name == "pilot-miner-2.json":
                raise OSError("simulated storage failure recording miner-2")
            return replace(source, destination)
        with mock.patch("pilot.os.replace", side_effect=fail_record):
            with self.assertRaises((OSError, RuntimeError)):
                self.call("start")
        self.assertEqual(self.wait_running(3), nodes)

    def test_stale_and_unrelated_pid_are_not_signaled(self):
        self.call("start", nodes_only=True)
        self.wait_running(3)
        record_path = self.home / "run/pilot-node-a.json"
        original = json.loads(record_path.read_text())
        unrelated = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"])
        self.addCleanup(lambda: (unrelated.terminate(), unrelated.wait(timeout=5)) if unrelated.poll() is None else None)
        proc = Path(f"/proc/{unrelated.pid}")
        birth = (proc / "stat").read_text().rsplit(") ", 1)[1].split()[19]
        real_identity = {"birth": birth, "exe": os.readlink(proc / "exe"),
                         "argv": [os.fsdecode(a) for a in (proc / "cmdline").read_bytes().split(b"\0") if a]}
        try:
            for identity in ({"birth": "0"}, {"birth": birth}, real_identity):
                with self.subTest(identity=identity):
                    forged = dict(original, pid=unrelated.pid, **identity)
                    record_path.write_text(json.dumps(forged))
                    try:
                        self.call("stop")
                    except RuntimeError:
                        pass
                    self.assertIsNone(unrelated.poll(), "stop signaled an unrelated process")
        finally:
            record_path.write_text(json.dumps(original))

    def test_previous_boot_record_is_removed_without_signaling_current_process(self):
        self.call("start", nodes_only=True)
        record_path = self.home / "run/pilot-node-a.json"
        record = json.loads(record_path.read_text())
        self.call("stop")
        unrelated = subprocess.Popen([sys.executable, "-c", "import time; time.sleep(60)"])
        self.addCleanup(lambda: (unrelated.terminate(), unrelated.wait(timeout=5)) if unrelated.poll() is None else None)
        proc = Path(f"/proc/{unrelated.pid}")
        record.update(pid=unrelated.pid, boot_id="00000000-0000-0000-0000-000000000000",
                      birth=(proc / "stat").read_text().rsplit(") ", 1)[1].split()[19],
                      exe=os.readlink(proc / "exe"),
                      argv=[os.fsdecode(a) for a in (proc / "cmdline").read_bytes().split(b"\0") if a])
        record_path.write_text(json.dumps(record))
        self.call("stop")
        self.assertIsNone(unrelated.poll())
        self.assertFalse(record_path.exists(), "an old boot's ownership record must not block restart")

    def test_invalid_config_never_starts_processes(self):
        address = self.config["payout_addresses"][0]
        bad_checksum = address[:-1] + ("q" if address[-1] != "q" else "p")
        for delta in ({"miner_count": 4}, {"mining_threads": 1}, {"target_bps": 0},
                      {"target_bps": float("nan")}, {"target_bps": float("inf")},
                      {"payout_addresses": [self.config["payout_addresses"][0]] * 2},
                      {"payout_addresses": [self.config["payout_addresses"][0], self.config["payout_addresses"][0].upper()]},
                      {"payout_addresses": [bad_checksum, self.config["payout_addresses"][1]]},
                      {"payout_addresses": ["bad", "also-bad"]}, {"shell_command": "false"}):
            with self.subTest(delta=delta):
                config = copy.deepcopy(self.config)
                config.update(delta)
                with self.assertRaises((RuntimeError, ValueError)):
                    candidate = pilot.Pilot(self.home, config, rpc=fake_rpc)
                    with candidate.locked():
                        candidate.start()
                self.assertEqual(self.events(), [])

    def test_busy_node_port_fails_before_spawning(self):
        with socket.socket() as occupied:
            occupied.bind(("127.0.0.1", PORTS[0]))
            occupied.listen()
            with self.assertRaises(RuntimeError):
                self.call("start", nodes_only=True)
        self.assertEqual(self.events(), [])

    def test_shell_metacharacters_in_binary_path_remain_data(self):
        renamed = self.root / "bin; touch INJECTED; #"
        self.bin.rename(renamed)
        self.config["binary_dir"] = str(renamed)
        self.write_config()
        self.p = open_pilot(self.home)
        previous = Path.cwd()
        try:
            os.chdir(self.root)
            self.call("start", nodes_only=True)
        finally:
            os.chdir(previous)
        self.wait_running(3)
        self.assertFalse((self.root / "INJECTED").exists())


if __name__ == "__main__":
    unittest.main()
