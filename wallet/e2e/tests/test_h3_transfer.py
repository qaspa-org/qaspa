"""Private H3 transfer trust boundary. Synthetic Actions documents, no network."""
import contextlib
import hashlib
import io
import json
import os
from pathlib import Path
import runpy
import stat
import tempfile
import unittest
from unittest.mock import patch
import zipfile

API = runpy.run_path(str(Path(__file__).resolve().parents[1] / "h3_transfer.py"))
acquire, verify = API["acquire"], API["verify"]
SHA = "12" * 20
RUN = 123


class TransferTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.stage, self.target = self.root / "stage", self.root / "target"
        self.run = dict(repository={"full_name": "qaspa-org/qaspa"}, name="Mining Network Baseline",
                        path=".github/workflows/mining-network.yml", status="completed", conclusion="success",
                        id=RUN, head_sha=SHA, run_attempt=3, event="workflow_dispatch")
        self.artifact = dict(name="mining-network-testnet3-" + SHA, workflow_run={"id": RUN, "head_sha": SHA},
                             id=234, expired=False)
        self.archive()
        gh = patch.dict(acquire.__globals__, {"gh_api": self.gh})
        gh.start()
        self.addCleanup(gh.stop)

    def archive(self, extra=None):
        stream = io.BytesIO()
        with zipfile.ZipFile(stream, "w") as zipped:
            zipped.writestr("source.txt", SHA + "\n")
            for name in ("source-tree.txt", "artifact-inputs.sha256", "source-inputs.sha256",
                         "h3/h3-receipt.json", "built-cli/kaspad", "built-cli/miner-agent"):
                zipped.writestr(name, b"test")
            if extra:
                zipped.writestr(extra, b"outside")
        self.zip = stream.getvalue()
        self.artifact.update(size_in_bytes=len(self.zip), digest="sha256:" + hashlib.sha256(self.zip).hexdigest())

    def gh(self, path, output=None):
        if path == "runs/123":
            return self.run
        if path == "runs/123/artifacts?per_page=100":
            return {"total_count": 1, "artifacts": [self.artifact]}
        self.assertEqual(path, "artifacts/234/zip")
        output.write(self.zip)

    def pins(self, recheck=False):
        with contextlib.redirect_stdout(io.StringIO()) as stdout:
            acquire(self.stage, RUN, SHA, recheck)
        return dict(line.split("=") for line in stdout.getvalue().splitlines())

    def test_fresh_extraction_and_independent_h5_rebinding(self):
        pins = self.pins()
        self.assertEqual(pins, self.pins(recheck=True))
        self.assertEqual((self.stage / "mining.zip").read_bytes(), self.zip)
        with patch.dict(os.environ, pins, clear=True):
            proof = verify(self.stage, RUN, SHA, self.target)
            self.assertEqual(proof["producer"]["run_attempt"], 3)
            self.assertEqual((self.target / "built-cli/kaspad").read_bytes(), b"test")
            with self.assertRaises(FileExistsError):
                verify(self.stage, RUN, SHA, self.target)
            receipt = self.root / "h4.json"
            source = dict(mining_run_id=RUN, mining_commit=SHA, h3_transfer=proof)
            receipt.write_text(json.dumps({"h3_receipt": {"source": source}}))
            self.assertEqual(verify(self.stage, RUN, SHA, self.root / "h5", receipt), proof)
            source["h3_transfer"] = {}
            receipt.write_text(json.dumps({"h3_receipt": {"source": source}}))
            with self.assertRaises(ValueError):
                verify(self.stage, RUN, SHA, self.root / "changed", receipt)

    def test_failed_or_wrong_producer_cannot_supply_pins(self):
        for record, key, wrong in [
            (self.run, "status", "in_progress"), (self.run, "conclusion", "cancelled"),
            (self.run, "path", "other.yml"), (self.run, "head_sha", "00" * 20),
            (self.artifact, "expired", True), (self.artifact, "name", "mining-network-" + SHA),
            (self.artifact["workflow_run"], "id", RUN + 1),
        ]:
            with self.subTest(key=key), patch.dict(record, {key: wrong}), self.assertRaises(ValueError):
                self.pins()
        self.assertFalse(self.stage.exists())

    def test_stale_attempt_or_unpinned_inputs_are_rejected_before_extraction(self):
        pins = self.pins()
        self.run["run_attempt"] += 1
        with self.assertRaises(ValueError):
            self.pins(recheck=True)
        for key in pins:
            with self.subTest(pin=key), patch.dict(os.environ, {key: pins[key]}, clear=True), self.assertRaises(ValueError):
                verify(self.stage, RUN, SHA, self.target)
        with patch.dict(os.environ, pins, clear=True):
            for filename in ("mining.zip", "mining-run.json"):
                path = self.stage / filename
                before = path.read_bytes()
                path.write_bytes(before + b" ")
                with self.assertRaises(ValueError):
                    verify(self.stage, RUN, SHA, self.target)
                path.write_bytes(before)
            with self.assertRaises(ValueError):
                verify(self.stage, RUN, "34" * 20, self.target)
        self.assertFalse(self.target.exists())

    def test_traversal_and_symlink_rejected(self):
        link = zipfile.ZipInfo("link")
        link.external_attr = (stat.S_IFLNK | 0o700) << 16
        for index, extra in enumerate(("../other", "/absolute", "a/../b", link)):
            self.archive(extra)
            self.stage = self.root / str(index)
            with self.subTest(index=index), patch.dict(os.environ, self.pins()), self.assertRaises(ValueError):
                verify(self.stage, RUN, SHA, self.target)
            self.assertFalse(self.target.exists())

    def test_github_digest_must_match_download(self):
        self.artifact["digest"] = "sha256:" + "ff" * 32
        with self.assertRaises(ValueError):
            self.pins()
        self.assertFalse((self.stage / "mining-run.json").exists())
