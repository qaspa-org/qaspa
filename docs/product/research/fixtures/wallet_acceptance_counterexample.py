#!/usr/bin/env python3
"""Research-only source-semantic Wallet P1-05 counterexample.

Matches the Boolean acceptance predicate in PaymentKeyInventory::reconcile
reviewed at Qaspa Wallet #37. It is NOT a native Qaspa/Rust/network E2E test.
An external/cloned signer produces conflicting payment B that spends A's input;
node selects B; Wallet A sees all inputs spent but A's txID is not accepted.
"""
from dataclasses import dataclass


@dataclass(frozen=True)
class NodeEvidence:
    any_input_unspent: bool = False
    own_output_present: bool = False
    spent_by_later_operation: bool = False
    in_mempool: bool = False


def current_predicate(restored: bool, evidence: NodeEvidence) -> bool:
    """Exact current source Boolean expression, excluding state gating."""
    return (not evidence.any_input_unspent) and (
        not restored or evidence.own_output_present or evidence.spent_by_later_operation
    )


def exact_accepted_tx(txid: str, selected_accepted_txids: set[str]) -> bool:
    """Independent acceptance oracle for the *specific* signed transaction."""
    return txid in selected_accepted_txids


def run() -> None:
    tx_a = "A: signed payment to recipient"
    tx_b = "B: conflicting spend of the same UTXO"
    selected_accepted_txids = {tx_b}  # node accepts B, not A
    evidence = NodeEvidence(
        any_input_unspent=False,
        own_output_present=False,
        spent_by_later_operation=False,
        in_mempool=False,
    )

    inferred = current_predicate(restored=False, evidence=evidence)
    really_accepted = exact_accepted_tx(tx_a, selected_accepted_txids)
    assert inferred is True
    assert really_accepted is False
    assert not current_predicate(restored=True, evidence=evidence)
    assert current_predicate(restored=False, evidence=NodeEvidence())
    assert current_predicate(restored=False, evidence=NodeEvidence(
        any_input_unspent=False, own_output_present=True,
    ))

    print("PASS: source-semantic counterexample to non-restored acceptance inference")
    print("wallet A inferred Accepted:", inferred)
    print("actual selected-chain acceptance for A:", really_accepted)
    print("no Qaspa Rust or network E2E was executed; review actual callers/coverage")


if __name__ == "__main__":
    run()
