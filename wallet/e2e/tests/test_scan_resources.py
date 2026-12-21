"""The bounded scan receipt must reject failed lifecycle or exceeded declared budgets."""
import copy
from pathlib import Path
import runpy
import unittest

API = runpy.run_path(str(Path(__file__).resolve().parents[1] / "scan_resources.py"))
CHECK = API["check_budget"]
LIMITS = API["BUDGET"]


class ScanResourceBudgetTest(unittest.TestCase):
    def setUp(self):
        self.resources = {
            "qualification_exit_code": 0, "driver_exit_code": 0, "historical_shutdown_cleanup": False,
            "session_elapsed_ms": LIMITS["cli_session_ms_max"], "cli_peak_rss_kib": LIMITS["cli_peak_rss_kib_max"],
            "process_outcome": {"expectations_complete": True, "clean_exit": True, "reaped": True, "exit_status": 0},
        }
        self.query = {"request_elapsed_ms": LIMITS["grpc_request_ms_max"],
                      "response_protobuf_bytes": LIMITS["grpc_response_bytes_max"]}

    def test_declared_inclusive_boundaries_and_adjacent_failures(self):
        CHECK(self.resources, self.query)
        for data, field in ((self.resources, "session_elapsed_ms"), (self.resources, "cli_peak_rss_kib"),
                            (self.query, "request_elapsed_ms"), (self.query, "response_protobuf_bytes")):
            with self.subTest(field=field):
                old = data[field]
                data[field] = old + 1
                with self.assertRaises(RuntimeError):
                    CHECK(self.resources, self.query)
                data[field] = old

    def test_missing_memory_or_response_measurement_is_not_success(self):
        for data, field in ((self.resources, "cli_peak_rss_kib"), (self.query, "response_protobuf_bytes")):
            with self.subTest(field=field):
                old = data[field]
                data[field] = 0
                with self.assertRaises(RuntimeError):
                    CHECK(self.resources, self.query)
                data[field] = old

    def test_old_cleanup_and_failed_current_exit_do_not_qualify_scan(self):
        for field, value in (("clean_exit", False), ("reaped", False), ("expectations_complete", False), ("exit_status", -15)):
            resources = copy.deepcopy(self.resources)
            resources["process_outcome"][field] = value
            with self.subTest(field=field), self.assertRaises(RuntimeError):
                CHECK(resources, self.query)
        self.resources["historical_shutdown_cleanup"] = True
        with self.assertRaises(RuntimeError):
            CHECK(self.resources, self.query)


if __name__ == "__main__":
    unittest.main()
