#!/usr/bin/env python3
"""Persistent three-node private PQ devnet; Services stay under their existing runbook.

The launcher uses only the Python standard library. RPC observation runs the existing
wallet observer in a bounded child, using this interpreter's grpcio/grpcio-tools.
No command deletes chain data, service databases, wallets or backups.
"""
import argparse
from collections import deque
from concurrent.futures import ThreadPoolExecutor
from contextlib import contextmanager
import fcntl
import hashlib
import json
import math
import os
from pathlib import Path
import runpy
import select
import signal
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
import uuid

ROOT = Path(__file__).resolve().parents[2]
NODES = {f"node-{name}": (16610 + i * 10, 16611 + i * 10, 17610 + i * 10)
         for i, name in enumerate("abc")}
MINERS = tuple(f"miner-{i}" for i in range(1, 4))
MINER_STATS_PORT = 19090
# Admission revision; signing format and the immutable devnet identity stay v1.
PQ_PAYMENT_CONTRACT_VERSION = 2


def miner_endpoints(index):
    """Miner `index`'s node, that node's gRPC port and the miner's stats port: one definition for spawn and status."""
    node = list(NODES)[index]
    return node, NODES[node][0], MINER_STATS_PORT + index

DEFAULTS = dict(payout_addresses=[], miner_count=2, mining_threads=2, target_bps=10.0,
                node_ram_scale=0.2, node_async_threads=2, startup_timeout=120, stop_timeout=120)
NODE_FLAGS = ("--pq-devnet", "--utxoindex", "--enable-unsynced-mining", "--disable-upnp", "--nodnsseed",
              "--appdir", "--rpclisten", "--rpclisten-borsh", "--listen", "--addpeer", "--ram-scale", "--async-threads")
MINER_FLAGS = ("--node-url", "--payout-address", "--threads", "--target-bps", "--stats-host",
               "--stats-port", "--extra-data", "--mining-mode")


class PilotError(RuntimeError):
    pass


def read_json(path):
    def pairs(items):
        result = {}
        for key, value in items:
            if key in result:
                raise PilotError(f"duplicate JSON key: {key}")
            result[key] = value
        return result
    def bad_number(value):
        raise PilotError(f"non-finite JSON number: {value}")
    return json.loads(Path(path).read_text(), object_pairs_hook=pairs, parse_constant=bad_number)


def write_json(path, value):
    with tempfile.NamedTemporaryFile(mode="w", dir=path.parent, delete=False) as stream:
        temporary = Path(stream.name)
        try:
            json.dump(value, stream, indent=2, allow_nan=False)
            stream.write("\n")
            stream.flush()
            os.fsync(stream.fileno())
            os.replace(temporary, path)
        finally:
            temporary.unlink(missing_ok=True)


def fingerprint(pid):
    """Read a stable Linux process identity, including interpreter argv for scripts."""
    directory = Path(f"/proc/{pid}")
    try:
        stat = (directory / "stat").read_text().rsplit(")", 1)[1].split()
        if stat[0] == "Z":
            return None
        result = dict(birth=stat[19], boot_id=Path("/proc/sys/kernel/random/boot_id").read_text().strip(),
                      exe=os.readlink(directory / "exe"),
                      argv=[os.fsdecode(s) for s in (directory / "cmdline").read_bytes().split(b"\0") if s])
        after = (directory / "stat").read_text().rsplit(")", 1)[1].split()
        return result if after[19] == result["birth"] and after[0] != "Z" else None
    except (FileNotFoundError, ProcessLookupError):
        return None


def file_hash(path):
    digest = hashlib.sha256()
    with Path(path).open("rb") as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def http_json(url):
    try:
        try:
            response = urllib.request.urlopen(url, timeout=2)
        except urllib.error.HTTPError as error:
            response = error  # Preserve /ready's useful 503 JSON.
        with response:
            body = json.loads(response.read(256 * 1024))
            if not isinstance(body, dict):
                raise ValueError("expected a JSON object")
            return {"http_status": response.code, "body": body}
    except (OSError, ValueError) as error:
        return {"error": str(error)}


class Pilot:
    def __init__(self, home, config=None, rpc=None):
        self.home = Path(home).expanduser().resolve()
        if self.home == Path("/"):
            raise PilotError("use a dedicated pilot directory, not /")
        self.config = config if config is not None else {}
        self.rpc = rpc  # Python-only test seam; there is no configurable shell/RPC hook.
        self.run = self.home / "run"
        self.logs = self.home / "logs"
        self._lock_depth = 0
        self.children = {}
        self.identity = None
        self.instance = None

    @contextmanager
    def locked(self):
        if self._lock_depth:
            yield
            return
        self.run.mkdir(parents=True, exist_ok=True)
        self.logs.mkdir(parents=True, exist_ok=True)
        with (self.run / "pilot.lock").open("a") as lock:
            fcntl.flock(lock, fcntl.LOCK_EX)
            self._lock_depth = 1
            try:
                self._load_instance()
                yield
            finally:
                self._lock_depth = 0

    def _load_instance(self):
        path = self.home / "pilot-instance.json"
        if path.exists():
            data = read_json(path)
            if (not isinstance(data, dict) or data.get("home") != str(self.home) or data.get("schema") != 1
                    or not isinstance(data.get("instance"), str) or not isinstance(data.get("identity"), dict)):
                raise PilotError("pilot instance belongs to another directory or schema; preserve it")
            self.instance, self.identity = data["instance"], data["identity"]

    def _prepare_instance(self):
        result = subprocess.run([sys.executable, str(ROOT / "testing/fixtures/pq_genesis_reference.py")],
                                capture_output=True, text=True, timeout=10, check=True)
        fixture = json.loads(result.stdout)
        identity = {k: fixture[k] for k in ("profile", "chain_id", "genesis_hash")}
        if self.identity and self.identity != identity:
            raise PilotError("checkout profile differs from this instance; existing data preserved")
        if not self.instance:
            self.instance, self.identity = uuid.uuid4().hex, identity
            write_json(self.home / "pilot-instance.json", dict(schema=1, home=str(self.home),
                       instance=self.instance, identity=self.identity))

    def _configuration(self, count=None, mining=False):
        if not isinstance(self.config, dict):
            raise PilotError("pilot configuration must be one JSON object")
        unknown = set(self.config) - set(DEFAULTS) - {"binary_dir"}
        if unknown:
            raise PilotError(f"unknown configuration keys: {sorted(unknown)}")
        config = {**DEFAULTS, **self.config}
        if not isinstance(config.get("binary_dir"), str) or not Path(config["binary_dir"]).is_absolute():
            raise PilotError("binary_dir must explicitly name an absolute trusted, preverified binary directory")
        for key in ("miner_count", "mining_threads", "node_async_threads", "startup_timeout", "stop_timeout"):
            if type(config[key]) is not int or config[key] < 1:
                raise PilotError(f"{key} must be a positive integer")
        for key in ("target_bps", "node_ram_scale"):
            if type(config[key]) not in (int, float) or not math.isfinite(config[key]) or config[key] <= 0:
                raise PilotError(f"{key} must be finite and positive")
        config["miner_count"] = config["miner_count"] if count is None else count
        if config["miner_count"] not in (2, 3):
            raise PilotError("miner_count must be 2 or 3")
        if not 0.001 <= config["target_bps"] / config["miner_count"] <= 1000:
            raise PilotError("aggregate target_bps / miner_count must be within miner-agent's 0.001..1000 pacing range")
        payouts = config["payout_addresses"]
        if not isinstance(payouts, list) or len(payouts) > 3 or any(not isinstance(p, str) for p in payouts):
            raise PilotError("payout_addresses must contain PQ devnet addresses; no commands or wallet secrets")
        if not __debug__:
            raise PilotError("run without Python -O: the reused address/genesis references contain assertion checks")
        decode = runpy.run_path(str(ROOT / "testing/fixtures/pq_payment_v1.py"))["decode_address"]
        try:
            commitments = [decode(address) for address in payouts]
        except (AssertionError, ValueError) as error:
            raise PilotError("invalid PQ devnet payout address or checksum") from error
        config["payout_addresses"] = [address.lower() for address in payouts]
        if len(commitments) != len(set(commitments)):
            raise PilotError("each miner requires a distinct externally supplied, backup-covered payout address")
        if mining and (len(payouts) < config["miner_count"] or config["mining_threads"] < config["miner_count"]):
            raise PilotError("supply a distinct backed-up payout and at least one mining thread per miner; use start --nodes-only first")
        if mining and math.ceil(config["mining_threads"] / config["miner_count"]) > 255:
            raise PilotError("per-miner thread count exceeds miner-agent's supported range")
        return config

    def _binary(self, config, name, flags):
        binary = Path(config["binary_dir"]) / name
        if not binary.is_file() or not os.access(binary, os.X_OK):
            raise PilotError(f"missing executable: {binary}")
        result = subprocess.run([str(binary), "--help"], capture_output=True, text=True, timeout=10)
        missing = [flag for flag in flags if flag not in result.stdout + result.stderr]
        if result.returncode or missing:
            raise PilotError(f"{binary} does not support the required interface: {missing}; use matching rebuilt binaries")
        return str(binary.resolve())

    def node_command(self, name, binary, config):
        rpc, p2p, borsh = NODES[name]
        directory = self.home / ("node" if name == "node-a" else name)
        return [binary, "--pq-devnet", "--utxoindex", "--enable-unsynced-mining", "--disable-upnp", "--nodnsseed",
                f"--appdir={directory}", f"--rpclisten=127.0.0.1:{rpc}", f"--listen=127.0.0.1:{p2p}",
                f"--rpclisten-borsh=127.0.0.1:{borsh}", f"--ram-scale={config['node_ram_scale']}",
                f"--async-threads={config['node_async_threads']}",
                *(f"--addpeer=127.0.0.1:{ports[1]}" for other, ports in NODES.items() if other != name)]

    def miner_command(self, index, binary, config):
        count = config["miner_count"]
        threads = config["mining_threads"] // count + (index < config["mining_threads"] % count)
        _, node_grpc, stats_port = miner_endpoints(index)
        return [binary, "--mining-mode=solo", f"--node-url=grpc://127.0.0.1:{node_grpc}",
                f"--payout-address={config['payout_addresses'][index]}", f"--threads={threads}",
                f"--target-bps={config['target_bps'] / count}", "--stats-host=127.0.0.1",
                f"--stats-port={stats_port}", f"--extra-data=pilot-{self.instance}-miner-{index + 1}"]

    def _record_path(self, name):
        if name not in (*NODES, *MINERS):
            raise PilotError(f"unknown component: {name}")
        return self.run / f"pilot-{name}.json"

    def _record(self, name):
        path = self._record_path(name)
        if path.is_symlink():
            raise PilotError(f"refusing symlink process record: {path}")
        if not path.exists():
            return None
        record = read_json(path)
        if (not isinstance(record, dict) or record.get("instance") != self.instance or record.get("name") != name
                or type(record.get("pid")) is not int or record["pid"] <= 1):
            raise PilotError(f"invalid instance ownership in {path}; no process will be signalled")
        return record

    def _owns(self, name, record, actual):
        if any(actual[k] != record.get(k) for k in ("boot_id", "birth", "exe", "argv")):
            return False
        # A copied fingerprint of an unrelated process is not instance ownership.
        if name in NODES:
            directory = self.home / ("node" if name == "node-a" else name)
            required = ("--pq-devnet", f"--appdir={directory}")
        else:
            required = (f"--extra-data=pilot-{self.instance}-{name}", "--mining-mode=solo")
        return all(actual["argv"].count(argument) == 1 for argument in required)

    @staticmethod
    def _previous_boot(record):
        previous = record.get("boot_id")
        current = Path("/proc/sys/kernel/random/boot_id").read_text().strip()
        return isinstance(previous, str) and bool(previous) and previous != current

    def _process(self, name):
        try:
            record = self._record(name)
            if not record:
                return {"state": "stopped"}
            if self._previous_boot(record):
                return {"state": "exited", "pid": record["pid"], "reason": "previous host boot"}
            actual = fingerprint(record["pid"])
            if actual is None:
                return {"state": "exited", "pid": record["pid"]}
            if not self._owns(name, record, actual):
                return {"state": "unowned", "pid": record["pid"], "error": "PID identity changed; will not signal"}
            return {"state": "running", "pid": record["pid"], "command": record["command"],
                    "started_at": record.get("started_at"), "binary_sha256": record.get("binary_sha256"),
                    "exe_sha256": record.get("exe_sha256"), "log_path": str(self.logs / f"{name}.log")}
        except (OSError, ValueError, PilotError) as error:
            return {"state": "unowned", "error": str(error)}

    def _spawn(self, name, command, ports, timeout=120):
        state = self._process(name)
        if state["state"] == "running":
            if self._record(name)["command"] != command:
                raise PilotError(f"{name} is running with different settings; stop/restart it explicitly")
            return False
        if state["state"] == "unowned":
            raise PilotError(f"{name}: {state['error']}")
        for port in ports:
            with socket.socket() as listener:
                listener.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
                try:
                    listener.bind(("127.0.0.1", port))
                except OSError as error:
                    raise PilotError(f"{name}: loopback port {port} is occupied") from error
        environment = {k: v for k, v in os.environ.items() if not k.startswith("KASPAD_")}
        with (self.logs / f"{name}.log").open("ab") as log:
            process = subprocess.Popen(command, stdin=subprocess.DEVNULL, stdout=log, stderr=log,
                                       cwd=self.home, env=environment, start_new_session=True)
        self.children[name] = process
        try:
            time.sleep(0.1)
            actual = fingerprint(process.pid)
            if actual is None:
                process.poll()
                raise PilotError(f"{name} exited at startup; inspect {self.logs / (name + '.log')}")
            write_json(self._record_path(name), dict(pid=process.pid, **actual, command=command,
                       instance=self.instance, name=name, started_at=time.time(),
                       binary_sha256=file_hash(command[0]), exe_sha256=file_hash(f"/proc/{process.pid}/exe")))
        except BaseException:
            # A failed PID-record write must not strand an untracked child.
            if process.poll() is None:
                descriptor = os.pidfd_open(process.pid)
                try:
                    signal.pidfd_send_signal(descriptor, signal.SIGTERM)
                    if not select.select([descriptor], [], [], timeout)[0]:
                        raise PilotError(f"{name}: unrecorded child {process.pid} did not stop; inspect its log")
                    process.wait(timeout=1)
                finally:
                    os.close(descriptor)
            raise
        return True

    def _stop_one(self, name, timeout):
        record = self._record(name)
        if not record:
            return
        if self._previous_boot(record):
            self._record_path(name).unlink(missing_ok=True)
            return  # This process cannot survive reboot; never signal a reused PID.
        try:
            descriptor = os.pidfd_open(record["pid"])
        except ProcessLookupError:
            self._record_path(name).unlink(missing_ok=True)
            return
        try:
            actual = fingerprint(record["pid"])
            if actual is not None:
                if not self._owns(name, record, actual):
                    raise PilotError(f"{name}: PID ownership changed; refusing to signal unrelated process")
                try:
                    signal.pidfd_send_signal(descriptor, signal.SIGTERM)
                except ProcessLookupError:
                    pass
                if not select.select([descriptor], [], [], timeout)[0]:
                    raise PilotError(f"{name} did not stop within {timeout}s; data and PID record preserved")
            self._record_path(name).unlink(missing_ok=True)
            if name in self.children:
                self.children[name].wait(timeout=1)
        finally:
            os.close(descriptor)

    def _node_rpc(self, name):
        port = NODES[name][0]
        try:
            commands = dict(server="getServerInfoRequest", info="getInfoRequest",
                            dag="getBlockDagInfoRequest", peers="getConnectedPeerInfoRequest")
            if self.rpc:
                raw = {key: self.rpc(port, method, None)[method.removesuffix("Request") + "Response"]
                       for key, method in commands.items()}
            else:
                result = subprocess.run([sys.executable, str(Path(__file__).with_name("rpc_probe.py")), str(port)],
                                        capture_output=True, text=True, timeout=5, check=True)
                raw = json.loads(result.stdout)
            if any(body.get("error") for body in raw.values()):
                raise PilotError("node returned an RPC error")
            server, info, dag = raw["server"], raw["info"], raw["dag"]
            expected = self.identity or {}
            identity_ok = (server.get("genesisHash") == expected.get("genesis_hash")
                           and server.get("pqChainId") == expected.get("chain_id")
                           and server.get("pqPaymentVersion") == PQ_PAYMENT_CONTRACT_VERSION)
            return dict(identity_ok=identity_ok, chain_id=server.get("pqChainId"), genesis_hash=server.get("genesisHash"),
                        synced=bool(info.get("isSynced")), utxo_index=bool(server.get("hasUtxoIndex")),
                        p2p_id=info.get("p2pId"), peer_ids=sorted({p["id"] for p in raw["peers"].get("infos", [])}),
                        blocks=int(dag.get("blockCount", 0)), virtual_daa=int(dag.get("virtualDaaScore", 0)),
                        tips=dag.get("tipHashes", []), sink=dag.get("sink"), pruning_point=dag.get("pruningPointHash"))
        except subprocess.CalledProcessError as error:
            return {"identity_ok": False, "error": (error.stderr or str(error))[-1200:]}
        except (OSError, ValueError, KeyError, subprocess.SubprocessError, PilotError) as error:
            return {"identity_ok": False, "error": str(error)}

    def _node_views(self):
        with ThreadPoolExecutor(max_workers=3) as executor:
            return dict(zip(NODES, executor.map(self._node_rpc, NODES)))

    def _wait_nodes(self, timeout, synced=False):
        deadline = time.monotonic() + timeout
        while True:
            if any(self._process(n)["state"] != "running" for n in NODES):
                raise PilotError("a node exited or lost process ownership; inspect node logs")
            views = self._node_views()
            identities = {v.get("p2p_id") for v in views.values()}
            if len(identities) == 3 and None not in identities and all(
                    v.get("identity_ok") and v.get("utxo_index")
                    and identities - {v["p2p_id"]} <= set(v["peer_ids"])
                    and (not synced or v["synced"]) for v in views.values()):
                return
            if time.monotonic() >= deadline:
                raise PilotError(f"nodes did not reach {'synced' if synced else 'identity/peer'} readiness: {views}")
            time.sleep(0.25)

    def start(self, nodes_only=False, count=None, miners_only=False):
        with self.locked():
            config = self._configuration(count, mining=not nodes_only)
            self._prepare_instance()
            node_binary = self._binary(config, "kaspad", NODE_FLAGS)
            miner_binary = None if nodes_only else self._binary(config, "miner-agent", MINER_FLAGS)
            desired = MINERS[:config["miner_count"]]
            if not nodes_only and any(self._process(n)["state"] == "running" for n in MINERS if n not in desired):
                raise PilotError("stop miners before reducing the miner count")
            created = []
            try:
                if not miners_only:
                    for name, ports in NODES.items():
                        if self._spawn(name, self.node_command(name, node_binary, config), ports, config["stop_timeout"]):
                            created.append(name)
                self._wait_nodes(config["startup_timeout"])
                if not nodes_only:
                    for index, name in enumerate(desired):
                        if self._spawn(name, self.miner_command(index, miner_binary, config), [miner_endpoints(index)[2]], config["stop_timeout"]):
                            created.append(name)
                    deadline = time.monotonic() + config["startup_timeout"]
                    while True:
                        if any(self._process(n)["state"] != "running" for n in desired):
                            raise PilotError("a miner exited; inspect its log (payout, RPC or stats bind)")
                        observations = {name: http_json(f"http://127.0.0.1:{miner_endpoints(i)[2]}/stats")
                                        for i, name in enumerate(desired)}
                        if all(row.get("http_status") == 200 and
                               (name not in created or row.get("body", {}).get("blocks_found", 0) > 0)
                               for name, row in observations.items()):
                            break
                        if time.monotonic() >= deadline:
                            raise PilotError("miner stats/first successful submissions did not become ready")
                        time.sleep(0.25)
                    self._wait_nodes(config["startup_timeout"], synced=True)
                write_json(self.run / "pilot-config.json", config)
            except BaseException as error:
                failures = []
                for name in reversed(created):
                    try:
                        self._stop_one(name, config["stop_timeout"])
                    except Exception as rollback:
                        failures.append(str(rollback))
                if failures:
                    raise PilotError(f"{error}; rollback incomplete: {failures}") from error
                raise
            return {"started": created, "nodes_only": nodes_only}

    def stop(self, miners_only=False):
        with self.locked():
            timeout = self.config.get("stop_timeout", 120) if isinstance(self.config, dict) else 120
            if type(timeout) is not int or timeout <= 0:
                timeout = 120
            failures = []
            for name in reversed(MINERS):
                try:
                    self._stop_one(name, timeout)
                except (OSError, ValueError, PilotError) as error:
                    failures.append(str(error))
            # Do not tear down nodes while a miner could still be submitting.
            if not miners_only and not failures:
                for name in reversed(NODES):
                    try:
                        self._stop_one(name, timeout)
                    except (OSError, ValueError, PilotError) as error:
                        failures.append(str(error))
            if failures:
                raise PilotError("; ".join(failures))
            return {"stopped": "miners" if miners_only else "nodes and miners", "data_preserved": True}

    def status(self):
        with self.locked():
            nodes = {}
            with ThreadPoolExecutor(max_workers=3) as executor:
                futures = {n: executor.submit(self._node_rpc, n) for n in NODES if self._process(n)["state"] == "running"}
                for name, (rpc, p2p, borsh) in NODES.items():
                    nodes[name] = dict(process=self._process(name), grpc=f"127.0.0.1:{rpc}",
                                       p2p=f"127.0.0.1:{p2p}", wallet=f"ws://127.0.0.1:{borsh}",
                                       ports=dict(grpc=rpc, p2p=p2p, wallet=borsh),
                                       rpc=futures[name].result() if name in futures else {})
            miners = {}
            for index, name in enumerate(MINERS):
                process = self._process(name)
                node, node_grpc, stats_port = miner_endpoints(index)
                stats = http_json(f"http://127.0.0.1:{stats_port}/stats") if process["state"] == "running" else {}
                body = stats.get("body", {})
                miners[name] = dict(process=process, node=node, node_grpc=f"127.0.0.1:{node_grpc}",
                                    stats_endpoint=f"127.0.0.1:{stats_port}", ports=dict(stats=stats_port), stats=dict(
                    accepted_submissions=body.get("blocks_found"), lifetime_hashrate=body.get("hashrate"),
                    hashes_computed=body.get("hashes_computed"), error=stats.get("error")))
            return dict(home=str(self.home), identity=self.identity, nodes=nodes, miners=miners,
                        services=dict(managed_by="Artem's release-bundle runbook", ready=http_json("http://127.0.0.1:8080/ready"),
                                      explorer="http://127.0.0.1:3000", api="http://127.0.0.1:8080", socket="http://127.0.0.1:8081"),
                        note="Miner accepted_submissions are node submit results, not selected-chain rewards. Stop preserves all data.")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--home", type=Path, required=True)
    parser.add_argument("--config", type=Path, help="default: HOME/pilot.json; strict JSON, never shell")
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("start", "restart"):
        commands.add_parser(name).add_argument("--nodes-only", action="store_true")
    commands.add_parser("stop")
    commands.add_parser("status").add_argument("--json", action="store_true")
    logs = commands.add_parser("logs")
    logs.add_argument("component", choices=(*NODES, *MINERS))
    logs.add_argument("--lines", type=int, default=60)
    miner = commands.add_parser("miner").add_subparsers(dest="miner_command", required=True)
    miner.add_parser("start").add_argument("--count", type=int, choices=(2, 3))
    miner.add_parser("stop")
    args = parser.parse_args(argv)
    try:
        if not hasattr(os, "pidfd_open") or not hasattr(signal, "pidfd_send_signal"):
            raise PilotError("Linux with Python pidfd support is required")
        path = args.config or args.home / "pilot.json"
        config_error = None
        try:
            config = read_json(path)
        except (OSError, ValueError, PilotError) as error:
            config, config_error = {}, str(error)
        pilot = Pilot(args.home, config)
        starting = args.command in ("start", "restart") or (args.command == "miner" and args.miner_command == "start")
        if starting and config_error:
            raise PilotError(f"cannot read configuration {path}: {config_error}")
        if args.command == "logs":
            if args.lines < 1:
                raise PilotError("--lines must be positive")
            with (pilot.logs / f"{args.component}.log").open(errors="replace") as log:
                print("".join(deque(log, maxlen=args.lines)), end="")
            return 0
        if args.command == "restart":
            with pilot.locked():
                config = pilot._configuration(mining=not args.nodes_only)
                pilot._prepare_instance()
                pilot._binary(config, "kaspad", NODE_FLAGS)
                if not args.nodes_only:
                    pilot._binary(config, "miner-agent", MINER_FLAGS)
                pilot.stop()
                result = pilot.start(nodes_only=args.nodes_only)
        elif args.command == "start":
            result = pilot.start(nodes_only=args.nodes_only)
        elif args.command == "stop":
            result = pilot.stop()
        elif args.command == "miner":
            result = pilot.stop(miners_only=True) if args.miner_command == "stop" else pilot.start(count=args.count, miners_only=True)
        else:
            result = pilot.status()
            if config_error:
                result["configuration_error"] = config_error
        if args.command == "status" and not args.json:
            for name, row in result["nodes"].items():
                rpc = row["rpc"]
                print(f"{name}: {row['process']['state']} | identity={rpc.get('identity_ok')} synced={rpc.get('synced')} "
                      f"peers={len(rpc.get('peer_ids', []))} DAA={rpc.get('virtual_daa')} | wallet {row['wallet']}")
                if rpc.get("error"):
                    print(f"  {rpc['error']}")
            for name, row in result["miners"].items():
                print(f"{name}: {row['process']['state']} -> {row['node']} | {row['stats']}")
            print(f"Services (existing runbook): {result['services']}")
            print(result["note"])
        else:
            print(json.dumps(result, indent=2, allow_nan=False))
        return 0
    except (OSError, ValueError, KeyError, subprocess.SubprocessError, PilotError) as error:
        print(f"pilot: {error}", file=sys.stderr)
        return 1
    except KeyboardInterrupt:
        print("pilot: interrupted; startup rollback attempted; inspect status", file=sys.stderr)
        return 130


if __name__ == "__main__":
    sys.exit(main())
