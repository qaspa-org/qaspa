#!/usr/bin/env python3
"""Check the Services configuration before starting it. Reads only the rendered Compose configuration:

  docker compose config --format json | python3 check.py

Starts nothing and contacts no node, database or service. Prints names, hosts and ports, never a password.
"""
import ipaddress
import json
import re
import sys
from urllib.parse import parse_qsl, urlsplit

PROFILE = "pq-testnet-2"
GENESIS = "9e08ec30413cac116da00cce1d4eacc1c2fb27f8273efc64a1d0b887ee0646c0"
NETWORK_NAME = "kaspa-testnet-2"  # the name the node reports for this profile
ADDRESS_PREFIX = "qaspa-test2"
DATABASE = "qaspa_testnet2"
NODE_PORT = 16210
OTHER_NODE_PORTS = {16110: "Mainnet", 16510: "Simnet", 16610: "Devnet"}
DATABASE_PARAMETERS = {"sslmode"}  # others, such as host or port, override the address in front of them
SERVICES = ("postgres", "migrate", "indexer", "api", "socket", "explorer")


def is_loopback(host):
    try:
        return host == "localhost" or ipaddress.ip_address(host or "").is_loopback
    except ValueError:
        return False


def endpoint(text):
    """host and port of `host:port`, or None"""
    host, _, port = (text or "").strip().rpartition(":")
    return (host.strip("[]"), int(port)) if host and port.isdigit() and int(port) < 65536 else None


def database(url):
    """host, port and name of a PostgreSQL URL, or None. Never the user or the password."""
    try:
        parts = urlsplit(url)
        if parts.scheme not in ("postgres", "postgresql") or not parts.hostname:
            return None
        return parts.hostname, parts.port or 5432, parts.path.lstrip("/")
    except ValueError:
        return None


def check(config):
    errors = []
    fail = errors.append
    services = config.get("services") or {}
    missing = [name for name in SERVICES if name not in services]
    if missing:
        return [f"the configuration has no service {', '.join(missing)}"]
    env = {name: {k: "" if v is None else str(v) for k, v in (services[name].get("environment") or {}).items()}
           for name in SERVICES}

    # one chain everywhere
    for name in ("indexer", "api", "socket"):
        for key, expected in (("ADDRESS_PROFILE", PROFILE), ("EXPECTED_GENESIS_HASH", GENESIS)):
            if env[name].get(key, "").strip().lower() != expected:
                fail(f"{name}: {key} is {env[name].get(key) or 'not set'}, expected {expected}")
    if env["socket"].get("EXPECTED_NETWORK_NAME") != NETWORK_NAME:
        fail(f"socket: EXPECTED_NETWORK_NAME is {env['socket'].get('EXPECTED_NETWORK_NAME') or 'not set (Devnet)'}, "
             f"expected {NETWORK_NAME}")
    if env["indexer"].get("ENABLE_STEALTH_INDEXING", "").lower() != "false":
        fail("indexer: ENABLE_STEALTH_INDEXING must be false")
    if env["api"].get("ENABLE_STEALTH", "").lower() != "false":
        fail("api: ENABLE_STEALTH must be false")

    # one database, the one this project starts
    published = {str(port.get("published")) for port in services["postgres"].get("ports") or []}
    if env["postgres"].get("POSTGRES_DB") != DATABASE:
        fail(f"postgres: the database is {env['postgres'].get('POSTGRES_DB') or 'not set'}, expected {DATABASE}")
    password = env["postgres"].get("POSTGRES_PASSWORD", "")
    if not re.fullmatch(r"[A-Za-z0-9]{16,}", password):
        fail("postgres: PG_PASSWORD must be at least 16 letters and digits")
    for name in ("migrate", "indexer", "api"):
        urls = {key: env[name][key] for key in ("SQL_URI", "DATABASE_URL") if env[name].get(key)}
        if not urls:
            fail(f"{name}: DATABASE_URL is not set")
        # the indexer prefers SQL_URI, the API reads only DATABASE_URL
        for key, url in urls.items():
            target = database(url)
            if target is None:
                fail(f"{name}: {key} is not a PostgreSQL URL")
                continue
            parameters = {key for key, _ in parse_qsl(urlsplit(url).query, keep_blank_values=True)} - DATABASE_PARAMETERS
            if parameters:
                fail(f"{name}: {key} has parameters that are not supported: {', '.join(sorted(parameters))}")
            host, port, database_name = target
            if not is_loopback(host) or str(port) not in published or database_name != DATABASE:
                fail(f"{name}: {key} points to {host}:{port}/{database_name}, not to this project's {DATABASE}")
        redirects = sorted(key for key in env[name] if key.startswith("PG"))
        if redirects:
            fail(f"{name}: {', '.join(redirects)} can redirect the database connection")

    # the nodes: the first one, and an optional standby
    nodes = {}
    for name in ("indexer", "socket"):
        listed = {int(key[12:]): value for key, value in env[name].items() if re.fullmatch(r"KASPAD_HOST_\d+", key)}
        if sorted(listed) != list(range(1, len(listed) + 1)):
            fail(f"{name}: KASPAD_HOST_1, _2, ... must be numbered without a gap")
        nodes[name] = [listed[number].strip() for number in sorted(listed)]
        if not nodes[name]:
            fail(f"{name}: KASPAD_HOST_1 is not set")
        if len(set(nodes[name])) != len(nodes[name]):
            fail(f"{name}: the same node is listed twice")
    if nodes["indexer"] != nodes["socket"]:
        fail("indexer and socket use different nodes")
    api_node = env["api"].get("KASPAD_RPC_ADDRESS", "")
    if env["api"].get("KASPAD_ENABLED", "").lower() not in ("true", "1"):
        fail("api: KASPAD_ENABLED must be true")
    if api_node not in nodes["indexer"]:
        fail("api: KASPAD_RPC_ADDRESS is not one of the indexer's nodes")
    for address in sorted({*nodes["indexer"], *nodes["socket"], api_node} - {""}):
        target = endpoint(address)
        if target is None:
            fail(f"node {address}: expected host:port")
        elif not is_loopback(target[0]):
            fail(f"node {address}: Socket.IO uses TLS for any address that is not loopback and the node has none; "
                 "use an SSH tunnel")
        elif target[1] in OTHER_NODE_PORTS:
            fail(f"node {address}: this is the {OTHER_NODE_PORTS[target[1]]} port, {PROFILE} uses {NODE_PORT}")

    # nothing is public
    for name in SERVICES:
        for port in services[name].get("ports") or []:
            if not is_loopback(port.get("host_ip")):
                fail(f"{name}: port {port.get('published')} is published on every interface")
    if not is_loopback(env["api"].get("HOST", "")):
        fail("api: HOST must be 127.0.0.1")
    command = [str(part) for part in services["socket"].get("command") or []]
    binds = [endpoint(value) for flag, value in zip(command, command[1:]) if flag in ("-b", "--bind")]
    if not binds or not all(bind and is_loopback(bind[0]) for bind in binds):
        fail("socket: gunicorn must be bound to 127.0.0.1")

    # what the browser calls
    args = (services["explorer"].get("build") or {}).get("args") or {}
    for key, expected in (("VITE_NETWORK_ID", PROFILE), ("VITE_ADDRESS_PREFIX", ADDRESS_PREFIX)):
        if args.get(key) != expected:
            fail(f"explorer: {key} is {args.get(key) or 'not set'}, expected {expected}")
    origins = {}
    for name, key in (("api", "CORS_ALLOWED_ORIGINS"), ("socket", "CORS_ORIGINS")):
        origins[name] = {origin.strip() for origin in env[name].get(key, "").split(",") if origin.strip()}
        if not origins[name] or "*" in origins[name]:
            fail(f"{name}: {key} must name the Explorer's address, not every site")
        for origin in sorted(origins[name] - {"*"}):
            parts = urlsplit(origin)
            if parts.scheme not in ("http", "https") or not parts.netloc or parts.path or parts.query:
                fail(f"{name}: {key}: {origin} is not an origin (scheme://host[:port], no path)")
    if origins["api"] != origins["socket"]:
        fail("api and socket allow different Explorer addresses")
    for key in ("VITE_API_BASE", "VITE_SOCKET_URL"):
        address = args.get(key) or ""
        if (key, address) in (("VITE_API_BASE", "/api"), ("VITE_SOCKET_URL", "/")):
            continue
        url = urlsplit(address)
        if url.scheme not in ("http", "https") or not url.hostname:
            fail(f"explorer: {key} is not an http(s) address")
            continue
        for origin in map(urlsplit, sorted(origins["api"] - {"*"})):
            if origin.scheme == "https" and url.scheme == "http":
                fail(f"explorer: {key} is http, but the page is https; the browser blocks it")
            if is_loopback(url.hostname) and origin.hostname and not is_loopback(origin.hostname):
                fail(f"explorer: {key} is a loopback address, but the page is opened from {origin.hostname}")

    # one commit everywhere, the migrations included
    tags = {name: (services[name].get("image") or "").rpartition(":")[2] for name in SERVICES if name != "postgres"}
    for name, tag in tags.items():
        if not re.fullmatch(r"[0-9a-f]{40}", tag):
            fail(f"{name}: QASPA_SERVICES_SHA must be a full commit hash")
    if len(set(tags.values())) > 1:
        fail("the images are from different commits: " + ", ".join(f"{name} {tag[:12]}" for name, tag in tags.items()))
    if services["migrate"].get("image") != services["api"].get("image"):
        fail("migrate and api must use the same image")
    return errors


def main():
    try:
        config = json.load(sys.stdin)
    except ValueError:
        sys.exit("expected the output of `docker compose config --format json` on standard input")
    errors = check(config)
    for error in errors:
        print(f"FAIL {error}")
    if errors:
        sys.exit(1)
    print(f"OK the Services are configured for {PROFILE}. Not checked: whether the node and the database answer.")


if __name__ == "__main__":
    main()
