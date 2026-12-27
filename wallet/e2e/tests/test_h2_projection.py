"""Synthetic custody transcript and public allowlist. No wallet keys or funds."""
import copy
import hashlib
import json
from pathlib import Path
import runpy
import sys
import tempfile
import unittest
from unittest.mock import patch

with patch.object(sys, "path", sys.path.copy()):
    project = runpy.run_path(str(Path(__file__).resolve().parents[1] / "h2_projection.py"))["project"]
    from pq_payment_v1 import bech32m


class ProjectionTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.cli = self.root / "cli"
        self.cli.write_bytes(b"disposable")
        self.source = "12" * 20
        self.backup = self.root / "wallet_h2_payout.backup"
        self.backup.write_bytes(b"disposable backup")
        sha = hashlib.sha256(self.backup.read_bytes()).hexdigest()
        addresses = [bech32m(bytes([3]) + bytes([i]) * 32, hrp="qaspa-qual3") for i in range(9)]
        self.payout = addresses[-1]
        digest = "34" * 32
        self.wallet = {
            "network": "pq-testnet-3", "payout_address": self.payout,
            "batch": {"id": 0, "keys": {"receive": 4, "change": 4, "payout": 1}, "digest": digest},
            "backup": {"sha256": sha, "password": "never publish"},
            "produced_by": {"source": self.source, "cli_sha256": hashlib.sha256(self.cli.read_bytes()).hexdigest()},
        }
        listing = [f"batch 0 {digest}: covered by {sha}"]
        for i, address in enumerate(addresses[:-1]):
            listing.append(f"  batch 0 {'Receive' if i < 4 else 'Change'} {address} fresh")
        listing.append(f"  batch 0 Payout {self.payout} allocated to payout")
        self.rows = [{"command": command, "output": output, "ok": True} for command, output in [
            ("network testnet-3", ""), ("pq create h2-payout", ""), ("pq keys generate 4 4 1", ""),
            ("pq backup export /work/h2-payout.backup", f"backup written: sha256 {sha}"),
            ("network testnet-3", ""), ("pq open h2-payout", ""),
            ("pq backup verify 0 /work/offline/h2-payout.backup", f"batch 0 restores exactly from /tmp/offline/h2-payout.backup: sha256 {sha}"),
            (f"pq backup custody 0 {sha} offline", "batch 0 covered"),
            ("pq payout", self.payout), ("pq keys list", "\n".join(listing))]]

    def projection(self, rows):
        (self.root / "wallet_h2_payout.json").write_text(json.dumps(self.wallet))
        (self.root / "wallet_h2_payout.transcript.jsonl").write_text("".join(json.dumps(row) + "\n" for row in rows))
        return project(self.root, self.source, self.cli)

    def test_private_material_stays_out(self):
        data = self.projection(self.rows)
        self.assertEqual(data["payout_address"], self.payout)
        self.assertEqual(data["backup"]["bytes"], self.backup.stat().st_size)
        self.assertNotIn("password", json.dumps(data))
        self.wallet["batch"]["extra"] = "never publish"
        with self.assertRaises(ValueError):
            self.projection(self.rows)

    def test_order_coverage_and_producer(self):
        for index, change in [
            (3, {"output": "missing digest"}), (6, {"ok": False}), (6, {"output": "restores exactly"}),
            (7, {"command": "pq payout"}), (7, {"output": "batch 0 covered\n" + self.payout}),
            (9, {"output": "batch 0 missing"}),
        ]:
            with self.subTest(index=index), self.assertRaises(ValueError):
                rows = copy.deepcopy(self.rows)
                rows[index].update(change)
                self.projection(rows)
        for path in (self.cli, self.backup):
            original = path.read_bytes()
            path.write_bytes(b"other")
            with self.assertRaises(ValueError):
                self.projection(self.rows)
            path.write_bytes(original)
