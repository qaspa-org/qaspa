"""Local authority for service rehearsals. Never infer the selected chain from a running node."""
import json
import os
from pathlib import Path

FIXTURES = Path(__file__).resolve().parents[3] / "testing" / "fixtures"


def expected_profile():
    name = os.environ.get("LIVE_PROFILE", "pq-devnet-1")
    if name == "pq-devnet-1":
        profiles = json.loads((FIXTURES / "pq_address_profiles_v1.json").read_text())["profiles"]
        pilot = next(p for p in profiles if p["profile"] == name)
        return dict(pilot, admission_version=2, maturity=10, witness_bytes=3739, selector="--pq-devnet")
    if name != "pq-testnet-3":
        raise ValueError("unsupported live profile")
    candidate = json.loads((FIXTURES / "pq_testnet3.json").read_text())
    if (candidate["profile"], candidate["selector"], candidate["admission_version"], candidate["suite_byte"]) != (
            name, "--pq-testnet-3", 3, 2):
        raise ValueError("unexpected qualification contract")
    return dict(candidate, maturity=1000, witness_bytes=7226)


if __name__ == "__main__":
    p = expected_profile()
    print(p["genesis_hash"], p["chain_id"], "kaspa-" + p["network_id"], p["hrp"], p["selector"],
          p["admission_version"], p["maturity"])
