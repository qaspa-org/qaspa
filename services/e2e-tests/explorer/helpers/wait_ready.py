"""Wait until the API's /ready shows a usable index: database, schema, index progress and freshness all "ok".

The chain check is printed but not required. This legacy testnet has no pinned genesis, so the chain stays
"unconfigured" unless EXPECTED_GENESIS_HASH is given to the API. Exits non-zero on timeout and prints the last state.
Usage: python helpers/wait_ready.py [API_URL] [TIMEOUT_SECONDS]
"""
import json
import sys
import time
import urllib.error
import urllib.request

REQUIRED = ("database", "schema", "index_progress", "freshness")


def ready_state(url):
    try:
        with urllib.request.urlopen(f"{url}/ready", timeout=5) as r:
            return json.load(r)
    except urllib.error.HTTPError as e:  # 503 still carries the checks
        return json.load(e)


def main():
    url = sys.argv[1] if len(sys.argv) > 1 else "http://localhost:8080"
    deadline = time.time() + (int(sys.argv[2]) if len(sys.argv) > 2 else 300)
    last = None
    while time.time() < deadline:
        try:
            last = ready_state(url)
            checks = last.get("checks", {})
            if all(checks.get(c) == "ok" for c in REQUIRED):
                print(f"index ready: checks={checks} coverage={last.get('coverage')}")
                return 0
        except (OSError, ValueError) as e:
            last = repr(e)
        time.sleep(2)
    print(f"index not ready before timeout; last /ready: {last}", file=sys.stderr)
    return 1


if __name__ == "__main__":
    sys.exit(main())
