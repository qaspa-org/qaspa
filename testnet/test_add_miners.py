"""Exercise the real Makefile against a controlled HTTP endpoint, without Docker.

Run: python3 -m unittest discover -s testnet -p test_add_miners.py
Requires make, curl and jq.
"""
import http.server
import json
from pathlib import Path
import subprocess
import threading
import unittest


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.respond(self.server.get_response)

    def do_POST(self):
        payload = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        self.server.payloads.append(payload)
        self.respond(self.server.post_responses.pop(0))

    def respond(self, response):
        code, body = response
        self.send_response(code)
        self.end_headers()
        self.wfile.write(body.encode())

    def log_message(self, *_):
        pass


class AddMinersTest(unittest.TestCase):
    def test_fail_closed_and_success(self):
        good = (200, '[{"name":"seed","id":"node-1"}]')
        ok = (200, '{"id":"miner-id","name":"miner-name"}')
        cases = [
            ("watch-only", good, [], False, 3, "add-miners", False, 0),
            ("GET 503", (503, "unavailable"), [], True, 3, "add-miners", False, 0),
            ("seed absent", (200, "[]"), [], True, 3, "add-miners", False, 0),
            ("seed ambiguous", (200, '[{"name":"seed","id":"a"},{"name":"seed","id":"b"}]'), [], True, 3, "add-miners", False, 0),
            ("POST 403", good, [(403, "Forbidden")], True, 3, "add-miners", False, 1),
            ("invalid JSON", good, [(200, "broken")], True, 3, "add-miners", False, 1),
            ("JSON error", good, [(200, '{"error":"no"}')], True, 3, "add-miners", False, 1),
            ("partial batch", good, [ok, (403, "Forbidden")], True, 3, "add-miners", False, 2),
            ("single", good, [ok], True, 3, "add-miner", True, 1),
            ("batch", good, [ok, ok, ok], True, 3, "add-miners", True, 3),
            ("invalid count", good, [], True, 0, "add-miners", False, 0),
        ]
        with http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
            thread = threading.Thread(target=server.serve_forever, daemon=True)
            thread.start()
            try:
                for label, get, post, allow, count, target, success, posts in cases:
                    with self.subTest(label=label):
                        server.get_response = get
                        server.post_responses = list(post)
                        server.payloads = []
                        result = subprocess.run(
                            [
                                "make", "--no-print-directory", target,
                                f"API_URL=http://127.0.0.1:{server.server_port}/api/v1",
                                f"ALLOW_MUTATIONS={str(allow).lower()}",
                                f"MINER_COUNT={count}",
                            ],
                            cwd=Path(__file__).resolve().parent,
                            capture_output=True, text=True, timeout=20,
                        )
                        self.assertEqual(result.returncode == 0, success, result.stdout + result.stderr)
                        self.assertEqual("Done! Added" in result.stdout, success)
                        self.assertEqual(len(server.payloads), posts)
                        for payload in server.payloads:
                            self.assertEqual(payload["target_node"], "node-1")
                            self.assertEqual(payload["threads"], 2)
            finally:
                server.shutdown()
                thread.join()


if __name__ == "__main__":
    unittest.main()
