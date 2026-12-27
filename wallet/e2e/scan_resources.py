#!/usr/bin/env python3
"""Two fixed, stopped-chain wallet scan measurements inside the existing wallet E2E."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

# Frozen before execution. Regression envelopes for these fixtures, not UX/SLA or D18 hardware qualification.
BUDGET = {"cli_session_ms_max": 120_000, "cli_peak_rss_kib_max": 768 * 1024,
          "grpc_request_ms_max": 10_000, "grpc_response_bytes_max": 8 * 1024 * 1024}


def require(condition, message):
    if not condition:
        raise RuntimeError(message)


def check_budget(resources, query):
    outcome = resources["process_outcome"]
    require(resources["qualification_exit_code"] == resources["driver_exit_code"] == 0
            and not resources["historical_shutdown_cleanup"] and outcome["expectations_complete"]
            and outcome["clean_exit"] and outcome["reaped"] and outcome["exit_status"] == 0,
            "current scan needs completed commands and a clean reaped CLI")
    require(0 < resources["session_elapsed_ms"] <= BUDGET["cli_session_ms_max"], "scan session time budget exceeded")
    require(0 < resources["cli_peak_rss_kib"] <= BUDGET["cli_peak_rss_kib_max"], "whole-CLI RSS budget exceeded")
    require(0 <= query["request_elapsed_ms"] <= BUDGET["grpc_request_ms_max"], "single observer query time budget exceeded")
    require(0 < query["response_protobuf_bytes"] <= BUDGET["grpc_response_bytes_max"], "observer response size budget exceeded")


def main():
    case, container, directory, home, wallet, node_url, target, password, payout, node_pid, node_binary = sys.argv[1:]
    require(case in ("keys", "rewards"), "unknown scan fixture")
    from observe import rpc  # Host observer dependencies are not needed by reader_resources.py inside Docker.
    work = Path(directory)
    if sys.platform.startswith("linux") and node_url.startswith("ws://host.docker.internal:"):
        node_url = node_url.replace("ws://host.docker.internal:", "ws://127.0.0.1:", 1)
    here = Path(__file__).resolve().parent
    source = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=here, text=True).strip()
    tree = subprocess.check_output(["git", "rev-parse", "HEAD^{tree}"], cwd=here, text=True).strip()
    require(source != "2f46444e058528e0c2a5041ac01e2f8fc12334a7", "scan measurement requires the current fixed CLI")
    profile = "pq-devnet-1" if case == "keys" else "pq-testnet-2"
    fixture = next(p for p in json.loads((here.parents[1] / "testing/fixtures/pq_address_profiles_v1.json").read_text())["profiles"]
                   if p["profile"] == profile)
    keys, records, maturity = (2048, 1026, 10) if case == "keys" else (5, 0, 1000)
    if os.environ.get("WALLET_PROFILE") == "pq-testnet-3":
        fixture = json.loads((here.parents[1] / "testing/fixtures/pq_testnet3.json").read_text())
        profile, maturity = "pq-testnet-3", 1000
        require(fixture["profile"] == profile and payout.startswith(fixture["hrp"] + "1"), "wrong qualification payout")
    label = "scan-keys" if case == "keys" else "a3"
    require(Path(home).name == home and Path(wallet).name == wallet, "expected one local wallet directory/name")
    wallet_path = work / home / ".kaspa" / (wallet + ".wallet")
    wallet_digest = lambda: hashlib.sha256(wallet_path.read_bytes()).hexdigest()
    before_wallet = wallet_digest()

    def checked(command, params=None, measurement=None):
        response = rpc(target, command + "Request", params, measurement)[command + "Response"]
        require(not response.get("error"), f"{command} failed")
        return response

    def checkpoint():
        dag = checked("getBlockDagInfo")
        return {"sink": dag["sink"], "daa": int(dag.get("virtualDaaScore", 0)), "tips": sorted(dag["tipHashes"])}

    info = checked("getServerInfo")
    require((info["networkId"], info["pqChainId"], info["genesisHash"]) ==
            (fixture["network_id"], fixture["chain_id"], fixture["genesis_hash"]), "scan node identity mismatch")
    require(info.get("isSynced") and info.get("hasUtxoIndex"), "scan node is not ready")
    def node_memory():
        require(node_pid.isdecimal() and int(node_pid) > 0, "expected the E2E's owned node PID")
        process = Path("/proc") / node_pid
        require((process / "exe").resolve(strict=True) == Path(node_binary).resolve(strict=True), "node PID executable differs")
        start_ticks = int((process / "stat").read_text().rsplit(")", 1)[1].split()[19])
        status = (process / "status").read_text().splitlines()
        sample = {"pid": int(node_pid), "start_ticks": start_ticks}
        for field in ("VmRSS", "VmHWM", "VmSwap"):
            value = next(line.split()[1:] for line in status if line.startswith(field + ":"))
            require(len(value) == 2 and value[1] == "kB", "unexpected Linux memory units")
            sample[field + "_kib"] = int(value[0])
        return sample

    before = checkpoint()
    memory_before_cli = node_memory()
    script = [["network " + fixture["network_id"], "Setting network id"],
              ["connect " + node_url, "Connected to"], ["pq open " + wallet, "opened " + wallet],
              ["pq keys list", f"^capacity keys={keys}/"], ["pq balance", "^balance total="]]
    (work / (label + ".json")).write_text(json.dumps(script))
    with (work / (label + ".out")).open("w") as output, (work / (label + ".stderr")).open("w") as errors:
        try:
            native = os.environ.get("WALLET_CLI_NATIVE") == "1"
            driver = ([sys.executable, str(here / "reader_resources.py")] if native
                      else ["docker", "exec", container, "python3", "/drv/reader_resources.py"])
            root = work if native else Path("/work")
            result = subprocess.run(
                driver + [str(root / "cli/kaspa-cli"), str(root / home), password,
                 str(root / (label + ".json")), str(root / (label + "-resources.json")),
                 str(keys), "current read-only scan session including startup, open/KDF, key listing, TTY and RPC",
                 source, str(records)], env=(dict(os.environ, QASPA_E2E_NATIVE_WORK=str(work)) if native else None),
                stdout=output, stderr=errors, timeout=180)
        except subprocess.TimeoutExpired:
            raise RuntimeError("scan exceeded its 180-second outer bound; the E2E trap owns container cleanup") from None
    if result.returncode:
        print((work / (label + ".out")).read_text(), file=sys.stderr)
        print((work / (label + ".stderr")).read_text(), file=sys.stderr)
        raise RuntimeError("current scan CLI failed; the E2E trap owns container cleanup")
    rows = [json.loads(line) for line in (work / (label + ".out")).read_text().splitlines()]
    require(len(rows) == len(script) and all(row["ok"] for row in rows), "incomplete scan transcript")
    text = "\n".join(row["output"] for row in rows)
    addresses = sorted(set(re.findall(r"(" + re.escape(fixture["hrp"]) + r"[0-9a-z]+) (?:fresh|retired|allocated to \S+)$", text, re.M)))
    count = re.search(r"^capacity keys=(\d+)/\d+ payments=(\d+)/", text, re.M)
    require(count and tuple(map(int, count.groups())) == (keys, records) and len(addresses) == keys, "wrong retained wallet population")
    query = {}
    memory_before_query = node_memory()
    response = checked("getUtxosByAddresses", {"addresses": addresses}, query)
    memory_after_query = node_memory()
    require(memory_before_cli["start_ticks"] == memory_before_query["start_ticks"] == memory_after_query["start_ticks"],
            "owned node was replaced during the scan")
    after = checkpoint()
    require(before == after, "chain changed during the CLI/observer scan comparison")
    entries = response.get("entries", [])
    actual = {}
    mature = immature = payout_rewards = 0
    for entry in entries:
        point, value, address = entry["outpoint"], entry["utxoEntry"], entry["address"]
        outpoint = f"{point['transactionId']}:{int(point.get('index', 0))}"
        require(outpoint not in actual and address in addresses, "duplicate or unrequested observer entry")
        daa = int(value.get("blockDaaScore", 0))
        is_immature = bool(value.get("isCoinbase")) and daa + maturity > before["daa"]
        actual[outpoint] = [int(value["amount"]), daa, address, is_immature]
        mature += not is_immature
        immature += is_immature
        payout_rewards += address == payout and bool(value.get("isCoinbase"))
    cli_rows = re.findall(r"^utxo ([0-9a-f]+):(\d+) (\d+) (\S+) daa=(\d+) ?([^\n]*)$", text, re.M)
    require(not any("reserved" in flags for _, _, _, _, _, flags in cli_rows), "scan fixture has unresolved reservations")
    observed = {f"{tx}:{index}": [int(amount), int(daa), address, "immature" in flags]
                for tx, index, amount, address, daa, flags in cli_rows}
    balance = re.search(r"^balance total=(\d+) spendable=(\d+) utxos=(\d+) destinations=(\d+) virtual_daa=(\d+)", text, re.M)
    require(actual and len(observed) == len(cli_rows) and observed == actual and balance, "CLI/observer complete scan mismatch")
    total, spendable, outputs, destinations, daa = map(int, balance.groups())
    require((total, spendable, outputs, destinations, daa) ==
            (sum(v[0] for v in actual.values()), sum(v[0] for v in actual.values() if not v[3]), len(actual), keys, before["daa"]),
            "CLI scan totals or maturity differ from stopped node")
    require(case != "rewards" or payout_rewards >= 1000 and mature > 0 and immature > 0, "reward-heavy population was not exercised")
    require(wallet_digest() == before_wallet, "read-only scan changed the encrypted wallet")
    resources = json.loads((work / (label + "-resources.json")).read_text())
    receipt = {
        "schema": "qaspa.wallet-scan-resources.v1", "case": case, "source": source, "source_tree": tree, "profile": profile,
        "cli_sha256": hashlib.sha256((work / "cli/kaspa-cli").read_bytes()).hexdigest(),
        "chain_id": fixture["chain_id"], "genesis": fixture["genesis_hash"], "checkpoint": before,
        "retained_keys": keys, "retained_records": records, "utxos": len(actual), "maturity_daa": maturity,
        "mature": mature, "immature": immature,
        "payout_coinbase_utxos": payout_rewards, "unchanged_wallet_sha256": before_wallet,
        "cli_resources": resources, "observer_query": query, "regression_budget": BUDGET,
        "node_memory": {"before_cli": memory_before_cli, "before_observer_query": memory_before_query,
                        "after_observer_query": memory_after_query,
                        "scope": "owned node Linux /proc: instantaneous VmRSS/VmSwap and process-lifetime VmHWM; includes prior mining, not isolated query allocation; no new memory acceptance target"},
        "preparation": (json.loads((work / "scan-keys-preparation.json").read_text()) if case == "keys"
                        else "existing public funding; this replaces the original a3 scan"),
        "scope": "two stopped-chain fixtures; whole CLI child RSS/time includes startup, KDF, listing, TTY and Borsh scan; observer bytes are uncompressed gRPC protobuf, not Borsh wire, isolated allocation, WAN, UX/SLA or D18 hardware qualification",
    }
    # Failed budgets retain measured observations without a success claim.
    receipt["regression_budget_met"] = False
    try:
        check_budget(resources, query)
        receipt["regression_budget_met"] = True
    finally:
        (work / (label + "-scan-receipt.json")).write_text(json.dumps(receipt, indent=2, sort_keys=True) + "\n")
    print(f"WALLET_SCAN_RESOURCE_PASS: case={case} keys={keys} utxos={len(actual)}")


if __name__ == "__main__":
    main()
