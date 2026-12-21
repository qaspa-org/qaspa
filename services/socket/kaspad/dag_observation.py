"""Bounded, exact node header projection for the live graph, not an acceptance claim."""
import re

def dag_observation(block, genesis, session):
    try:
        header = block["header"]
        block_hash = block["verboseData"]["hash"]
        parents = header["parents"][0]["parentHashes"] if header.get("parents") else []
        if (not re.fullmatch(r"[a-f0-9]{64}", block_hash)
                or len(parents) > 64 or (not parents and block_hash != genesis)
                or len(set(parents)) != len(parents) or block_hash in parents
                or any(not re.fullmatch(r"[a-f0-9]{64}", parent) for parent in parents)):
            return None
        daa, timestamp = int(header["daaScore"]), int(header["timestamp"])
        if not 0 <= daa < 2**64 or not 0 <= timestamp <= 8640000000000000:
            return None
        return {"genesis": genesis, "session": session, "hash": block_hash,
                "daaScore": str(daa), "timestampMs": str(timestamp), "parents": parents}
    except (KeyError, TypeError, ValueError, IndexError):
        return None
