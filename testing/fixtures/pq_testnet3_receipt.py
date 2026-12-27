#!/usr/bin/env python3
"""Check one combined --exact --ignored --nocapture libtest log.

Emit only validated public identifiers, counts, and measurements into a new
directory. The log digest binds these receipts to runner provenance. A log
alone cannot attest the host, executable, network route, or custody.
"""
import argparse
from collections import defaultdict
import hashlib
import json
import math
from pathlib import Path
import re


TESTS = {
    "payment": "pq_testnet3_payment_maturity_peer_reopen_and_spend",
    "load": "pq_testnet3_sustained_payment_resource_qualification",
}
C = 10**12
N = 36_000
WITNESS = 7_226
SLOT_US = 100_000


class InvalidEvidence(ValueError):
    """Messages passed here contain only reviewer-defined descriptions."""


def require(condition, reason):
    if not condition:
        raise InvalidEvidence(reason)


def number(n, lo=0, hi=2**64 - 1):
    require(type(n) is int and lo <= n <= hi, "integer out of range")
    return n


def usage(n):
    require(type(n) in (int, float) and math.isfinite(n) and n >= 0, "invalid CPU usage")
    return n


def decimal(s):
    require(type(s) is str and re.fullmatch(r"0|[1-9][0-9]{0,19}", s), "invalid decimal")
    return number(int(s))


def digest(s):
    require(type(s) is str and re.fullmatch("[0-9a-f]{64}", s) and s != "0" * 64, "invalid identifier")
    return s


def expect(obj, **fields):
    require(type(obj) is dict, "expected object")
    for key, value in fields.items():
        require(type(obj[key]) is type(value) and obj[key] == value, f"unexpected {key}")


def sequence(items, length):
    require(type(items) is list and len(items) == length, "wrong array length")
    return items


def unique_object(pairs):
    obj = dict(pairs)
    require(len(obj) == len(pairs), "duplicate JSON key")
    return obj


def finite(s):
    n = float(s)
    require(math.isfinite(n), "non-finite number")
    return n


def parse(line):
    obj = json.loads(line, object_pairs_hook=unique_object, parse_constant=finite, parse_float=finite)
    require(type(obj) is dict, "expected JSON object")
    return obj


class Evidence:
    def __init__(self, mode, path):
        self.rows = defaultdict(list)
        self.sha = hashlib.sha256()
        test = f"test pq_payment_tests::{TESTS[mode]} ... "
        runs = names = summaries = 0
        with path.open("rb") as stream:
            for raw in stream:
                self.sha.update(raw)
                line = raw.decode("utf-8").strip()
                if line.startswith("running "):
                    require(line == "running 1 test", "expected one selected test")
                    runs += 1
                if line.startswith("test ") and not line.startswith("test result:"):
                    require(line.startswith(test) or line == test.rstrip(), "unexpected libtest name")
                    names += 1
                    line = line[len(test):]
                if line.startswith("test result:"):
                    require(re.fullmatch(r"test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; "
                                         r"[0-9]+ filtered out; finished in [0-9]+(?:\.[0-9]+)?s", line),
                            "invalid libtest summary")
                    summaries += 1
                if line.startswith(("PQ_TESTNET3_", "PQ_EFFECTIVE_PROFILE", "PQ_SUSTAINED_")):
                    require(runs == 1 and not summaries, "marker outside libtest")
                    tag, _, payload = line.partition(" ")
                    self.rows[tag].append(payload)
        require((runs, names, summaries) == (1, 1, 1), "missing or duplicate test/result")

    def one(self, tag):
        return sequence(self.rows.pop(tag), 1)[0]

    def many(self, tag):
        return [parse(row) for row in self.rows.pop(tag)]


def profile(obj, vector):
    expect(vector, profile="pq-testnet-3", admission_version=3, suite_byte=2)
    expect(obj, schema="qaspa.pq-effective-profile.v1")
    identity = obj["identity"]
    expect(identity, profile_name=vector["profile"], chain_id=digest(vector["chain_id"]),
           network_id=vector["network_id"], p2p_network_name=vector["network_name"],
           address_hrp=vector["hrp"], dns_seeders=[], release_class="local-qualification",
           admission_contract_version=vector["admission_version"])
    expect(identity["genesis"], hash=digest(vector["genesis_hash"]), bits=vector["bits"], nonce="0", daa_score="0",
           version=0, timestamp_ms=str(vector["timestamp_ms"]), spendable_outputs=0,
           hash_merkle_root=vector["hash_merkle_root"], utxo_commitment=vector["utxo_commitment"],
           coinbase_payload_hex=vector["coinbase_payload_hex"])
    expect(obj["timing_and_consensus"], target_time_per_block_ms=100, coinbase_maturity_daa_score="1000",
           effective_bps_at_genesis=10, skip_proof_of_work=False)
    expect(obj["resource_rules"], mass_per_tx_byte=1, mass_per_script_public_key_byte=2, mass_per_sig_op=800,
           transient_byte_to_mass_factor=4, storage_mass_parameter=str(C))
    expect(obj["authorization"], suite=vector["suite_byte"], signature_script_bytes=WITNESS,
           signing_context_utf8="Qaspa/PQPayment/v1", output_commitment_bytes=32, block_version=1,
           script_version=1, ordinary_transaction_version=0, max_payment_inputs=6, max_payment_outputs=2)
    expect(obj["state_commitment"], scheme="quhash-v1", serialized_version=1, digest_bytes=48, root_bytes=32)


def masses(inputs, outputs, payload, fee):
    n, m = len(inputs), len(outputs)
    size = 94 + n * (52 + WITNESS) + m * 50 + payload
    compute = size + n * 800 + m * 68
    credit = sum(C // x for x in inputs) if n <= 2 else n * (C // (sum(inputs) // n))
    storage = max(0, sum(C // x for x in outputs) - credit)
    require(min(outputs) >= 21_984 and sum(inputs) == sum(outputs) + fee, "invalid payment balance")
    require(max(compute, storage) <= fee and max(compute, storage, size * 4) <= 100_000, "resource mismatch")
    return size, compute, storage


def payment(log, report, vector):
    expect(report, schema="qaspa.pq-testnet3-payment-qualification.v1", suite=2, admission_version=3,
           state_commitment="quhash-v1", genesis_timestamp_ms=vector["timestamp_ms"], startup_bits="0x1e1bf647",
           target_interval_ms=100, maturity_daa=1000, reopened_without_peers=True, accepted_occurrences_per_payment=1)
    mining = report["mining"]
    blocks = number(mining["real_mined_blocks"], 1000, 1020)
    require(log.one("PQ_TESTNET3_PAYMENT_E2E") ==
            f"PASS: profile=pq-testnet-3 maturity_daa=1000 payments=4 reopened=true blocks={blocks}", "invalid payment marker")
    elapsed = number(mining["elapsed_ms"], 1, 3_600_000)
    checks = number(mining["observed_nonce_checks"], blocks)
    search = number(mining["observed_pow_search_ms"], 1, elapsed)
    reward = report["reward_and_maturity"]
    amount = decimal(reward["reward_atoms"])
    received = decimal(reward["payment_atoms"])
    require(received == amount // 2 and received > 100_000, "wrong reward split")
    score = number(reward["reward_entry_daa"], 1)
    expect(reward, rejected_at_daa=score + 999, accepted_submission_daa=score + 1000)
    expect(reward["reward_outpoint"], index=0)
    outpoint = digest(reward["reward_outpoint"]["transactionId"])
    block_ids = {digest(reward[k]) for k in ("originating_block", "reward_block")}
    hashes, ids, accepted = set(), {outpoint}, []
    change = amount - received - 100_000
    shapes = [([amount], 2, 17528, 100000), ([change, amount], 2, 10250, 26736),
              ([amount] * 3, 2, 2972, 27536), ([received], 1, 0, 8290)]
    txs = sequence(report["accepted_payments"], 4)
    relays = sequence(log.many("PQ_TESTNET3_RELAY"), 4)
    for tx, relay, (inputs, m, payload, fee) in zip(txs, relays, shapes):
        txid, full = digest(tx["id"]), digest(tx["full_hash"])
        block, accepting = digest(tx["containing_block"]), digest(tx["accepting_block"])
        ids.add(txid)
        hashes.add(full)
        block_ids.update([block, accepting])
        total = sum(inputs)
        outputs = [total - fee] if m == 1 else [total // 2, total - total // 2 - fee]
        size, compute, storage = masses(inputs, outputs, payload, fee)
        expect(tx, inputs=len(inputs), outputs=m, payload_bytes=payload)
        expect(relay, id=txid, full_hash=full, inputs=len(inputs), outputs=m, payload_bytes=payload,
               compute=compute, transient=4 * size, storage=storage, input_atoms=str(total), fee_atoms=str(fee))
        accepted.append(dict(id=txid, full_hash=full, containing_block=block, accepting_block=accepting,
                             input_atoms=inputs, output_atoms=outputs, payload_bytes=payload, fee_atoms=fee,
                             compute=compute, transient=4 * size, storage=storage))
    require(len(ids | hashes | block_ids) == 19, "duplicate payment or block identifier")
    for key, tx in (("payment", accepted[0]), ("post_reopen_payment", accepted[-1])):
        expect(report[key], **{k: tx[k] for k in ("id", "containing_block", "accepting_block")})
    checkpoint = report["final_checkpoint"]
    expect(checkpoint, sink=accepted[-1]["accepting_block"])
    daa = number(checkpoint["daa"], score + 1000)
    count = number(checkpoint["indexed_entries"], 1)
    refusals = {}
    reasons = {
        "fee": "transaction has 8407 fees which is under the required amount of 8408",
        "dust": "transaction output #0: payment of 21983 is dust",
        "payload": "transient (storage) mass of 100004 is larger than max allowed size of 100000",
        "four_one": "transient (storage) mass of 117024 is larger than max allowed size of 100000",
        "four_two": "transient (storage) mass of 117224 is larger than max allowed size of 100000",
        "wrong_suite": "noncanonical payment witness",
    }
    for line in sequence(log.rows.pop("PQ_TESTNET3_REFUSAL"), len(reasons)):
        case, _, rest = line.partition(" id=")
        txid, _, reason = rest.partition(" reason=")
        require(case not in refusals and reason == reasons[case] and txid not in ids, "invalid refusal")
        refusals[case] = digest(txid)
        ids.add(txid)
    workers = {}
    if "pow_threads" in mining or "sync_threshold_ms" in mining:
        expect(mining, sync_threshold_ms=661_000)
        workers = dict(pow_threads=number(mining["pow_threads"], 1, 4), sync_threshold_ms=661_000)
    return dict(payments=accepted, rejected=refusals, reward_id=outpoint, reward_daa=score,
                maturity_daa=1000, reopened=True, final_daa=daa, indexed_entries=count,
                blocks=blocks, elapsed_ms=elapsed, nonce_checks=checks, search_ms=search, **workers)


def observations(log, report):
    rows = sequence(log.many("PQ_TESTNET3_OBSERVATION"), N)
    rows.sort(key=lambda row: number(row["sequence"]))
    txids, hashes, spent = set(), set(), set()
    successors, sizes = {}, {}
    latency, late = [], []
    total = previous_ack = 0
    for i, row in enumerate(rows):
        n = 2 if i % 5 == 4 else 1
        scheduled = i * SLOT_US
        expect(row, sequence=i, scheduled_us=scheduled, witness_bytes=n * WITNESS, detached=False)
        submit = number(row["submitted_us"], scheduled, scheduled + SLOT_US - 1)
        require(previous_ack <= submit, "overlapping producer requests")
        previous_ack = number(row["acknowledged_us"], submit)
        source = number(row["source_accepted_us"], submit)
        peer = number(row["peer_accepted_us"], submit)
        both = max(source, peer)
        expect(row, both_accepted_us=both)
        seen = number(row["first_peer_observation_us"], submit, both)
        txid, full = digest(row["id"]), digest(row["full_hash"])
        txids.add(txid)
        hashes.add(full)
        block, accepted = digest(row["containing_block"]), digest(row["accepting_block"])
        require(block != accepted and successors.setdefault(block, (accepted, source, peer)) == (accepted, source, peer),
                "inconsistent containing/accepting block")
        points = []
        for point in sequence(row["inputs"], n):
            expect(point, index=0)
            coin = digest(point["transactionId"])
            spent.add(coin)
            points.append(dict(transactionId=coin, index=0))
        size = number(row["bincode_bytes"], n * WITNESS + 1)
        require(sizes.setdefault(n, size) == size, "inconsistent serialized transaction length")
        total += size
        latency.append(both - submit)
        late.append(submit - scheduled)
        # Rebuild each object. Never copy unrelated fields from a log.
        rows[i] = dict(sequence=i, id=txid, full_hash=full, inputs=points, scheduled_us=scheduled,
                       submitted_us=submit, acknowledged_us=previous_ack, preparation_us=number(row["preparation_us"]),
                       first_peer_observation_us=seen, source_accepted_us=source, peer_accepted_us=peer,
                       both_accepted_us=both, containing_block=block, accepting_block=accepted,
                       bincode_bytes=size, witness_bytes=n * WITNESS, detached=False)
    require(len(spent) == 43_200 and len(txids | hashes | spent) == 2 * N + 43_200, "duplicate transaction or input")
    require(len({block for block, _, _ in successors.values()}) == len(successors), "duplicate successor")
    require(digest(report["post_reopen_payment"]) not in txids, "reused payment after reopen")
    expect(report["wire"], witness_bytes=312_163_200, bincode_bytes=total)
    arrival = report["arrival"]
    expect(arrival, payments=N, scheduled_period_ms=100, scheduled_window_ms=3_600_000,
           first_submission_ms=rows[0]["submitted_us"] // 1000,
           last_submission_ms=rows[-1]["submitted_us"] // 1000, missed_full_slots=0)
    window = number(arrival["observed_window_ms"], max(3_600_000, previous_ack // 1000))
    elapsed = number(report["mining"]["elapsed_ms"], max(window, max(r["both_accepted_us"] for r in rows) // 1000))
    require(elapsed - window <= number(report["queue"]["complete_drain_ms"]) + 1, "inconsistent drain time")
    rate = arrival["observed_payments_per_second"]
    require(type(rate) is float and N * 1000 / (window + 1) <= rate <= N * 1000 / window, "invalid arrival rate")
    latency.sort()
    late.sort()
    # Rust takes a difference before flooring to milliseconds. Two independently
    # truncated microsecond stamps can overstate that result by up to 1 ms.
    quantiles = {}
    for p, label in ((50, "p50"), (95, "p95"), (99, "p99"), (100, "max")):
        value = number(report["latency"][label + "_ms"])
        micros = latency[(N * p + 99) // 100 - 1]
        require(max(0, micros - 1) // 1000 <= value <= micros // 1000, "latency percentile mismatch")
        quantiles[label + "_ms"] = value
    expect(arrival, lateness_p95_ms=late[N * 95 // 100 - 1] // 1000, lateness_max_ms=late[-1] // 1000)
    return rows, dict(bincode_bytes=total, witness_bytes=312_163_200, latency=quantiles,
                      observed_window_ms=window, mining_elapsed_ms=elapsed, max_lateness_us=late[-1])


def metrics(sample):
    expect(sample["connectionMetrics"], activePeers=1)
    bandwidth = sample["bandwidthMetrics"]
    return dict(mempool=number(sample["consensusMetrics"]["networkMempoolSize"]),
                **{k: number(bandwidth[k]) for k in ("p2pBytesRx", "p2pBytesTx", "grpcBytesRx", "grpcBytesTx")})


def sizes(pairs):
    return [[number(n) for n in sequence(pair, 2)] for pair in sequence(pairs, 2)]


def sampling(log, report):
    samples, storage = [], []
    for row in log.many("PQ_SUSTAINED_SAMPLE"):
        process = row["source"]["processMetrics"]
        sample = dict(elapsed_ms=number(row["elapsed_ms"]), submitted=number(row["submitted"], 0, N),
                      accepted=number(row["accepted"], 0, N), source=metrics(row["source"]),
                      receiver=metrics(row["receiver"]), rss_bytes=number(process["residentSetSize"], 1),
                      disk_read_bytes=number(process["diskIoReadBytes"]), disk_write_bytes=number(process["diskIoWriteBytes"]),
                      cpu_usage_raw=usage(process["cpuUsage"]), swap_bytes=number(row["vm_swap_bytes"]))
        if samples:
            require(sample["elapsed_ms"] > samples[-1]["elapsed_ms"] and
                    all(sample[key] >= samples[-1][key] for key in ("submitted", "accepted")), "unordered samples")
        samples.append(sample)
    require(len(samples) >= 2, "missing timed samples")
    expect(samples[-1], submitted=N, accepted=N)
    number(samples[-1]["elapsed_ms"], 3_600_000)
    for row in log.many("PQ_TESTNET3_LOAD_STORAGE"):
        pruning = []
        for point in sequence(row["pruning"], 2):
            daa, base = number(point["virtual_daa"]), number(point["point_daa"])
            distance = number(point["distance_daa"])
            require(daa - base == distance, "pruning lag mismatch")
            pruning.append(dict(virtual_daa=daa, point_daa=base, distance_daa=distance,
                                pruning_point=digest(point["pruning_point"])))
        available = [number(n) if n is not None else None for n in sequence(row["filesystem_available_kib"], 2)]
        storage.append(dict(elapsed_ms=number(row["elapsed_ms"]), pruning=pruning,
                            filesystem_available_kib=available, appdir=sizes(row["appdir_logical_bytes_and_vanished"])))
    require(len(storage) >= 3, "missing storage samples")
    for index, row in enumerate(storage):
        row["scope"] = "setup" if index == 0 else "live"
        if index >= 2:
            require(storage[index - 1]["elapsed_ms"] < row["elapsed_ms"], "unordered storage samples")
    expect(report["sampling"], process_interval_ms=1000, host_storage_pruning_interval_ms=60_000)
    process = report["process"]
    expect(process, sampled_vm_swap_peak_bytes=0)
    peak = number(process["sampled_rss_peak_bytes"], 1, 12 * 1024**3)
    require(all(row["rss_bytes"] <= peak and row["swap_bytes"] == 0 for row in samples), "invalid process peak")
    cpu_peak = usage(process["sampled_cpu_usage_raw_peak"])
    require(all(row["cpu_usage_raw"] <= cpu_peak for row in samples), "CPU peak mismatch")
    count = number(process["samples"], len(samples))
    missed = number(report["sampling"]["missed_whole_intervals"])
    require(count + missed >= 3600, "missing resource observation intervals")
    return samples, storage, dict(sampled_rss_peak_bytes=peak, sampled_vm_swap_peak_bytes=0,
                                  sample_count=count, missed_intervals=missed, sampled_cpu_usage_raw_peak=cpu_peak)


def load(log, report, effective):
    expect(report, schema="qaspa.pq-testnet3-sustained-workload.v1", reopened=True, reopened_nodes=2,
           public_profile_qualification=False, approved_hardware_qualification=False, durable_wallet_qualification=False)
    require(json.dumps(report["effective_profile"], sort_keys=True) == json.dumps(effective, sort_keys=True),
            "workload profile changed")
    expect(report["topology"], nodes=2, peer_connections_per_node=1, ram_scale_per_node=0.25)
    expect(report["counts"], submitted=N, accepted=N, unexpected_rejections=0,
           inputs_consumed=43_200, one_input_two_outputs=28_800, two_inputs_two_outputs=7_200)
    expect(report["engineering_envelope"], met=True, p95_ms_max=5000, sampled_queue_max=1000,
           drain_ms_max=120_000, aggregate_sampled_rss_bytes_max=12 * 1024**3, process_swap_bytes_max=0)
    queue = report["queue"]
    expect(queue, final_source=0, final_receiver=0)
    peaks = {k: number(queue[k], 0, 1000) for k in ("authorized_unaccepted_peak", "source_sampled_peak", "receiver_sampled_peak")}
    p95 = number(report["latency"]["p95_ms"], 0, 5000)
    drain = number(queue["complete_drain_ms"], 0, 120_000)
    require(log.one("PQ_TESTNET3_SUSTAINED_WORKLOAD") ==
            "PASS: submitted=36000 accepted=36000 inputs=43200 arrivals_s=3600 shape_1in2out=28800 shape_2in2out=7200 "
            f"p95_ms={p95} drain_ms={drain} reopened=true profile=pq-testnet-3 public_hardware_qualification=false",
            "invalid load marker")
    setup = report["setup"]
    clock = "unmodified real-clock templates and ordinary PoW on both validators, excluded from live arrival timing"
    expect(setup, real_clock_funding_blocks=44_202, mature_inputs=43_200, timestamp_mode=clock)
    warm = number(setup["real_clock_warmup_blocks"], 1, 32)
    setup_ms = number(setup["elapsed_ms"], 1)
    begin = parse(log.one("PQ_SUSTAINED_BEGIN"))
    expect(begin, profile="pq-testnet-3", real_clock_funding_blocks=44_202, real_clock_warmup_blocks=warm,
           funding_timestamp_scope=clock,
           mature_inputs=43_200, setup_elapsed_ms=setup_ms, public_profile_qualification=False,
           durable_wallet_qualification=False)
    expect(begin["actual"], nodes=2, os="linux", arch="x86_64", ram_scale_per_node=0.25)
    cpus = number(begin["actual"]["logical_cpus_available"], 1)
    threads, _, host = log.one("PQ_TESTNET3_LOAD_HOST").partition(" ")
    require(threads == f"threads={min(cpus, 4)}" and parse(host), "invalid workload host record")
    milestones = []
    for line in log.rows.pop("PQ_SUSTAINED_FUNDING"):
        m = re.fullmatch(r"blocks=([0-9]+) elapsed_ms=([0-9]+) profile=pq-testnet-3 timestamp_ms=([0-9]+) "
                         r"bits=([0-9]+) nonce_checks=([0-9]+) search_ms=([0-9]+)", line)
        require(m, "invalid funding progress")
        blocks, elapsed, timestamp, bits, attempts, search = map(decimal, m.groups())
        number(elapsed, 1, min(setup_ms, 4 * 3600 * 1000))
        number(search, 1, elapsed)
        number(attempts, blocks)
        genesis = effective["identity"]["genesis"]
        number(timestamp, decimal(genesis["timestamp_ms"]))
        number(bits, 1, 2**32 - 1)
        if blocks < 6000:
            require(bits == genesis["bits"], "initial difficulty changed before DAA sampling")
        step = dict(blocks=blocks, elapsed_ms=elapsed, timestamp_ms=timestamp,
                    bits=bits, nonce_checks=attempts, search_ms=search)
        if milestones:
            require(all(step[k] > milestones[-1][k] for k in ("elapsed_ms", "nonce_checks", "timestamp_ms")),
                    "non-monotone funding progress")
            require(search >= milestones[-1]["search_ms"], "search time regression")
        milestones.append(step)
    require([step["blocks"] for step in milestones] == [100, *range(1000, 44001, 1000), 44202], "incomplete funding")
    ready = re.fullmatch(r"inputs=43200 input_atoms=([0-9]+) ordinary_outputs=72000 witness_bytes=312163200",
                         log.one("PQ_TESTNET3_FUNDING_READY"))
    require(ready, "missing funding preflight")
    funding = decimal(ready[1])
    unit = funding // 43_200
    require(unit * 43_200 == funding and unit > 200_000, "unexpected funding split")
    require(set(report["shapes"]) == {"1", "2"}, "wrong shape set")
    for n in (1, 2):
        half = n * unit // 2
        size, compute, storage = masses([unit] * n, [half, n * unit - half - 100_000], 0, 100_000)
        expect(report["shapes"][str(n)], inputs=n, outputs=2, witness_bytes=WITNESS * n,
               estimated_serialized_bytes=size, compute_mass=compute, transient_mass=4 * size, storage_mass=storage,
               fee_atoms="100000", minimum_relay_fee_atoms=str(compute))
    ledger = report["ledger"]
    initial, final = decimal(ledger["initial_atoms"]), decimal(ledger["final_atoms"])
    subsidy, fees = decimal(ledger["new_subsidy_atoms"]), N * 100_000
    expect(ledger, payment_fee_atoms=str(fees), fees_redistributed_to_miner_atoms=str(fees),
           coinbase_output_atoms=str(subsidy + fees))
    blocks = number(report["mining"]["blocks"], 2)
    require(final == initial + subsidy and initial >= funding, "issuance mismatch")
    expect(ledger, final_utxos=number(ledger["initial_utxos"], 43_200) - 43_200 + 2 * N + blocks)
    rows, timing = observations(log, report)
    samples, storage, process = sampling(log, report)
    for row in samples:
        for source in ("source", "receiver"):
            require(row[source]["mempool"] <= peaks[source + "_sampled_peak"], "queue peak mismatch")
    boundaries = {stage: {side: metrics(report[stage][side]) for side in ("source", "receiver")}
                  for stage in ("metrics_baseline", "metrics_final")}
    saved = {stage: sizes(report["storage"][stage]) for stage in ("empty", "prepared", "drained", "after_service_shutdown")}
    result = dict(submitted=N, accepted=N, one_input_two_outputs=28_800, two_inputs_two_outputs=7_200, inputs=43_200,
                  blocks=blocks, setup_ms=setup_ms, drain_ms=drain, fee_atoms=fees, subsidy_atoms=subsidy,
                  logical_cpus_available=cpus, pow_threads=min(cpus, 4), real_clock_funding=milestones,
                  live_blocks_per_second=blocks * 1000 / timing["mining_elapsed_ms"],
                  maximum_block_cycle_ms=number(report["mining"]["maximum_cycle_ms"], 1),
                  observed_payments_per_second=report["arrival"]["observed_payments_per_second"],
                  initial_atoms=initial, final_atoms=final, process=process, metrics=boundaries, storage=saved,
                  reopened_nodes=2, recovery_id=digest(report["post_reopen_payment"]),
                  recovery_sink=digest(report["recovery_sink"]), pruning_point=digest(report["pruning_point"]),
                  next_root=digest(report["next_template_root"]), workload_sink=digest(report["mining"]["workload_sink"]),
                  approved_hardware_qualification=False, durable_wallet_qualification=False, **peaks, **timing)
    return result, dict(observations=rows, samples=samples, storage=storage)


def validate(mode, path, output):
    log = Evidence(mode, path)
    vector = parse(Path(__file__).with_name("pq_testnet3.json").read_bytes())
    effective = parse(log.one("PQ_EFFECTIVE_PROFILE"))
    profile(effective, vector)
    tag = "PQ_TESTNET3_PAYMENT_REPORT" if mode == "payment" else "PQ_TESTNET3_SUSTAINED_RESOURCE_REPORT"
    report = parse(log.one(tag))
    expect(report, profile=vector["profile"], chain_id=vector["chain_id"], genesis_hash=vector["genesis_hash"])
    if mode == "payment":
        result, tables = payment(log, report, vector), {}
    else:
        result, tables = load(log, report, effective)
    require(not log.rows, "unexpected evidence markers")
    receipt = dict(schema="qaspa.pq-testnet3-receipt.v1", mode=mode, test=TESTS[mode],
                   profile="pq-testnet-3", chain_id=vector["chain_id"], genesis_hash=vector["genesis_hash"],
                   suite=2, admission_version=3, state_commitment="quhash-v1", public_launch=False,
                   log_sha256=log.sha.hexdigest(), measurements=result, tables={})
    output.mkdir(mode=0o700, exist_ok=False)
    for key, rows in tables.items():
        checksum = hashlib.sha256()
        with (output / (key + ".jsonl")).open("xb") as stream:
            for row in rows:
                encoded = (json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n").encode("ascii")
                stream.write(encoded)
                checksum.update(encoded)
        receipt["tables"][key] = dict(rows=len(rows), sha256=checksum.hexdigest())
    with (output / "receipt.json").open("x", encoding="ascii") as stream:
        json.dump(receipt, stream, indent=2, sort_keys=True)
        stream.write("\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=TESTS)
    parser.add_argument("log", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    try:
        validate(args.mode, args.log, args.output)
    except (KeyError, TypeError, OSError, ValueError, ArithmeticError) as error:
        # Never forward raw log fragments, paths or caller-controlled object keys.
        reason = str(error) if isinstance(error, InvalidEvidence) else type(error).__name__
        raise SystemExit(f"PQ_TESTNET3_RECEIPT FAIL {args.mode} ({reason})") from None
    print(f"PQ_TESTNET3_RECEIPT PASS {args.mode}")
