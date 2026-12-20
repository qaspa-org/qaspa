"""Real recovery checks must preserve every retained identity and only allowed key-state transitions."""
import copy
import json
from pathlib import Path
import runpy
import unittest
from unittest.mock import patch

API = runpy.run_path(str(Path(__file__).resolve().parents[1] / "key_projection.py"))
CANONICAL, COMPARE, TRANSCRIPT = (API[name] for name in ("canonical", "compare", "transcript"))


class KeyProjectionTest(unittest.TestCase):
    def setUp(self):
        self.before = {
            "keys": [["qaspa-dev1a", "Payout", 0, "allocated to payout"],
                     ["qaspa-dev1b", "Change", 0, "fresh"],
                     ["qaspa-dev1c", "Receive", 0, "retired"]],
            "batches": [[0, "1" * 64]],
        }

    def test_restore_retires_only_fresh_and_keeps_all_allocations(self):
        after = copy.deepcopy(self.before)
        after["keys"][1][3] = "retired"
        COMPARE(self.before, after, restore=True)
        after["keys"].reverse()
        self.assertEqual(CANONICAL(after), CANONICAL({"keys": list(reversed(after["keys"])), "batches": after["batches"]}))
        for index, state in ((0, "fresh"), (0, "retired"), (1, "fresh"), (2, "fresh")):
            changed = copy.deepcopy(after)
            row = next(row for row in changed["keys"] if row[0] == self.before["keys"][index][0])
            row[3] = state
            with self.subTest(index=index, state=state), self.assertRaises(AssertionError):
                COMPARE(self.before, changed, restore=True)

    def test_same_counts_cannot_hide_identity_or_batch_change(self):
        for field, value in ((0, "qaspa-dev1d"), (1, "Receive"), (2, 1)):
            changed = copy.deepcopy(self.before)
            changed["keys"][1][field] = value
            with self.subTest(field=field), self.assertRaises(AssertionError):
                COMPARE(self.before, changed)
        changed = copy.deepcopy(self.before)
        changed["batches"][0][1] = "2" * 64
        with self.assertRaises(AssertionError):
            COMPARE(self.before, changed)
        for field in ("keys", "batches"):
            changed = copy.deepcopy(self.before)
            changed[field].append(changed[field][0])
            with self.subTest(duplicate=field), self.assertRaises(AssertionError):
                CANONICAL(changed)

    def test_only_the_named_fresh_change_allocation_is_allowed(self):
        after = copy.deepcopy(self.before)
        after["keys"][1][3] = "allocated to operation-1"
        COMPARE(self.before, after, allocations=("operation-1",))
        for options in ({}, {"allocations": ("other-operation",)}, {"restore": True}):
            with self.subTest(options=options), self.assertRaises(AssertionError):
                COMPARE(self.before, after, **options)
        with self.assertRaises(AssertionError):
            COMPARE(self.before, self.before, allocations=("operation-1",))

    def test_growth_keeps_old_keys_and_requires_exact_new_batch(self):
        after = copy.deepcopy(self.before)
        after["keys"].append(["qaspa-dev1d", "Change", 1, "fresh"])
        after["batches"].append([1, "2" * 64])
        COMPARE(self.before, after, new_batch=(1, 1))
        with self.assertRaises(AssertionError):
            COMPARE(self.before, after)
        after["keys"][-1][1] = "Receive"
        with self.assertRaises(AssertionError):
            COMPARE(self.before, after, new_batch=(1, 1))

    def test_parser_rejects_missing_duplicate_and_unparsed_key_rows(self):
        output = "batch 0 " + "1" * 64 + ": uncovered\n"
        output += "".join(f"  batch {batch} {role} {address} {state}\n"
                          for address, role, batch, state in self.before["keys"])
        row = {"command": "pq keys list", "ok": True, "output": output}
        with patch.object(Path, "read_text", return_value=json.dumps(row)):
            self.assertEqual(TRANSCRIPT("unused"), CANONICAL(self.before))
        for addition in ("  batch 0 Payout qaspa-dev1a allocated to payout\n", "batch 1 malformed\n"):
            changed = dict(row, output=output + addition)
            with self.subTest(addition=addition), patch.object(Path, "read_text", return_value=json.dumps(changed)):
                with self.assertRaises(AssertionError):
                    TRANSCRIPT("unused")
        for changed in (dict(row, ok=False), dict(row, command="pq balance"), dict(row, output="")):
            with patch.object(Path, "read_text", return_value=json.dumps(changed)), self.assertRaises(AssertionError):
                TRANSCRIPT("unused")


if __name__ == "__main__":
    unittest.main()
