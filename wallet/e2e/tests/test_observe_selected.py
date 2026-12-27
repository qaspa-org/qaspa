"""The selected-chain observer must not silently qualify a truncated prefix."""
from pathlib import Path
import runpy
import unittest
from unittest.mock import patch

API = runpy.run_path(str(Path(__file__).resolve().parents[1] / "observe.py"))
selected = API["selected_acceptance"]


def page(*pairs, removed=()):
    return {"getVirtualChainFromBlockResponse": {
        "addedChainBlockHashes": [block for block, _ in pairs],
        "acceptedTransactionIds": [
            {"acceptingBlockHash": block, "acceptedTransactionIds": txids} for block, txids in pairs
        ],
        "removedChainBlockHashes": list(removed),
    }}


class SelectedAcceptance(unittest.TestCase):
    def observe(self, pages, sink="b3"):
        with patch.dict(selected.__globals__, {"rpc": lambda *_: next(pages)}):
            return selected("unused", "g", ["p1", "p2"])

    def test_payment_after_first_page_and_no_claim_beyond_snapshot(self):
        pages = iter([{"getBlockDagInfoResponse": {"sink": "b3"}},
                      page(("b1", ["p1"]), ("b2", [])),
                      page(("b3", ["p2"]), ("b4", ["outside"]))])
        self.assertEqual(self.observe(pages), {"sink": "b3", "accepted": ["p1", "p2"]})

    def test_context_tracks_actual_acceptor_and_refuses_repeated_acceptance(self):
        for repeated in (False, True):
            pages = iter([{"getBlockDagInfoResponse": {"sink": "b3"}},
                          page(("b1", ["p1"]), ("b2", ["p1"] if repeated else []), ("b3", ["p2"]))])
            with patch.dict(selected.__globals__, {"rpc": lambda *_: next(pages)}):
                if repeated:
                    with self.assertRaises(RuntimeError):
                        selected("unused", "g", ["p1", "p2"], with_context=True)
                else:
                    result = selected("unused", "g", ["p1", "p2"], with_context=True)
                    self.assertEqual(result["accepting_blocks"], {"p1": "b1", "p2": "b3"})

    def test_incomplete_or_moving_chain_is_not_success(self):
        for next_page in (page(), page(("b1", ["p2"])), page(("b3", ["p2"]), removed=["b1"])):
            with self.subTest(next_page=next_page), self.assertRaises(RuntimeError):
                self.observe(iter([{"getBlockDagInfoResponse": {"sink": "b3"}}, page(("b1", ["p1"])), next_page]))


if __name__ == "__main__":
    unittest.main()
