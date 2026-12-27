"""Redis backup regression tests; all Redis commands go to a disposable stub."""
import base64
import gzip
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPTS = Path(__file__).resolve().parents[1]


class RestoreRedisTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix="qaspa-redis-restore-")
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.calls = self.root / "calls.jsonl"
        stub = self.root / "redis-cli"
        stub.write_text(f"#!{sys.executable}\n" + r'''
import json, os, sys
args = sys.argv[1:]
with open(os.environ["REDIS_CALLS"], "a") as out:
    out.write(json.dumps(args) + "\n")
if "--scan" in args:
    print('"normal"\n"quoted\\x00key"')
elif "BGSAVE" in args and os.environ.get("BGSAVE_BUSY"):
    sys.exit("ERR Background save already in progress")
elif "INFO" in args:
    print("rdb_bgsave_in_progress:0")
elif "TYPE" in args:
    print("string")
elif "TTL" in args:
    print("-1")
elif "GET" in args:
    print("" if args[-1] == '"normal"' else "a value")
''')
        stub.chmod(0o755)
        self.env = dict(os.environ, PATH=f"{self.root}:{os.environ['PATH']}",
                        REDIS_URL="redis://stub.invalid:1/7", BACKUP_DIR=str(self.root),
                        REDIS_CALLS=str(self.calls), RETENTION_DAYS="7", S3_BUCKET="")

    def restore(self, records):
        with gzip.open(self.root / "snapshot.json.gz", "wt") as output:
            json.dump(records, output)
        return subprocess.run(["bash", str(SCRIPTS / "restore-redis.sh"), "snapshot.json.gz"],
                              env=self.env, capture_output=True, text=True)

    def commands(self):
        return [json.loads(line) for line in self.calls.read_text().splitlines()] if self.calls.exists() else []

    @staticmethod
    def record(kind="string", value="value", **fields):
        return dict(key="second", type=kind, ttl=-1,
                    encoding="plain" if kind == "string" else "base64", value=value, **fields)

    def test_malformed_second_record_never_writes_first(self):
        missing = self.record()
        del missing["value"]
        cases = [missing, self.record(value=None), self.record(value=42),
                 self.record(key_encoding="unknown"), self.record("set", "???"),
                 self.record("hash", base64.b64encode(b"orphan").decode()),
                 self.record("zset", base64.b64encode(b"member\nNaN").decode()),
                 self.record("set", base64.b64encode(b"bad\x00member").decode()),
                 self.record("set", base64.b64encode(b"\xff").decode()),
                 self.record("unsupported"), self.record("zset", base64.b64encode(b"member\n1e999").decode()),
                 self.record(value="ok", key_encoding=42), self.record(key_encoding=None)]
        invalid_encoding = self.record("set", "b2s=")
        invalid_encoding["encoding"] = "plain"
        cases.append(invalid_encoding)
        for field, value in [("ttl", -3), ("ttl", 9007199254740992), ("key", 12),
                             ("encoding", None), ("key", "unterminated")]:
            record = self.record()
            record[field] = value
            if field == "key" and value == "unterminated":
                record["key_encoding"] = "redis-quoted"
            cases.append(record)
        for bad in cases:
            with self.subTest(bad=bad):
                result = self.restore([dict(key="first", type="string", ttl=-1, value="kept"), bad])
                self.assertNotEqual(result.returncode, 0, result.stdout + result.stderr)
                self.assertEqual(self.commands(), [])

    def test_empty_string_and_all_collection_types(self):
        records = [dict(key="empty", type="string", ttl=-1, value=""),
                   dict(key="newlines", type="string", ttl=5, value="tail\n\n")]
        for kind, value in [("hash", "field\nvalue"), ("set", "member"),
                            ("list", "one\ntwo"), ("zset", "member\n1.5")]:
            records.append(dict(key=kind, type=kind, ttl=-1, encoding="base64",
                                value=base64.b64encode(value.encode()).decode()))
        result = self.restore(records)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        calls = self.commands()
        self.assertIn(["-e", "-h", "stub.invalid", "-p", "1", "-n", "7", "SET", "empty", ""], calls)
        self.assertTrue(any(call[-3:] == ["SET", "newlines", "tail\n\n"] for call in calls))
        for command in ["HSET", "SADD", "RPUSH", "ZADD", "EXPIRE"]:
            self.assertTrue(any(command in call for call in calls), command)

    def test_expired_keys_do_not_become_permanent(self):
        result = self.restore([dict(key="gone", type="string", ttl=-2, value=""),
                               dict(key="expiring", type="string", ttl=0, value="5")])
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertEqual(self.commands(), [])

    def test_writer_output_is_accepted_including_quoted_keys(self):
        result = subprocess.run(["bash", str(SCRIPTS / "backup-redis.sh")], env=dict(self.env, BGSAVE_BUSY="1"),
                                capture_output=True, text=True)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        snapshot = next(self.root.glob("redis_*.json.gz"))
        with gzip.open(snapshot, "rt") as source:
            records = json.load(source)
        self.calls.unlink()
        result = self.restore(records)
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertTrue(any(call[-3:] == ["SET", "normal", ""] for call in self.commands()))
        self.assertTrue(any("--quoted-input" in call and '"quoted\\x00key"' in call
                            for call in self.commands()))


if __name__ == "__main__":
    unittest.main()
