#!/usr/bin/env python3
"""Measure one finite CLI session; only the named historical source permits reported shutdown cleanup."""
import json
import resource
import signal
import sys
import time

from cli_session import run_session

# This pinned source has the known competing wallet/watcher stop receivers.
HISTORICAL_SHUTDOWN_SOURCE = "2f46444e058528e0c2a5041ac01e2f8fc12334a7"


def historical_cleanup_qualified(outcome, source):
    signals = outcome["cleanup_signals"]
    status = outcome["exit_status"]
    return (
        source == HISTORICAL_SHUTDOWN_SOURCE
        and outcome["expectations_complete"]
        and outcome["reaped"]
        and outcome["shutdown_timed_out"]
        and bool(signals)
        and all(value in (signal.SIGTERM, signal.SIGKILL) for value in signals)
        and type(status) is int
        and (status == 0 or -status in signals)
    )


def main():
    if len(sys.argv) not in (9, 10):
        raise SystemExit("expected CLI, home, password, script, report, keys, scope, source and optional record count")
    cli, home, password, script, report, keys, scope, source = sys.argv[1:9]
    records = int(sys.argv[9]) if len(sys.argv) == 10 else 1025
    started = time.monotonic()
    outcome = None
    strict_code = qualification_code = 1
    historical_cleanup = False
    try:
        outcome = run_session(cli, home, password, script)
        strict_code = 0 if outcome["expectations_complete"] and outcome["clean_exit"] else 1
        historical_cleanup = historical_cleanup_qualified(outcome, source)
        qualification_code = 0 if strict_code == 0 or historical_cleanup else 1
    finally:
        usage = resource.getrusage(resource.RUSAGE_CHILDREN)
        if usage.ru_maxrss <= 0:
            qualification_code = 1
        with open(report, "w") as output:
            json.dump({
                "session_elapsed_ms": round((time.monotonic() - started) * 1000),
                "driver_exit_code": strict_code,
                "qualification_exit_code": qualification_code,
                "historical_shutdown_cleanup": historical_cleanup,
                "process_outcome": outcome,
                "cli_peak_rss_kib": usage.ru_maxrss,
                "cli_user_seconds": usage.ru_utime,
                "cli_system_seconds": usage.ru_stime,
                "retained_records": records,
                "retained_keys": int(keys),
                "source": source,
                "scope": scope,
                "shutdown_scope": ("finite read/export only; no historical graceful-shutdown or full downgrade qualification"
                                   if source == HISTORICAL_SHUTDOWN_SOURCE else "current CLI: completed expectations and clean exit zero required"),
            }, output)
    sys.exit(qualification_code)


if __name__ == "__main__":
    main()
