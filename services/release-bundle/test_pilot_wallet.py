"""Installed-update evidence checks, with disposable files and explicit SQL/RPC stand-ins."""
import copy
import importlib.util
import json
import os
from pathlib import Path
import sys
import tempfile
import types
import unittest
from unittest.mock import Mock, patch


HERE = Path(__file__).resolve().parent
GENESIS, CURSOR, CHILD, OTHER = (byte * 64 for byte in "1234")


class RetainedIndexerPrefix(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.before_path, self.log_path, self.receipt = (Path(self.tmp.name) / name
                                                       for name in ("before.json", "indexer.log", "receipt.json"))
        self.before = dict(cursor=CURSOR, tables=[["blocks", "100", "101"]], blocks=[CURSOR],
                           transactions=["tx-before"], identity={"network_name": "kaspa-devnet"})
        self.before_path.write_text(json.dumps(self.before))
        self.after = copy.deepcopy(self.before)
        self.after.update(cursor=CHILD, blocks=[CURSOR, CHILD], transactions=["tx-before", "tx-after"])
        # No wallet session, SQL connection or node is started by these tests.
        wallet = types.SimpleNamespace(session=Mock(), NODE="unused-node")
        spec = importlib.util.spec_from_file_location("pilot_wallet_observer_test", HERE / "pilot_wallet.py")
        self.observer = importlib.util.module_from_spec(spec)
        with patch.dict(sys.modules, wallet_demo=wallet), patch.dict(os.environ, OWNER_BORSH="unused",
                                                                    ARTEM_BORSH="unused"):
            spec.loader.exec_module(self.observer)
        env = patch.dict(os.environ, EXPECTED_GENESIS_HASH=GENESIS)
        env.start()
        self.addCleanup(env.stop)

    @staticmethod
    def startup(cursor):
        return f"[2026-12-20T04:35:17.963Z INFO ] Start hash: {cursor}; verified kaspad for the bound index\n"

    def verify(self, log):
        self.log_path.write_text(log)
        with patch.object(self.observer, "checkpoint", return_value=self.after), \
                patch.object(self.observer.w, "selected_chain", return_value=[(CHILD, 1)], create=True):
            self.observer.verify_update(self.before_path, self.log_path, self.receipt)

    def test_rust_startup_resumes_at_the_retained_cursor_or_its_descendant(self):
        for start in (CURSOR, CHILD):
            with self.subTest(start=start):
                self.verify(self.startup(start))
                receipt = json.loads(self.receipt.read_text())
                self.assertEqual(receipt["resume_start"], start)
                self.assertEqual(receipt["previous_cursor"], CURSOR)
                self.assertEqual(receipt["tables"], self.before["tables"])

    def test_missing_duplicate_genesis_foreign_and_retired_startups_are_refused(self):
        for log in ("unrelated output\n", self.startup(CURSOR) * 2, self.startup(GENESIS), self.startup(OTHER),
                    f"Start hash: {CURSOR}, network: kaspa-devnet\n",
                    self.startup(CURSOR).rstrip() + " unexpected suffix\n"):
            with self.subTest(log=log), self.assertRaises(AssertionError):
                self.verify(log)

    def test_retained_table_identity_and_raw_rows_remain_required(self):
        changes = dict(tables=[["blocks", "100", "999"]], identity={"network_name": "another-network"},
                       blocks=[CHILD], transactions=["tx-after"])
        for field, value in changes.items():
            after = copy.deepcopy(self.after)
            with self.subTest(field=field), patch.dict(self.after, {field: value}), self.assertRaises(AssertionError):
                self.verify(self.startup(CURSOR))
            self.assertEqual(self.after, after)

    def test_rust_producer_keeps_the_observed_startup_contract(self):
        main = (HERE.parent / "indexer/rust/indexer/src/main.rs").read_text()
        self.assertIn('info!("Start hash: {cursor}; verified kaspad for the bound index");', main)


if __name__ == "__main__":
    unittest.main()
