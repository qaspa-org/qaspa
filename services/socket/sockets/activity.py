"""Safe real-time facts from complete node transaction payloads."""
import re

_UINT64_MAX = 2**64 - 1
_COINBASE = "01" + "00" * 19

def node_activity(transaction):
    subnet = transaction.get("subnetworkId")
    if isinstance(subnet, str) and re.fullmatch(r"[0-9a-fA-F]{40}", subnet):
        kind = "mining_reward" if subnet.lower() == _COINBASE else "transaction"
    else:
        kind = "unknown"
    outputs = transaction.get("outputs")
    total = None
    if isinstance(outputs, list):
        try:
            amounts = [o["amount"] for o in outputs]
            if all(not isinstance(v, bool) and re.fullmatch(r"[0-9]+", str(v)) and int(v) <= _UINT64_MAX for v in amounts):
                amount = sum(int(v) for v in amounts)
                if amount <= _UINT64_MAX:
                    total = str(amount)
        except (KeyError, TypeError, ValueError):
            pass
    return {"kind": kind, "outputTotalSompi": total}
