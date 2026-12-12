"""pilot_endpoints.py: `pilot status --json` -> PILOT_NODES / PILOT_MINERS. Run: python3 -m unittest discover -s testnet/scripts"""
import json
from pathlib import Path
import subprocess
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import pilot_endpoints


def node(grpc, p2p, wallet):
    return {"process": {"state": "running"}, "grpc": f"127.0.0.1:{grpc}", "p2p": f"127.0.0.1:{p2p}",
            "wallet": f"ws://127.0.0.1:{wallet}", "ports": {"grpc": grpc, "p2p": p2p, "wallet": wallet}, "rpc": {}}


def miner(node_name, node_grpc, stats, state="running"):
    return {"process": {"state": state}, "node": node_name, "node_grpc": f"127.0.0.1:{node_grpc}",
            "stats_endpoint": f"127.0.0.1:{stats}", "ports": {"stats": stats}, "stats": {}}


# The shape `pilot status --json` prints (testnet/pilot/pilot.py Pilot.status), with miner-3 not started.
STATUS = {
    "home": "/srv/pilot", "identity": {},
    "nodes": {"node-a": node(16610, 16611, 17610), "node-b": node(16620, 16621, 17620), "node-c": node(16630, 16631, 17630)},
    "miners": {"miner-1": miner("node-a", 16610, 19090), "miner-2": miner("node-b", 16620, 19091),
               "miner-3": miner("node-c", 16630, 19092, state="stopped")},
}


class PilotEndpointsTest(unittest.TestCase):
    def run_script(self, stdin):
        return subprocess.run([sys.executable, str(HERE / "pilot_endpoints.py")], input=stdin,
                              capture_output=True, text=True, timeout=10)

    def test_every_node_and_miner_slot_in_controller_format(self):
        nodes, miners = pilot_endpoints.endpoints(STATUS)
        self.assertEqual(nodes, "node-a=127.0.0.1:16610/16611,node-b=127.0.0.1:16620/16621,node-c=127.0.0.1:16630/16631")
        self.assertEqual(miners, "miner-1=127.0.0.1:19090@node-a,miner-2=127.0.0.1:19091@node-b,"
                                 "miner-3=127.0.0.1:19092@node-c")

    def test_prints_shell_exports(self):
        result = self.run_script(json.dumps(STATUS))
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(result.stdout.splitlines(), [
            "export PILOT_NODES=node-a=127.0.0.1:16610/16611,node-b=127.0.0.1:16620/16621,node-c=127.0.0.1:16630/16631",
            "export PILOT_MINERS=miner-1=127.0.0.1:19090@node-a,miner-2=127.0.0.1:19091@node-b,miner-3=127.0.0.1:19092@node-c",
        ])

    def test_old_or_broken_status_fails_with_a_message_and_no_exports(self):
        old = json.loads(json.dumps(STATUS))
        for row in old["miners"].values():
            del row["stats_endpoint"]  # a pilot.py from before the endpoint fields
        for stdin in (json.dumps(old), json.dumps({**STATUS, "nodes": {}}), "", "pilot: Linux with Python pidfd support"):
            with self.subTest(stdin=stdin[:40]):
                result = self.run_script(stdin)
                self.assertEqual(result.returncode, 1)
                self.assertEqual(result.stdout, "")
                self.assertIn("pilot_endpoints:", result.stderr)


if __name__ == "__main__":
    unittest.main()
