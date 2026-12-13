import unittest
from pathlib import Path
from runpy import run_path

node_activity = run_path(str(Path(__file__).resolve().parents[1] / "sockets" / "activity.py"))["node_activity"]

class NodeActivityTest(unittest.TestCase):
    def test_complete_outputs_and_subnet(self):
        data = {"subnetworkId": "01" + "00" * 19, "outputs": [{"amount": "9007199254740993"}, {"amount": "7"}]}
        self.assertEqual(node_activity(data), {"kind": "mining_reward", "outputTotalSompi": "9007199254741000"})
    def test_unknown_or_invalid_are_not_fabricated(self):
        self.assertEqual(node_activity({"outputs": [{"amount": "-1"}]}), {"kind": "unknown", "outputTotalSompi": None})
        self.assertIsNone(node_activity({"outputs": [{"amount": str(2**64)}]})["outputTotalSompi"])
        self.assertIsNone(node_activity({})["outputTotalSompi"])
