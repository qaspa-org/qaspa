import json
import os
import unittest
from unittest import mock

from starlette.requests import Request


class ExceptionLoggingTest(unittest.IsolatedAsyncioTestCase):
    async def test_handler_logs_printable_records_and_keeps_500_response(self):
        with mock.patch.dict(os.environ, {"KASPAD_HOST_1": "127.0.0.1:16110"}):
            import server

        request = Request({
            "type": "http",
            "path": "/example\rpath",
            "query_string": b"key=value",
            "headers": [(b"host", b"example.test")],
        })
        initialize = mock.AsyncMock(side_effect=RuntimeError("retry\x1b failed"))
        with mock.patch.object(server.kaspad_client, "initialize_all", initialize):
            with self.assertLogs("server", level="ERROR") as logs:
                try:
                    raise ValueError("connection\nfailed")
                except ValueError as exc:
                    response = await server.unicorn_exception_handler(request, exc)

        self.assertEqual(len(logs.output), 2)
        self.assertTrue(all(line.isprintable() for line in logs.output))
        self.assertIn(r"/example\rpath?key=value", logs.output[0])
        self.assertIn(r"ValueError: connection\nfailed", logs.output[0])
        self.assertIn("Traceback (most recent call last)", logs.output[0])
        self.assertIn(r"retry\x1b failed", logs.output[1])
        initialize.assert_awaited_once()
        self.assertEqual(response.status_code, 500)
        self.assertEqual(json.loads(response.body), {"message": "Internal server error"})
