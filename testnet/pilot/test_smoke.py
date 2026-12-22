"""RPC orchestration regressions with synthetic responses; no mining qualification."""
import asyncio
from pathlib import Path
import tempfile
from types import SimpleNamespace
import unittest
from unittest import mock

from smoke import Smoke, PQ_PAYMENT_CONTRACT_VERSION


class SmokeRpcTest(unittest.TestCase):
    def setUp(self):
        temporary = tempfile.TemporaryDirectory(prefix="qaspa-smoke-rpc-")
        self.addCleanup(temporary.cleanup)
        root = Path(temporary.name)
        self.smoke = Smoke(SimpleNamespace(work_dir=root / "work", evidence_dir=root / "evidence"))
        self.addCleanup(self.smoke.finish)
        self.smoke.expected = {"genesis_hash": "expected-genesis", "chain_id": "expected-chain"}
        self.smoke.payouts = ["payout-a", "payout-b", "payout-c"]
        self.status = {"nodes": {name: {"grpc": name, "process": {"state": "running"}}
                                 for name in ("node-a", "node-b", "node-c")}}
        self.loops, self.calls, self.active, self.maximum_active = [], [], set(), 0
        self.smoke.observer = SimpleNamespace(request=self.request)

    async def request(self, endpoint, command, params):
        self.loops.append(asyncio.get_running_loop())
        self.calls.append((endpoint, command, params))
        current = (endpoint, command)
        self.active.add(current)
        self.maximum_active = max(self.maximum_active, len(self.active))
        try:
            await asyncio.sleep(0)
            bodies = {
                "getServerInfoRequest": {"genesisHash": "expected-genesis", "pqChainId": "expected-chain",
                                         "pqPaymentVersion": PQ_PAYMENT_CONTRACT_VERSION},
                "getBlockDagInfoRequest": {"virtualDaaScore": "59", "blockCount": "60", "tipHashes": ["z", "a"]},
                "getUtxosByAddressesRequest": {"entries": [
                    {"outpoint": {"transactionId": endpoint}, "address": "payout-a",
                     "utxoEntry": {"amount": "9007199254740993", "blockDaaScore": "40", "isCoinbase": True}}]},
            }
            return {command.removesuffix("Request") + "Response": bodies[command]}
        finally:
            self.active.remove(current)

    def assert_idle(self):
        self.assertFalse(self.active)
        self.assertFalse(asyncio.all_tasks(self.smoke.rpc_runner.get_loop()))

    def test_concurrent_snapshots_reuse_one_loop_and_preserve_independent_values(self):
        first = self.smoke.views(self.status)
        second = self.smoke.views(self.status)
        self.assertEqual(first, second)
        self.assertEqual(len(self.loops), 18)
        self.assertEqual(len(set(self.loops)), 1)
        self.assertEqual(self.maximum_active, 3)
        for endpoint in self.status["nodes"]:
            self.assertEqual(first[endpoint], {
                "daa": 59, "blocks": 60, "tips": ["a", "z"],
                "utxos": {f"{endpoint}:0": {"address": "payout-a", "amount": 9007199254740993,
                                          "daa": 40, "coinbase": True}},
            })
        self.assertEqual([params for _, command, params in self.calls if command == "getUtxosByAddressesRequest"],
                         [{"addresses": self.smoke.payouts}] * 6)
        self.assert_idle()

    def test_wrong_identity_cancels_and_drains_other_node_reads_before_retry(self):
        cancelled = []
        async def request(endpoint, command, params):
            if endpoint == "node-a":
                response = await self.request(endpoint, command, params)
                response["getServerInfoResponse"]["pqChainId"] = "wrong-chain"
                return response
            try:
                await asyncio.Event().wait()
            finally:
                cancelled.append(endpoint)
        self.smoke.observer.request = request
        with self.assertRaisesRegex(RuntimeError, "node-a returned the wrong identity or admission contract"):
            self.smoke.views(self.status)
        self.assertCountEqual(cancelled, ["node-b", "node-c"])
        self.assert_idle()
        self.smoke.observer.request = self.request
        self.assertEqual(len(self.smoke.views(self.status)), 3)
        self.assert_idle()

    def test_rpc_error_is_propagated_and_all_reads_are_drained(self):
        async def request(endpoint, command, params):
            response = await self.request(endpoint, command, params)
            if endpoint == "node-b" and command == "getUtxosByAddressesRequest":
                return {"getUtxosByAddressesResponse": {"error": {"message": "index unavailable"}}}
            return response
        self.smoke.observer.request = request
        with self.assertRaisesRegex(RuntimeError, "index unavailable"):
            self.smoke.views(self.status)
        self.assert_idle()

    def test_rpc_timeout_cancels_requests_and_preserves_five_second_deadline(self):
        original_wait_for = asyncio.wait_for
        deadlines, cancelled = [], []
        async def shortened_wait_for(request, timeout):
            deadlines.append(timeout)
            return await original_wait_for(request, 0.01)
        async def request(endpoint, command, params):
            try:
                await asyncio.Event().wait()
            finally:
                cancelled.append(endpoint)
        self.smoke.observer.request = request
        with mock.patch("smoke.asyncio.wait_for", side_effect=shortened_wait_for):
            with self.assertRaises(TimeoutError):
                self.smoke.views(self.status)
        self.assertEqual(deadlines, [5, 5, 5])
        self.assertCountEqual(cancelled, self.status["nodes"])
        self.assert_idle()

    def test_background_rpc_exception_remains_visible_and_prevents_pass(self):
        loop = self.smoke.rpc_runner.get_loop()
        with mock.patch.object(loop, "default_exception_handler") as diagnostic:
            loop.call_soon(loop.call_exception_handler, {"message": "completion callback failed",
                                                        "exception": RuntimeError("event loop callback")})
            with self.assertRaisesRegex(RuntimeError, "RPC event loop failed"):
                self.smoke.views(self.status)
        diagnostic.assert_called_once()
        self.assertEqual(self.smoke.rpc_errors, ["event loop callback"])
        self.smoke.receipt["result"] = "PASS"
        self.smoke.finish()
        self.assertEqual(self.smoke.receipt["result"], "FAIL")
        self.assertEqual(self.smoke.receipt["rpc_errors"], ["event loop callback"])
        self.assertTrue(loop.is_closed())


if __name__ == "__main__":
    unittest.main()
