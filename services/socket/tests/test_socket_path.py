# encoding: utf-8
"""A client reaches Socket.IO at /ws/socket.io/ through the whole application, the path the Explorer uses."""
import os
import unittest

os.environ.setdefault("KASPAD_HOST_1", "127.0.0.1:1")

from server import app  # noqa: E402


class SocketPathTest(unittest.IsolatedAsyncioTestCase):
    async def test_handshake_is_answered_at_the_public_path(self):
        sent = []

        async def receive():
            return {"type": "http.request", "body": b"", "more_body": False}

        async def send(message):
            sent.append(message)

        await app({
            "type": "http", "asgi": {"version": "3.0"}, "http_version": "1.1", "method": "GET", "scheme": "http",
            "path": "/ws/socket.io/", "raw_path": b"/ws/socket.io/", "root_path": "",
            "query_string": b"EIO=4&transport=polling", "headers": [(b"host", b"test")],
            "client": ("127.0.0.1", 1), "server": ("127.0.0.1", 80),
        }, receive, send)
        self.assertEqual(sent[0]["status"], 200)
        self.assertTrue(sent[1]["body"].startswith(b'0{"sid":'), sent[1]["body"][:80])


if __name__ == "__main__":
    unittest.main()
