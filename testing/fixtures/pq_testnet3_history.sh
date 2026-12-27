#!/usr/bin/env bash
# Private, foreground Linux x86_64 runner. No build, registry, scheduler, upload or automatic retry.
# Required pins from the selected release build: EXPECTED_SOURCE, QASPA_RECOVERY_SOURCE_TREE,
# TEST_BIN and TEST_SHA256 (integration test executable), QASPA_RECOVERY_CLI_BIN and CLI_SHA256.
#   pq_testnet3_history.sh prefix  /absolute/new-calibration-root
#   pq_testnet3_history.sh prepare /absolute/new-history-root
#   pq_testnet3_history.sh full    /absolute/new-history-root
#   pq_testnet3_history.sh full    /absolute/existing-history-root --resume <externally saved sha256>
# Preserve the latest printed checkpoint digest separately. Resume prepare or full only after the old job
# stopped and only before a wallet intent. Keep all files private, including failed attempts and logs.
# Prefix is independent (10k). Prepare seals 1,944,200 blocks. Only full tests receivers and a wallet.
# The native harness has its own 84 h producer and 96 h total budgets. Never change clocks or shorten depth.
set -euo pipefail
umask 077
exec python3 -I -B - "$0" "$@" <<'PY'
import fcntl
import hashlib
import json
import os
from pathlib import Path
import platform
import re
import resource
import stat
import subprocess
import sys
import tempfile
import time

if __name__ == "__main__":
    sys.path.insert(0, str(Path(sys.argv[1]).resolve().parent))
from pq_testnet3_receipt import InvalidEvidence, parse, profile as check_profile, require

PROFILE = "pq-testnet-3"
HEIGHT = 1_944_200
SEGMENT = 2000
CASES = {"prefix": "recovery_prefix_calibration", "prepare": "prepare_native_history",
         "full": "full_depth_archive_ibd_reopen_and_spend"}
HEX = r"[a-f0-9]{64}"


def digest(path):
    require(path.is_file() and not path.is_symlink(), "expected regular input")
    with path.open("rb") as stream:
        sha = hashlib.sha256()
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            sha.update(chunk)
        return sha.hexdigest()


def load(path):
    require(path.is_file() and not path.is_symlink(), "missing or redirected receipt")
    return parse(path.read_bytes())


def save(path, data):
    with path.open("x") as stream:
        json.dump(data, stream, indent=2)
        stream.write("\n")
        stream.flush()
        os.fsync(stream.fileno())


def private(path):
    meta = path.lstat()
    require(stat.S_ISDIR(meta.st_mode) and stat.S_IMODE(meta.st_mode) == 0o700
            and meta.st_uid == os.getuid(), "private owned directory required")


def checkout(repo, source, tree):
    def git(*args):
        return subprocess.check_output(["git", "-C", repo, *args], stderr=subprocess.DEVNULL).decode().strip()
    require(str(repo) == git("rev-parse", "--show-toplevel") and source == git("rev-parse", "HEAD")
            and tree == git("rev-parse", "HEAD^{tree}") and not git("status", "--porcelain", "--untracked-files=all"),
            "wrong or dirty checkout")


def profile(report, anchor):
    check_profile(report, anchor)
    timing = report["timing_and_consensus"]
    require(timing["pruning_depth_blue_score"] == "1080000" and timing["finality_depth_blue_score"] == "432000",
            "wrong pruning or finality depth")


def resumable(history):
    private(history)
    require(not os.path.lexists(history / "wallet-attempt.json"), "wallet intent exists, reconcile original journal")
    for attempt in history.glob("attempt-*"):
        private(attempt)
        require(not any(os.path.lexists(attempt / f) for f in ("restored", "spend.json", "respend.json", "wallet-complete.json")),
                "prior wallet activity requires reconciliation")


def chain(history, pins, anchor, wallet_format):
    manifest = load(history / "manifest.json")
    inputs, prepared = manifest["inputs"], manifest["prepared"]
    require(inputs["schema"] == "qaspa.private-history.v1" and inputs["blocks"] == HEIGHT and inputs["segment"] == SEGMENT
            and all(inputs[k] == v for k, v in pins.items()), "different history inputs")
    profile(inputs["effective_profile"], anchor)
    private(history / "wallet")
    private(history / "wallet/offline")
    require(prepared["wallet_format"] == wallet_format and prepared["profile"] == PROFILE
            and all(prepared[k] == inputs[k] for k in ("source", "source_tree", "cli_sha256",
                                                       "wallet_driver_sha256", "cli_session_sha256"))
            and prepared["initial_backup_sha256"] == digest(history / "wallet/offline/covering.wallet")
            and prepared["original_home_removed_before_reward"] is True and prepared["initial_key_count"] == 5,
            "wallet preparation changed")
    tip, height = digest(history / "manifest.json"), 0
    for path in sorted(history.glob("*.blocks")):
        require(height < HEIGHT, "extra segment")
        height = min(height + SEGMENT, HEIGHT)
        require(path.name == f"{height:010}.blocks" and path.is_file() and not path.is_symlink()
                and 64 < path.stat().st_size <= 32 << 20, "invalid segment")
        with path.open("rb") as stream:
            require(stream.read(64) == tip.encode(), "broken segment chain")
        tip = digest(path)
    return height, tip, manifest


def resume_height(history, resume, pins, anchor, wallet_format):
    resumable(history)
    height, tip, _ = chain(history, pins, anchor, wallet_format)
    require(tip == resume, "wrong external checkpoint")
    return height


def operation(op, outpoint, value):
    require(op["state"] == "submitted" and op["inputs"] == [outpoint] and op["amount"] == 300_000_000
            and 0 < op["fee"] <= 1_000_000 and op["change"] > 0 and op["amount"] + op["fee"] + op["change"] == value
            and all(re.fullmatch(HEX, op[k]) for k in ("txid", "full_hash", "witness_sha256"))
            and all(re.fullmatch(r"qaspa-qual31[0-9a-z]{59}", op[k]) for k in ("recipient", "change_address")),
            "invalid wallet operation")


def joined(receipt, manifest, tip, attempt):
    w, reward, spend = receipt["wallet"], receipt["reward"], receipt["accepted_spend"]
    first, second = w["operation"], receipt["accepted_change_spend"]
    require(w["prepared"] == manifest["prepared"] and all(w[k] is True for k in (
        "restored_into_fresh_home", "old_key_retained_retired", "accepted", "journal_reopened_after_submission",
        "node_full_hash_matches", "node_witness_sha256_matches")), "missing wallet restore or acceptance")
    require(reward["address"] == w["prepared"]["payout"] and reward["credited_after_covering_backup"] is True
            and reward["outpoint"] == w["discovered_outpoint"] and re.fullmatch(HEX + ":0", reward["outpoint"])
            and reward["block_daa_score"] == w["discovered_reward_daa"]
            and reward["amount"] == w["discovered_amount"] == 4_400_000_000, "wrong restored reward")
    require(load(attempt.parent / "wallet-attempt.json") == {
        "attempt": attempt.name, "reward": reward["outpoint"], "history_sha256": tip}, "unrelated wallet intent")
    operation(first, reward["outpoint"], reward["amount"])
    require(spend["transaction_id"] == first["txid"] and spend["full_hash"] == first["full_hash"]
            and spend["source_peer_relay_verified"] is True and spend["source_and_receiver_effects_verified"] is True
            and spend["recipient"] == {"outpoint": first["txid"] + ":0", "address": first["recipient"], "amount": first["amount"]}
            and first["recipient"] == manifest["recipient"]
            and spend["change"] == {"outpoint": first["txid"] + ":1", "address": first["change_address"], "amount": first["change"]},
            "wrong accepted transaction")
    change = second["operation"]
    operation(change, spend["change"]["outpoint"], first["change"])
    require(second["reopened_journal_accepted"] is True and load(attempt / "respend.json")["operation"] == change
            and all(first[k] != change[k] for k in ("id", "txid", "change_address"))
            and all(re.fullmatch(HEX, x[k]) for x in (spend, second) for k in ("selected_sink", "containing_block"))
            and spend["selected_sink"] != second["selected_sink"], "unverified change respend")


def qualify(mode, run, history, old_attempts, replay, pins, anchor, wallet_format):
    markers = {}
    case = f"test pq_recovery_tests::pq_quhash_{CASES[mode]} ..."
    runs = names = summaries = 0
    with (run / "recovery.log").open("rb") as log:
        for line in log:
            text = line.decode().strip()
            if text.startswith("running "):
                require(text == "running 1 test", "wrong selected test count")
                runs += 1
            if text.startswith("test result:"):
                require(re.fullmatch(r"test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; "
                                     r"[0-9]+ filtered out; finished in [0-9]+(?:\.[0-9]+)?s", text), "wrong test result")
                summaries += 1
                continue
            if text.startswith("test "):
                require(text.startswith(case), "wrong test case")
                names += 1
                text = text[len(case):].strip()
            if text.startswith(("PQ_EFFECTIVE_PROFILE ", "PQ_QUHASH_", "QUHASH_HISTORY_PREPARED ",
                                "PQ_RECOVERY_PRUNING PASS:", "PQ_HISTORICAL_PAYLOAD_ARCHIVE_REOPEN PASS:",
                                "PQ_RECOVERY_IBD PASS:", "PQ_RECOVERY_REOPEN PASS:")):
                marker = text.split()[0]
                require(marker not in markers and runs == 1 and not summaries, "misplaced or duplicate marker")
                markers[marker] = text
    require((runs, names, summaries) == (1, 1, 1), "missing or duplicate test/result")
    effective = parse(markers["PQ_EFFECTIVE_PROFILE"].split(" ", 1)[1])
    profile(effective, anchor)
    if mode == "prefix":
        require(re.fullmatch(r"PQ_QUHASH_RECOVERY_CALIBRATION blocks=10000 elapsed_ms=[0-9]+ scope=valid_prefix_only profile=pq-testnet-3",
                             markers["PQ_QUHASH_RECOVERY_CALIBRATION"]), "missing prefix receipt")
        return {"scope": "valid_prefix_only", "blocks": 10000}
    height, tip, manifest = chain(history, pins, anchor, wallet_format)
    require(height == HEIGHT and manifest["inputs"]["effective_profile"] == effective, "incomplete history")
    attempts = set(history.glob("attempt-*")) - old_attempts
    require(len(attempts) == 1, "ambiguous new history attempt")
    attempt = attempts.pop()
    private(attempt)
    archive = load(attempt / "archive-reopened.json")
    require("PQ_RECOVERY_PRUNING" in markers and "PQ_HISTORICAL_PAYLOAD_ARCHIVE_REOPEN" in markers
            and archive["blocks"] == archive["archive_reopened_blocks_verified"] == height
            and archive["first_pruning_point"] != archive["second_pruning_point"] and archive["second_score"] == 864000
            and archive["source"] == manifest["inputs"] and archive["history_sha256"] == tip
            and archive["replayed_blocks"] == replay and archive["historical_payload_hex"] == b"qaspa archive receipt\0\xff\x80".hex(),
            "wrong archive checkpoint")
    native = archive["native_backup"]
    backup = attempt / "archive-a-backup"
    private(backup)
    require(native["archive_a_blocks"] == native["archive_b_blocks"] == native["restored_c_blocks"] == height
            and native["files"] > 0 and native["manifest_sha256"] == digest(backup / "manifest.json")
            and len(load(backup / "manifest.json")) == native["files"]
            and re.fullmatch(HEX, native["state"]["utxo_commitment"]), "native archive restore mismatch")
    result = {"blocks": height, "history_sha256": tip, "replayed_blocks": replay, "attempt": attempt.name,
              "archive_sha256": digest(attempt / "archive-reopened.json")}
    if mode == "prepare":
        resumable(history)
        require(parse(markers["QUHASH_HISTORY_PREPARED"].split(" ", 1)[1]) == archive, "missing preparation receipt")
        return dict(result, scope="native_history_only")
    path = run / "joined-wallet.json"
    receipt = load(path)
    require(receipt == load(attempt / "wallet-complete.json") and receipt["schema"] == "qaspa.quhash-joined-wallet-recovery.v1"
            and receipt["profile"] == PROFILE and receipt["network_id"] == "testnet-3"
            and receipt["source"] == pins["source"] and receipt["source_tree"] == pins["source_tree"]
            and receipt["history_sha256"] == tip and receipt["replayed_blocks"] == replay
            and receipt["chain_id"] == anchor["chain_id"] and receipt["genesis"] == anchor["genesis_hash"],
            "unrelated joined receipt")
    node = receipt["node"]
    require(node["scheme"] == "quhash-combined-v1" and node["pruning_utxoset_stable"] is True
            and node["transitional_ibd"] is False and node["pruning_point"] == archive["second_pruning_point"]
            and node["sink"] == archive["sink"] and node == load(attempt / "second-receiver-reopened.json")["state"]
            and load(attempt / "first-receiver-reopened.json")["state"]["pruning_point"] == archive["first_pruning_point"]
            and load(attempt / "second-interrupted.json")["resumed_first_incomplete_bucket"] >= 4,
            "unverified receiver checkpoint")
    joined(receipt, manifest, tip, attempt)
    archives = receipt["native_archives_after_change"]
    change = receipt["accepted_change_spend"]
    require(archives["sink"] == change["selected_sink"] and archives["change_block"] == change["containing_block"]
            and archives["archive_b"] == archives["restored_c"]
            and re.fullmatch(HEX, archives["archive_b"]["utxo_commitment"]), "archive continuation mismatch")
    require("PQ_RECOVERY_IBD" in markers and "PQ_RECOVERY_REOPEN" in markers
            and markers["PQ_QUHASH_FULL_DEPTH_RECOVERY"].startswith("PQ_QUHASH_FULL_DEPTH_RECOVERY PASS: blocks=1944200 ")
            and markers["PQ_QUHASH_JOINED_WALLET_RECOVERY"].startswith("PQ_QUHASH_JOINED_WALLET_RECOVERY PASS:")
            and parse(markers["PQ_QUHASH_CHANGE_SPEND"].split(" ", 1)[1]) == receipt["accepted_change_spend"],
            "missing full-depth terminal evidence")
    return dict(result, scope="private_full_depth", receipt_sha256=digest(path))


def run_native(argv, env, run, lock):
    # Keep full diagnostics private. Export only the digest the operator must independently retain.
    with (run / "recovery.log").open("xb", buffering=0) as log:
        with subprocess.Popen(argv, cwd=run, env=env, pass_fds=(lock,), stdin=subprocess.DEVNULL,
                              stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as process:
            for line in process.stdout:
                log.write(line)
                match = re.search(rb"QUHASH_CHECKPOINT height=(\d+) sha256=([0-9a-f]{64}) validated=(true|false)\b", line)
                if match:
                    print(match[0].decode(), flush=True)
            return process.wait()


def main(argv):
    require(len(argv) in (3, 5) and argv[1] in CASES, "expected {prefix|prepare|full} /absolute/new-root [--resume SHA256]")
    script, mode, root = Path(argv[0]).resolve(), argv[1], Path(argv[2])
    resume = None
    if len(argv) == 5:
        require(argv[3] == "--resume" and mode != "prefix" and re.fullmatch(HEX, argv[4]), "explicit resume digest required")
        resume = argv[4]
    require(platform.system() == "Linux" and platform.machine() == "x86_64", "native Linux x86_64 required")
    require(not any(k in os.environ for k in ("FAKETIME", "FAKETIME_TIMESTAMP_FILE", "LD_PRELOAD", "QASPA_RECOVERY_RESUME")),
            "clock injection and implicit resume disallowed")
    repo = script.parents[2]
    require(root.is_absolute() and root.resolve() == root and not re.search(r"\s", str(root))
            and repo != root and repo not in root.parents and root not in repo.parents,
            "canonical independent absolute root without whitespace required")
    source, tree = os.environ["EXPECTED_SOURCE"], os.environ["QASPA_RECOVERY_SOURCE_TREE"]
    checkout(repo, source, tree)
    files = {"test_binary_sha256": Path(os.environ["TEST_BIN"]), "cli_sha256": Path(os.environ["QASPA_RECOVERY_CLI_BIN"]),
             "wallet_driver_sha256": script.with_name("pq_recovery_wallet.py"), "cli_session_sha256": repo / "wallet/e2e/cli_session.py",
             "profile_fixture_sha256": script.with_name("pq_testnet3.json")}
    pins = {"source": source, "source_tree": tree, **{k: digest(v) for k, v in files.items()}}
    for key, var in (("test_binary_sha256", "TEST_SHA256"), ("cli_sha256", "CLI_SHA256")):
        path = files[key]
        require(path.is_absolute() and path.resolve() == path and os.access(path, os.X_OK)
                and pins[key] == os.environ[var], "executable path or digest mismatch")
    anchor = load(files["profile_fixture_sha256"])
    require(time.time_ns() // 1_000_000 >= anchor["timestamp_ms"], "wall clock precedes private genesis")
    if not resume:
        require(not os.path.lexists(root), "fresh root required unless resuming")
        root.mkdir(mode=0o700)
    private(root)
    lock = os.open(root, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    history = root / "history"
    if resume:
        resumable(history)
    elif mode != "prefix":
        history.mkdir(mode=0o700)
    old_attempts = set(history.glob("attempt-*"))
    run = Path(tempfile.mkdtemp(prefix=f"{mode}-", dir=root))
    tmp = run / "tmp"
    tmp.mkdir(mode=0o700)
    env = {"HOME": str(run), "PATH": os.environ["PATH"], "TMPDIR": str(tmp), "TMP": str(tmp), "TEMP": str(tmp),
           "LANG": "C.UTF-8", "TZ": "UTC", "PYTHONDONTWRITEBYTECODE": "1", "PYTHONNOUSERSITE": "1",
           "EXPECTED_SOURCE": source, "QASPA_RECOVERY_SOURCE_TREE": tree,
           "QASPA_RECOVERY_CLI_BIN": str(files["cli_sha256"]), "QASPA_RECOVERY_WALLET_DRIVER": str(files["wallet_driver_sha256"]),
           "QASPA_RECOVERY_CLI_SESSION": str(files["cli_session_sha256"])}
    if mode != "prefix":
        env["QASPA_RECOVERY_HISTORY"] = str(history)
    if mode == "full":
        env["QASPA_RECOVERY_WALLET_RECEIPT"] = str(run / "joined-wallet.json")
    if resume:
        env["QASPA_RECOVERY_RESUME"] = resume
    test = "pq_recovery_tests::pq_quhash_" + CASES[mode]
    command = [str(files["test_binary_sha256"]), test, "--ignored", "--exact", "--nocapture", "--test-threads=1"]
    cli = [env["QASPA_RECOVERY_CLI_BIN"], "--print-pq-wallet-format"]
    started, monotonic = time.time_ns(), time.monotonic_ns()
    save(run / "invocation.json", {"mode": mode, "argv": command, "cli_argv": cli, "operator_argv": argv, "cwd": str(run),
                                  "pins": pins, "resume": resume, "tmpdir": str(tmp), "started_unix_ns": started,
                                  "platform": platform.platform(), "clock": time.get_clock_info("time").implementation,
                                  "available_bytes": os.statvfs(run).f_bavail * os.statvfs(run).f_frsize})
    summary = {"status": "FAILED", "mode": mode, "stage": "wallet-format"}
    try:
        with (run / "wallet-format.log").open("xb") as log, (run / "wallet-stderr.log").open("xb") as errors:
            subprocess.run(cli, cwd=run, env=env, stdout=log, stderr=errors, check=True, timeout=30)
        wallet_format = load(run / "wallet-format.log")
        require(wallet_format["schema"] == "qaspa.pq-wallet-format.v2"
                and wallet_format["format"]["write_suite_by_profile"][PROFILE] == 2, "wrong CLI format")
        summary["stage"] = "resume"
        replay = resume_height(history, resume, pins, anchor, wallet_format) if resume else 0
        summary["stage"] = "native"
        summary["exit_code"] = run_native(command, env, run, lock)
        require(summary["exit_code"] == 0, "native test failed")
        summary["stage"] = "evidence"
        summary.update(qualify(mode, run, history, old_attempts, replay, pins, anchor, wallet_format))
        summary["stage"] = "postflight"
    finally:
        summary.update(finished_unix_ns=time.time_ns(), elapsed_ns=time.monotonic_ns() - monotonic,
                       max_child_rss_kib=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss)
        try:
            checkout(repo, source, tree)
            require(all(digest(path) == pins[k] for k, path in files.items()), "tool changed")
            require(summary["finished_unix_ns"] >= started, "clock moved backwards")
            if summary["stage"] == "postflight":
                summary.update(status="PASS", stage="complete")
        finally:
            save(run / "summary.json", summary)
            with (run / "SHA256SUMS").open("x") as sums:
                for name in ("invocation.json", "summary.json", "wallet-format.log", "wallet-stderr.log", "recovery.log", "joined-wallet.json"):
                    if (run / name).is_file():
                        sums.write(f"{digest(run / name)}  {name}\n")
    print("Q6 PASS scope=" + summary["scope"] + " summary_sha256=" + digest(run / "summary.json"))


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except (Exception, KeyboardInterrupt) as error:
        reason = str(error) if isinstance(error, InvalidEvidence) else type(error).__name__
        raise SystemExit("Q6 stopped: " + reason + ". Retain private diagnostics and reconcile any wallet intent.") from None
PY
