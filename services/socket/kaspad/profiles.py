"""Trusted, locally selected socket identities. RPC returns observations only."""
from typing import NamedTuple


class Profile(NamedTuple):
    network: str
    genesis: str
    chain: str
    admission: int


PROFILES = {
    "pq-devnet-1": Profile("kaspa-devnet",
                           "1975a83480fb493e8dc0af0a3aea4d9855e59c3269910c9faef6db1d08986cf8",
                           "3962d65b2902aa871b0bafee60a579b2e9bc1b2c1736d93ecb46fd72cf494f9d", 2),
    "pq-testnet-2": Profile("kaspa-testnet-2",
                            "b6ef956032fadb5190a0a02d2f22efaf5e6310f9743313656a1b940d409b4db4",
                            "d6c302407cab7919b99e4607e5c624d80362815ae7debfadb2a5cd41126923d7", 2),
    "pq-testnet-3": Profile("kaspa-testnet-3",
                            "af0a478802aa948613d3037749d34f143d0304bd5143fac4be950469de1007c5",
                            "cd2d91a713fa299331623da3b2c29eacc9437796339e91306ea30b189d2bebce", 3),
}


def trusted_profile(network, genesis):
    return next((p for p in PROFILES.values() if p.network == network and p.genesis == genesis), None)
