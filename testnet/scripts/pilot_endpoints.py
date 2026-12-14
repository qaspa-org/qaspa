#!/usr/bin/env python3
"""Turn `pilot status --json` (stdin) into the controller's PILOT_NODES / PILOT_MINERS.

The pilot launcher (testnet/pilot/pilot.py) is the one source of its endpoints; this only reformats them for
`make run-controller-pilot`, which evals the printed `export` lines. Every miner slot the pilot reports is listed,
running or not, so a miner started later (`pilot miner start --count 3`) shows up without restarting the controller.
"""
import json
import shlex
import sys


def endpoints(status):
    """(PILOT_NODES, PILOT_MINERS) from a parsed `pilot status --json` object."""
    try:
        nodes = [f"{name}={row['grpc']}/{int(row['ports']['p2p'])}" for name, row in status["nodes"].items()]
        miners = [f"{name}={row['stats_endpoint']}@{row['node']}" for name, row in status["miners"].items()]
    except (KeyError, TypeError, ValueError, AttributeError) as error:
        raise ValueError(f"pilot status --json has no endpoint field {error}; use a testnet/pilot that reports "
                         "nodes.*.ports and miners.*.stats_endpoint") from None
    if not nodes:
        raise ValueError("pilot status --json lists no node")
    return ",".join(nodes), ",".join(miners)


def main():
    try:
        nodes, miners = endpoints(json.load(sys.stdin))
    except ValueError as error:  # json.JSONDecodeError is a ValueError
        print(f"pilot_endpoints: {error}", file=sys.stderr)
        return 1
    print(f"export PILOT_NODES={shlex.quote(nodes)}")
    print(f"export PILOT_MINERS={shlex.quote(miners)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
