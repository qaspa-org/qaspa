#!/usr/bin/env python3
"""Configuration preflight for the controlled Stage B bundle (G9.3).

Validates the existing configuration surfaces (service environment variables, kaspad flags and the optional
Stratum bridge config.yaml) against the verified bundle manifest. Static checks run first and abort before any
network or database contact. Live checks use the indexer's own RPC client and a read-only PostgreSQL session,
so a failed preflight cannot mutate a wallet or database or advertise readiness.

  preflight.py --bundle DIR [--env FILE] [--bridge-config FILE] [--allow-dev-override NAME ...] -- KASPAD_ARGS...

Live checks need the indexer requirements (psycopg2, grpcio) on sys.path, e.g. the indexer's environment.
"""
import argparse
import asyncio
import ipaddress
import json
import os
from pathlib import Path
import re
import socket
import sys
from urllib.parse import urlsplit

import yaml

import pgconn
import release

INDEXER = Path(__file__).resolve().parents[1] / "indexer"
OTHER_NETWORKS = ("--testnet", "--devnet", "--simnet", "--override-params-file", "--netsuffix")
NODE_VALUE_FLAGS = ("--appdir", "--rpclisten", "--rpclisten-borsh", "--rpclisten-json", "--listen", "--logdir")
# name -> predicate over (env, node flags); each is a development convenience that must never apply silently
DEV_OVERRIDES = {
    # Match the API's getEnvBool with a true default (config.go).
    "rate-limit-disabled": lambda env, node: env.get("RATE_LIMIT_ENABLED", "").lower() not in ("", "true", "1"),
    "cors-wildcard": lambda env, node: "*" in env.get("CORS_ALLOWED_ORIGINS", "*").split(","),
    "unsafe-rpc": lambda env, node: "--unsaferpc" in node,
    "unsynced-mining": lambda env, node: "--enable-unsynced-mining" in node,
    "example-db-password": lambda env, node: any(urlsplit(env.get(k, "")).password == "qaspa"
                                                 for k in ("DATABASE_URL", "SQL_URI")),
}


class Failed(Exception):
    pass


# Database URLs in messages: the bundle's one redaction (pgconn.py; upgrade plan §6).
redact = pgconn.redact


def read_env(path):
    if path is None:
        return dict(os.environ), []
    errors, env = [], {}
    # Preserve carriage returns: Bash does not treat them as line endings.
    with Path(path).open(newline="\n") as config:
        lines = config.read().split("\n")
    for line in lines:
        if line.strip() and not line.lstrip().startswith("#"):
            key, sep, value = line.partition("=")
            if not sep:
                raise Failed(f"malformed line in {path}")
            if "RATE_LIMIT_ENABLED" in line:
                # services.env is also sourced by Bash. Only accept a literal assignment for this control, alone on its
                # line: `export` or another command before it would otherwise pass unread.
                match = re.fullmatch(r"""[ \t]*(?:export[ \t]+)?RATE_LIMIT_ENABLED=([\w.+-]*|'[^']*'|"[^"$`\\]*")[ \t]*""", line)
                if not match:
                    raise Failed("9: RATE_LIMIT_ENABLED in the env file must be a literal shell assignment")
                literal = match[1]
                env["RATE_LIMIT_ENABLED"] = literal[1:-1] if literal.startswith(("'", '"')) else literal
            else:
                env[key.strip()] = value.strip().strip('"')
    # The bundle launcher sources the file without clearing this variable first.
    env.setdefault("RATE_LIMIT_ENABLED", os.environ.get("RATE_LIMIT_ENABLED", ""))
    if any(env.get(k) for k in ("DATABASE_URL", "SQL_URI")) and Path(path).stat().st_mode & 0o077:
        errors.append(f"8: {path} holds database credentials but is readable by group/others (chmod 600)")
    return env, errors


def upgrade_marker_errors(home):
    """11. an upgrade operation not in a final state owns the instance until it is recovered (upgrade plan 4.8). The
    operation's own start (QASPA_UPGRADE_OP, its holder alive or the previous release RETURNED) is not refused."""
    own = os.environ.get("QASPA_UPGRADE_OP", "")
    for path in sorted(Path(home, "upgrades").glob("*/state.json")):
        try:
            record = json.loads(path.read_text())
            state = record.get("state")
        except (OSError, ValueError):
            record, state = {}, "unreadable"
        if state in ("DONE", "ABORTED", "RESTORED", "RESTORED_STOPPED"):
            continue
        if own and path.parent.name == own and (state == "RETURNED" or holder_alive(record.get("holder") or {})):
            continue
        op = path.parent.name
        return [f"11: upgrade operation {op} is {state}, not finished; close it first: python3.11 -I -B "
                f"{path.parent}/tool/upgrade.py recover --home {home} {op}"]
    return []


def holder_alive(holder):
    try:
        boot = Path("/proc/sys/kernel/random/boot_id").read_text().strip()
        fields = Path(f"/proc/{holder['pid']}/stat").read_text().rsplit(")", 1)[1].split()
        return fields[0] != "Z" and holder.get("boot") == boot and holder.get("start") == fields[19]
    except (OSError, KeyError, IndexError, TypeError):
        return False


def parse_node(args):
    flags = {}
    for arg in args:
        name, _, value = arg.partition("=")
        flags.setdefault(name, []).append(value)
    return flags


def host_of(address):
    """Host part of host:port, [v6]:port or a bare IP."""
    match = re.fullmatch(r"\[([^\]]+)\](?::\d+)?|([^:]*)(?::\d+)?|([0-9a-fA-F:]+)", address)
    return next(g for g in match.groups() if g is not None) if match else address


def is_internal(host, hostnames_ok):
    if host in ("localhost",):
        return True
    try:
        ip = ipaddress.ip_address(host)
    except ValueError:
        return hostnames_ok and bool(host)  # a client may name a private service host (Compose); a bind may not
    return (ip.is_loopback or ip.is_private) and not ip.is_unspecified


def bridge_config_errors(path):
    """Validate the effective bind addresses accepted by BridgeConfig::from_yaml."""
    errors = []
    try:
        config = yaml.safe_load(Path(path).read_text())
    except (OSError, yaml.YAMLError):
        return ["7: bridge config is unreadable or malformed YAML"]
    if config is None:
        config = {}
    if not isinstance(config, dict):
        return ["7: bridge config must be a YAML mapping"]

    def check_bind(label, value, normalized_port=False):
        if value is None:
            return
        if not isinstance(value, (str, int)) or isinstance(value, bool):
            errors.append(f"7: bridge {label} must be a port or host:port string")
            return
        value = str(value).strip()
        if not value:
            return
        address = value
        # BridgeConfig::normalize_port + bind_addr_from_port: bare ports and ':port' bind on 0.0.0.0.
        if normalized_port and (value.startswith(":") or value.isdigit()):
            port = value[1:] if value.startswith(":") else value
            if not port.isdigit():
                errors.append(f"7: bridge {label} has an invalid port {value!r}")
                return
            address = f"0.0.0.0:{port}"
        host = host_of(address)
        if ":" not in address or not host:
            errors.append(f"7: bridge {label} {value!r} is not a valid host:port bind address")
        elif not is_internal(host, False):
            errors.append(f"7: bridge {label} {value!r} binds beyond loopback/private interfaces")

    # health_check_port is passed directly to TcpListener::bind (not normalized).
    check_bind("health_check_port", config.get("health_check_port"), normalized_port=False)
    check_bind("web_dashboard_port", config.get("web_dashboard_port"), normalized_port=True)

    instances = config.get("instances")
    if instances is None:
        # Single-instance mode uses InstanceConfig::default() when stratum_port is omitted or empty.
        check_bind("stratum_port", config.get("stratum_port") or ":5555", normalized_port=True)
        check_bind("prom_port", config.get("prom_port"), normalized_port=True)
    else:
        if not isinstance(instances, list) or not instances:
            errors.append("7: bridge instances must be a non-empty YAML sequence")
        else:
            for index, instance in enumerate(instances):
                if not isinstance(instance, dict):
                    errors.append(f"7: bridge instances[{index}] must be a YAML mapping")
                    continue
                if "stratum_port" not in instance:
                    errors.append(f"7: bridge instances[{index}] is missing stratum_port")
                    continue
                check_bind(f"instances[{index}].stratum_port", instance.get("stratum_port"), normalized_port=True)
                check_bind(f"instances[{index}].prom_port", instance.get("prom_port"), normalized_port=True)
    return errors


def static_checks(manifest, env, node, bundle, bridge_config, allowed):
    errors, profile = [], manifest["profile"]
    # 1. explicit network/profile selection
    if env.get("ADDRESS_PROFILE") != profile["name"]:
        errors.append(f"1: ADDRESS_PROFILE must explicitly select {profile['name']}")
    selectors = {key for key in node if key.startswith("--pq-")}
    if (selectors != {profile["node_flag"]} or node.get(profile["node_flag"]) != [""]
            or any(f in node for f in OTHER_NETWORKS + ("-C", "--configfile"))):
        errors.append(f"1: kaspad must run with {profile['node_flag']} only, configured on the command line")
    # 2. one immutable identity for every component
    if env.get("EXPECTED_GENESIS_HASH", "").lower() != profile["genesis_hash"]:
        errors.append(f"2: EXPECTED_GENESIS_HASH must be the bundle Genesis {profile['genesis_hash']}")
    if env.get("EXPECTED_NETWORK_NAME", "kaspa-devnet") != profile["network"]:
        errors.append(f"2: EXPECTED_NETWORK_NAME must be {profile['network']}")
    sources = [env[k] for k in sorted(env) if re.fullmatch(r"KASPAD_HOST_\d+", k)]
    if any(not env.get(f"KASPAD_HOST_{i}") for i in range(1, len(sources) + 1)):
        errors.append("2: configure contiguous KASPAD_HOST_1..N")
    if not sources or env.get("KASPAD_ENABLED", "").lower() != "true" or env.get("KASPAD_RPC_ADDRESS") not in sources:
        errors.append("2: KASPAD_RPC_ADDRESS (with KASPAD_ENABLED=true) must be one of the indexer KASPAD_HOST_n")
    # the API reads only DATABASE_URL (services/api/cmd/api/main.go); the indexer prefers SQL_URI when it is set
    if not env.get("DATABASE_URL"):
        errors.append("2: DATABASE_URL is required: the API reads only DATABASE_URL")
    elif env.get("SQL_URI") and env["DATABASE_URL"] != env["SQL_URI"]:
        errors.append("2: API and indexer must use one PostgreSQL database (DATABASE_URL / SQL_URI)")
    # 6. a dedicated node directory that holds no other network
    appdir = (node.get("--appdir") or [""])[-1]
    if not appdir:
        errors.append("6: --appdir must be explicit; the shared default directory can mix networks")
    else:
        path = Path(appdir).expanduser().resolve()
        foreign = sorted(p.name for p in path.iterdir() if p.is_dir() and p.name != profile["data_dir"]) \
            if path.is_dir() else []
        if foreign:
            errors.append(f"6: --appdir {path} already holds other data {foreign}; use a {profile['data_dir']}-only dir")
        if path == Path(bundle).resolve() or Path(bundle).resolve() in path.parents:
            errors.append("6: --appdir must not be inside the release bundle")
    # 7. Private qualification confines node binds, selected peers and the API to loopback.
    if profile["name"] == release.QUALIFICATION:
        listeners = ("--listen", "--rpclisten", "--rpclisten-borsh", "--rpclisten-json", "--connect", "--addpeer", "--externalip")
        endpoints = [v for flag in listeners for v in node.get(flag, []) if v not in ("", "default")]
        for address in sources + endpoints + [env.get("HOST", "")]:
            try:
                loopback = ipaddress.ip_address(host_of(address)).is_loopback
            except ValueError:
                loopback = False
            if not loopback:
                errors.append("7: qualification requires explicit loopback addresses")
                break
        if "--reset-db" in node or "--resetdb" in node:
            errors.append("6: qualification refuses database reset")
    # Common RPC and Stratum restrictions also apply to the pilot.
    for flag in ("--rpclisten", "--rpclisten-borsh", "--rpclisten-json"):
        for value in node.get(flag, []):
            if value in ("", "default"):
                continue
            if value == "public" or not is_internal(host_of(value), False):
                errors.append(f"7: {flag}={value} exposes node RPC beyond loopback/private interfaces")
    for address in sources + [env.get("KASPAD_RPC_ADDRESS", "")]:
        if address and not is_internal(host_of(address), True):
            errors.append(f"7: node RPC client address {address} is a public address")
    if bridge_config:
        errors.extend(bridge_config_errors(bridge_config))
    # 8. secrets only through the environment or a private env file; none embedded in kaspad flags
    if any(re.search(r"://[^/@\s]*:[^/@\s]*@", a) for a in sum(node.values(), [])):
        errors.append("8: credentials must not appear on the kaspad command line")
    # 9. development overrides are explicit and never valid outside a development bundle
    for name, active in DEV_OVERRIDES.items():
        if active(env, node) and (name not in allowed or manifest["release_class"] != "development"):
            errors.append(f"9: development override {name} is active; acknowledge it with --allow-dev-override "
                          f"{name} (only valid for a development bundle)")
    if any(f in node for f in ("--num-prealloc-utxos", "--prealloc-address", "--prealloc-amount")):
        errors.append("9: UTXO preallocation is a development-only override and is refused by this profile")
    return errors


def check_node_identity(manifest, dag, server):
    """3. the node serves the bundle chain: the PQ identity it reports in getServerInfo (chain id, Genesis, payment
    contract) is the bundle's. That identity is configuration and survives pruning; fetching the Genesis block does not
    once a non-archival node prunes it (#131). Returns the node network name."""
    profile = manifest["profile"]
    if server.get("error") or not all(server.get(k) for k in ("pqChainId", "genesisHash", "pqPaymentVersion")):
        raise Failed("3: node reports no PQ chain identity")
    if (server.get("hasStealthSupport") or server.get("hasMldsaMaster") or server.get("mldsaMasterEnabled")
            or server.get("mldsaMasterActivationDaa") is not None):
        raise Failed("3: PQ node advertises an incompatible legacy capability")
    theirs = (str(server["pqChainId"]).lower(), str(server["genesisHash"]).lower(), int(server["pqPaymentVersion"]))
    if theirs != (profile["chain_id"], profile["genesis_hash"], profile["admission_contract"]):
        raise Failed(f"3: node serves chain {theirs[0]} Genesis {theirs[1]} contract {theirs[2]}, not the bundle chain "
                     f"{profile['chain_id']} Genesis {profile['genesis_hash']} contract {profile['admission_contract']}")
    if (dag.get("error") or dag.get("networkName") != profile["network"]
            or server.get("networkId") != profile["network"].removeprefix("kaspa-")):
        raise Failed("3: node did not report the bundle network")
    return dag["networkName"]


def check_schema(manifest, version):
    """4. exact schema: absent (fresh install, `api migrate` comes later in the install order) or the bundle's."""
    expected = manifest["db_schema"]["version"]
    if version is not None and version != expected:
        direction = "newer than this bundle can open" if version > expected else "older; upgrade it (PILOT.md upgrade)"
        raise Failed(f"4: PostgreSQL schema {version} is not {expected} ({direction})")


def check_index(manifest, network, metadata, has_rows, cursor_known, pruning_point):
    """5 and 10. a bound index must match the source; a full-history view needs a source that retains Genesis."""
    genesis = manifest["profile"]["genesis_hash"]
    if not metadata:
        if has_rows:
            raise Failed("5: existing index rows without identity; reindex into an empty database")
        if pruning_point != genesis:
            raise Failed(f"10: source history starts at {pruning_point}, not Genesis; full history unavailable")
        return
    start, cursor = metadata.get("history_start_hash"), metadata.get("vspc_last_start_hash")
    if not metadata.get("network_name") or not start or metadata.get("history_from_genesis") not in ("true", "false"):
        raise Failed("5: incomplete stored index identity; reindex into an empty database")
    if metadata["network_name"] != network:
        raise Failed(f"5: index belongs to network {metadata['network_name']}, node serves {network}")
    stored_genesis = metadata.get("expected_genesis_hash")
    if stored_genesis and stored_genesis != genesis:
        raise Failed(f"5: index is bound to Genesis {stored_genesis}, bundle expects {genesis}")
    if metadata["history_from_genesis"] == "true" and start != genesis:
        raise Failed("5: index history starts from another Genesis")
    if metadata["history_from_genesis"] != "true":
        raise Failed("10: index does not cover history from Genesis; the declared full-history view is unsatisfied")
    if not cursor_known:
        raise Failed(f"5: source does not know the index cursor {cursor or start}; it cannot resume this index")


# a lock held on vars/blocks/goose_db_version, or a slow server, must not keep preflight waiting after it connected
DB_READ_TIMEOUT_MS = 10000


def database_state(url):
    """4. read-only, time-bounded session: schema version, stored index identity and whether index rows exist."""
    try:
        pgconn.validate_destination_environment(pgconn.fields(url))
    except pgconn.Refused as exc:
        raise Failed(f"4: PostgreSQL {redact(url)} destination refused: {exc}") from None
    import psycopg2
    try:
        conn = psycopg2.connect(url, connect_timeout=5,
                                options=f"-c default_transaction_read_only=on -c statement_timeout={DB_READ_TIMEOUT_MS}"
                                        f" -c lock_timeout={DB_READ_TIMEOUT_MS}")
    except psycopg2.Error:
        raise Failed(f"4: PostgreSQL {redact(url)} is unreachable") from None
    try:
        return read_database_state(conn)
    except psycopg2.Error as exc:  # e.g. lock_timeout/statement_timeout expiry; the message names no credentials
        detail = ((exc.pgerror or str(exc)).strip().splitlines() or [""])[0]
        raise Failed(f"4: PostgreSQL {redact(url)} read failed: {type(exc).__name__}: {detail}") from None
    finally:
        conn.close()  # discards the read-only transaction


def read_database_state(conn):
    """The reads of database_state on its read-only, time-bounded session."""
    with conn.cursor() as cur:
        cur.execute("SELECT to_regclass('goose_db_version'), to_regclass('vars'), to_regclass('blocks')")
        goose, vars_table, blocks = cur.fetchone()
        version = metadata = has_rows = None
        if goose:
            cur.execute("SELECT max(version_id) FROM goose_db_version WHERE is_applied")
            version = cur.fetchone()[0]
        if vars_table:
            cur.execute("SELECT key, value FROM vars WHERE key IN ('network_name', 'history_start_hash', "
                        "'history_from_genesis', 'vspc_last_start_hash', 'expected_genesis_hash')")
            metadata = dict(cur.fetchall())
        if blocks:
            cur.execute("SELECT EXISTS (SELECT 1 FROM blocks)")
            has_rows = cur.fetchone()[0]
    return version, metadata, has_rows


def live_checks(manifest, env):
    sources = [env[k] for k in sorted(env) if re.fullmatch(r"KASPAD_HOST_\d+", k)]
    for address in sources:
        host, _, port = address.rpartition(":")
        try:
            socket.create_connection((host_of(host) or host, int(port)), timeout=5).close()
        except (OSError, ValueError):
            raise Failed(f"3: node RPC {address} is unreachable") from None
    sys.path.insert(0, str(INDEXER))
    try:
        from kaspad.KaspadClient import KaspadClient
    except ImportError as exc:
        raise Failed(f"live checks need the indexer requirements ({exc})") from None

    def rpc(address, command, params):
        host, _, port = address.rpartition(":")
        try:
            response = asyncio.run(KaspadClient(host, port).request(command, params, timeout=30))
            return response[command[:-7] + "Response"]
        except Exception as exc:  # the indexer client raises its own communication errors
            raise Failed(f"3: node RPC {address} {command} failed: {type(exc).__name__}") from None

    networks = {check_node_identity(manifest, rpc(a, "getBlockDagInfoRequest", {}), rpc(a, "getServerInfoRequest", {}))
                for a in sources}
    if len(networks) != 1:
        raise Failed(f"3: configured nodes disagree on the network {sorted(networks)}")
    version, metadata, has_rows = database_state(env["DATABASE_URL"])  # static check 2: SQL_URI, if set, is equal
    check_schema(manifest, version)
    dag = rpc(sources[0], "getBlockDagInfoRequest", {})
    cursor = metadata and (metadata.get("vspc_last_start_hash") or metadata.get("history_start_hash"))
    known = bool(cursor) and not rpc(sources[0], "getBlockRequest",
                                     {"hash": cursor, "includeTransactions": False}).get("error")
    check_index(manifest, networks.pop(), metadata, has_rows, known, dag.get("pruningPointHash"))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--bundle", type=Path, required=True)
    parser.add_argument("--env", type=Path, help="KEY=VALUE file (default: the process environment)")
    parser.add_argument("--bridge-config", type=Path)
    parser.add_argument("--allow-dev-override", action="append", default=[], choices=sorted(DEV_OVERRIDES))
    parser.add_argument("--static-only", action="store_true", help="skip node/DB checks; never reports PASS")
    parser.add_argument("node_args", nargs="*", help="kaspad arguments after --")
    args = parser.parse_args()
    try:
        manifest = release.verify(args.bundle)
        env, errors = read_env(args.env)
        if args.env is not None:   # services.env lives in $QASPA_HOME
            errors += upgrade_marker_errors(args.env.resolve().parent)
        errors += static_checks(manifest, env, parse_node(args.node_args), args.bundle, args.bridge_config,
                                set(args.allow_dev_override))
        if errors:
            raise Failed("\n  ".join(errors))
        if args.static_only:
            print("PREFLIGHT=STATIC_OK (node/PostgreSQL/index/history checks NOT RUN; not ready)")
            return
        live_checks(manifest, env)
    except (Failed, release.Rejected, OSError, KeyError, ValueError) as exc:
        parser.exit(1, f"PREFLIGHT=FAILED\n  {exc}\n")
    print(f"PREFLIGHT=PASS {manifest['profile']['name']} Genesis {manifest['profile']['genesis_hash']}")


if __name__ == "__main__":
    main()
