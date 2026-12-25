#!/usr/bin/env python3
"""Real Linux x86_64 pilot smoke; every wallet/password is PUBLIC DISPOSABLE TEST DATA.

Uses a new, explicitly supplied empty work directory. Nothing is deleted. Evidence
contains JSON, command transcripts and node/miner logs, never wallet files/backups.
This qualifies launch/reopen and software mining, not H4 payments or full pruning.
"""
import argparse
import asyncio
import hashlib
import importlib.util
import json
import math
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import time
from pilot import PQ_PAYMENT_CONTRACT_VERSION

ROOT = Path(__file__).resolve().parents[2]
PASSWORD = "qaspa-pilot-smoke-PUBLIC-DISPOSABLE-password"


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


class Smoke:
    def __init__(self, args):
        self.args = args
        self.work = args.work_dir.resolve()
        require(not self.work.exists() or (self.work.is_dir() and not any(self.work.iterdir())),
                "--work-dir must be a new or empty disposable directory; existing data will not be touched")
        self.evidence = (args.evidence_dir or self.work / "evidence").resolve()
        require(self.evidence != self.work and self.evidence not in self.work.parents
                and not any(self.evidence.is_relative_to(self.work / name) for name in ("wallets", "offline", "pilot")),
                "--evidence-dir must not include or overlap wallet, backup or node directories")
        require(not self.evidence.exists() or not any(self.evidence.glob("smoke*")), "refusing to overwrite smoke evidence")
        self.work.mkdir(parents=True, exist_ok=True)
        self.evidence.mkdir(parents=True, exist_ok=True)
        self.home, self.config_path = self.work / "pilot", self.work / "pilot.json"
        self.sequence, self.observer = 0, None
        self.receipt = dict(result="RUNNING", public_disposable_test_data=True, commands=[],
                            scope="three-node software mining, covered payouts, convergence and persisted reopen")
        self.rpc_errors = []
        self.rpc_runner = asyncio.Runner()
        self.rpc_runner.get_loop().set_exception_handler(self.rpc_exception)

    def rpc_exception(self, loop, context):
        loop.default_exception_handler(context)
        self.rpc_errors.append(str(context.get("exception") or context["message"]))

    def run(self, command, label, cwd=None):
        self.sequence += 1
        log = self.evidence / f"smoke-{self.sequence:03d}-{label}.log"
        self.receipt["commands"].append(dict(label=label, log=log.name))
        with log.open("x") as output:
            result = subprocess.run([str(a) for a in command], cwd=cwd or ROOT, stdout=output,
                                    stderr=subprocess.STDOUT, timeout=self.args.timeout * 4)
        require(result.returncode == 0, f"{label} exited {result.returncode}; see {log}")
        return log.read_text()

    def pilot(self, *command):
        return json.loads(self.run([sys.executable, ROOT / "testnet/pilot/pilot.py", "--home", self.home,
                                   "--config", self.config_path, *command], "pilot-" + command[0]))

    def session(self, directory, label, steps):
        script = directory / f"{label}.json"
        script.write_text(json.dumps([["network devnet", "Setting network id"], *steps]))
        text = self.run([sys.executable, ROOT / "wallet/e2e/cli_session.py", self.args.binary_dir / "kaspa-cli",
                         directory / "profile", PASSWORD, script], label, cwd=directory)
        rows = [json.loads(line) for line in text.splitlines() if line.strip()]
        require(rows and all(r["ok"] for r in rows), f"failed wallet CLI expectations: {label}")
        return "\n".join(r["output"] for r in rows)

    def wallets(self):
        offline = self.work / "offline"
        offline.mkdir()
        wallets = []
        for number in range(1, 4):
            name = f"miner-{number}"
            directory = self.work / "wallets" / name
            directory.mkdir(parents=True)
            text = self.session(directory, f"{name}-create", [
                [f"pq create {name}", "created wallet"], ["pq keys generate 4 4 1", "batch 0 generated"],
                ["pq backup export export.wallet", "sha256 [0-9a-f]{64}"]])
            sha = re.search(r"sha256 ([0-9a-f]{64})", text).group(1)
            backup = offline / f"{name}.wallet"
            shutil.copy2(directory / "export.wallet", backup)
            require(digest(backup) == sha, "copied backup digest differs from the actual CLI export")
            text = self.session(directory, f"{name}-cover", [
                [f"pq open {name}", f"opened {name}"],
                [f"pq backup verify 0 ../../offline/{name}.wallet", "restores exactly"],
                [f"pq backup custody 0 {sha} public disposable CI backup outside the working profile", "batch 0 covered"],
                ["pq payout", r"^qaspa-dev1[0-9a-z]+$"], ["pq keys list", "allocated to payout"]])
            address = re.search(r"^(qaspa-dev1[0-9a-z]+)$", text, re.M).group(1)
            wallets.append(dict(wallet=name, payout=address, backup_sha256=sha,
                                batch_digest=re.search(r"batch 0 ([0-9a-f]{64}): covered", text).group(1)))
        require(len({w["payout"] for w in wallets}) == 3, "miners must have three independently generated payouts")
        self.receipt["wallets"] = wallets
        return [w["payout"] for w in wallets]

    async def rpc(self, endpoint, command, params=None):
        response = await asyncio.wait_for(self.observer.request(endpoint, command, params), 5)
        body = response[command.removesuffix("Request") + "Response"]
        require(not body.get("error"), f"node RPC {command} failed: {body.get('error')}")
        return body

    def views(self, status):
        async def read(item):
            name, node = item
            require(node["process"]["state"] == "running", f"{name} is not running")
            identity = await self.rpc(node["grpc"], "getServerInfoRequest")
            require(identity.get("genesisHash") == self.expected["genesis_hash"]
                    and identity.get("pqChainId") == self.expected["chain_id"]
                    and identity.get("pqPaymentVersion") == PQ_PAYMENT_CONTRACT_VERSION,
                    f"{name} returned the wrong identity or admission contract")
            dag = await self.rpc(node["grpc"], "getBlockDagInfoRequest")
            entries = (await self.rpc(node["grpc"], "getUtxosByAddressesRequest", {"addresses": self.payouts})).get("entries", [])
            utxos = {f"{e['outpoint']['transactionId']}:{e['outpoint'].get('index', 0)}": dict(
                address=e["address"], amount=int(e["utxoEntry"]["amount"]),
                daa=int(e["utxoEntry"].get("blockDaaScore", 0)), coinbase=bool(e["utxoEntry"].get("isCoinbase"))) for e in entries}
            return name, dict(daa=int(dag.get("virtualDaaScore", 0)), blocks=int(dag.get("blockCount", 0)),
                              tips=sorted(dag.get("tipHashes", [])), utxos=utxos)
        async def snapshot():
            tasks = [asyncio.create_task(read(item)) for item in status["nodes"].items()]
            try:
                return dict(await asyncio.gather(*tasks))
            finally:
                for task in tasks:
                    if not task.done():
                        task.cancel()
                await asyncio.gather(*tasks, return_exceptions=True)
        views = self.rpc_runner.run(snapshot())
        require(not self.rpc_errors, f"RPC event loop failed: {self.rpc_errors}")
        return views

    def wait(self, check, label):
        deadline, error = time.monotonic() + self.args.timeout, "condition not satisfied"
        while time.monotonic() < deadline:
            try:
                result = check()
                if result:
                    return result
            except (OSError, ValueError, RuntimeError) as failure:
                error = str(failure)
            time.sleep(0.5)
        raise RuntimeError(f"{label} timed out after {self.args.timeout}s: {error}")

    def progress(self, count):
        before = self.pilot("status", "--json")
        first, started = self.views(before), time.monotonic()
        time.sleep(self.args.sampling_seconds)
        def advanced():
            status = self.pilot("status", "--json")
            views = self.views(status)
            for number in range(1, count + 1):
                name = f"miner-{number}"
                old, new = before["miners"][name], status["miners"][name]
                if (new["process"].get("pid") != old["process"].get("pid")
                        or new["process"]["state"] != "running"
                        or int(new["stats"].get("accepted_submissions") or 0)
                        <= int(old["stats"].get("accepted_submissions") or 0)):
                    return None
            if not all(v["daa"] > first[n]["daa"] and all(any(
                    u["address"] == payout and u["coinbase"] and u["amount"] > 0 and u["daa"] + 10 <= v["daa"]
                    for u in v["utxos"].values()) for payout in self.payouts[:count]) for n, v in views.items()):
                return None
            return dict(status=status, views=views)
        after = self.wait(advanced, f"{count} miners: separate successful submits, DAG progress and matured rewards")
        self.receipt[f"miners_{count}"] = dict(before=before, first=first, after=after,
                                               measured_seconds=time.monotonic() - started)

    def converged(self):
        views = self.views(self.pilot("status", "--json"))
        return views if len(views) == 3 and all(v == next(iter(views.values())) for v in views.values()) else None

    def exercise(self):
        require(platform.system() == "Linux" and platform.machine() in ("x86_64", "amd64"), "native Linux x86_64 is required")
        self.receipt["source_commit"] = self.run(["git", "rev-parse", "HEAD"], "source").strip()
        sources = ("testnet/pilot/pilot.py", "testnet/pilot/rpc_probe.py", "testnet/pilot/smoke.py",
                   "testnet/miner_agent/src/config.rs", "testnet/miner_agent/src/main.rs", "testnet/miner_agent/src/miner.rs",
                   "wallet/e2e/cli_session.py", "wallet/e2e/observe.py", "testing/fixtures/pq_genesis_reference.py",
                   "consensus/core/src/config/genesis.rs", "consensus/core/src/config/params.rs", "Cargo.toml", "Cargo.lock")
        self.receipt["git_tracked_status"] = self.run(["git", "status", "--porcelain", "--untracked-files=no"], "source-status").strip()
        untracked = self.run(["git", "ls-files", "--others", "--exclude-standard", "--", *sources], "source-untracked").splitlines()
        self.receipt["untracked_source_files"] = untracked
        self.receipt["source_dirty"] = bool(self.receipt["git_tracked_status"] or untracked)
        self.receipt["source_files_sha256"] = {name: digest(ROOT / name) for name in sources}
        help_text = self.run([self.args.binary_dir / "miner-agent", "--help"], "miner-interface")
        require("--stats-host" in help_text, "miner-agent lacks --stats-host; rebuild matching binaries before running this smoke")
        self.receipt["binaries"] = {name: digest(self.args.binary_dir / name) for name in ("kaspad", "miner-agent", "kaspa-cli")}
        self.expected = json.loads(self.run([sys.executable, ROOT / "testing/fixtures/pq_genesis_reference.py"], "identity"))
        spec = importlib.util.spec_from_file_location("smoke_wallet_observer", ROOT / "wallet/e2e/observe.py")
        self.observer = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(self.observer)
        self.payouts = self.wallets()
        config = dict(binary_dir=str(self.args.binary_dir), payout_addresses=self.payouts, miner_count=2,
                      mining_threads=2, target_bps=10, node_ram_scale=0.2, node_async_threads=2,
                      startup_timeout=self.args.timeout, stop_timeout=self.args.timeout)
        self.config_path.write_text(json.dumps(config))
        self.pilot("start")
        self.progress(2)
        self.pilot("miner", "stop")
        checkpoint = self.wait(self.converged, "three-node quiescent checkpoint")
        self.receipt["checkpoint"] = checkpoint
        self.pilot("stop")
        markers = sorted(self.home.rglob("pq-profile"))
        require(len(markers) == 3, "expected one persisted PQ identity marker per node")
        for marker in markers:
            (marker.parent / "pilot-smoke-retained").write_text("disposable smoke restart probe\n")
        retained = {p: (digest(p), p.stat().st_mtime_ns) for m in markers for p in (m, m.parent / "pilot-smoke-retained")}
        self.receipt["stopped_files"] = {str(p.relative_to(self.home)): dict(bytes=p.stat().st_size, sha256=digest(p))
            for name in ("node", "node-b", "node-c") for p in sorted((self.home / name).rglob("*")) if p.is_file()}
        self.pilot("restart", "--nodes-only")
        reopened = self.wait(self.converged, "reopened three-node checkpoint")
        require(all(reopened[n]["daa"] >= v["daa"] and reopened[n]["utxos"] == v["utxos"]
                    for n, v in checkpoint.items()), "reopen lost previously accepted reward UTXOs or regressed DAA")
        require(all(p.is_file() and (digest(p), p.stat().st_mtime_ns) == expected for p, expected in retained.items()),
                "reopen replaced an identity marker or removed/rewrote retained data")
        self.receipt["reopened"] = reopened
        config.update(miner_count=3, mining_threads=3)
        self.config_path.write_text(json.dumps(config))
        self.pilot("miner", "start", "--count", "3")
        self.progress(3)

    def finish(self):
        self.rpc_runner.close()
        if self.rpc_errors:
            self.receipt.update(result="FAIL", rpc_errors=self.rpc_errors)
        try:
            if (self.home / "pilot-instance.json").exists():
                self.pilot("stop")
        except Exception as error:
            self.receipt.update(result="FAIL", cleanup_error=str(error))
        logs = self.evidence / "smoke-process-logs"
        logs.mkdir(exist_ok=True)
        for path in (self.home / "logs").glob("*.log"):
            shutil.copy2(path, logs / path.name)
        (self.evidence / "smoke.json").write_text(json.dumps(self.receipt, indent=2, sort_keys=True, allow_nan=False) + "\n")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary-dir", type=Path, required=True)
    parser.add_argument("--work-dir", type=Path, required=True)
    parser.add_argument("--evidence-dir", type=Path)
    parser.add_argument("--sampling-seconds", type=float, default=5)
    parser.add_argument("--timeout", type=int, default=180)
    args = parser.parse_args()
    require(args.binary_dir.is_absolute(), "--binary-dir must be absolute")
    require(args.timeout > 0 and math.isfinite(args.sampling_seconds) and args.sampling_seconds > 0, "timeouts must be positive and finite")
    smoke = Smoke(args)
    try:
        smoke.exercise()
        smoke.receipt["result"] = "PASS"
    except Exception as error:
        smoke.receipt.update(result="FAIL", error=str(error))
        print(f"pilot smoke: {error}", file=sys.stderr)
    finally:
        smoke.finish()
    print(f"PILOT_SMOKE_{smoke.receipt['result']}: {smoke.evidence / 'smoke.json'}")
    return 0 if smoke.receipt["result"] == "PASS" else 1


if __name__ == "__main__":
    sys.exit(main())
