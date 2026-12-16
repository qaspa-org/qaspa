"""The chain profiles a bundle can carry (Core `PqProfile`), with what the release scripts need of each: the kaspad
flag that selects it (kaspad/src/args.rs), the kaspa-cli network id (its NetworkId), the compact PQ address HRP and
the coinbase maturity in DAA score (Core: 1000 on the public profile, 10 on the local ones). Standard library only;
test_profiles.py checks every value against its source."""

DEFAULT = "pq-devnet-1"
PROFILES = {
    "pq-devnet-1": {"node_flag": "--pq-devnet", "network": "devnet", "hrp": "qaspa-dev1", "coinbase_maturity": 10},
    "pq-t32-devnet-1": {"node_flag": "--pq-t32-devnet", "network": "devnet-32", "hrp": "qaspa-t32d1",
                        "coinbase_maturity": 10},
    "pq-testnet-1": {"node_flag": "--pq-testnet", "network": "testnet-1", "hrp": "qaspa-test1",
                     "coinbase_maturity": 1000},
}
NODE_FLAGS = {name: p["node_flag"] for name, p in PROFILES.items()}
