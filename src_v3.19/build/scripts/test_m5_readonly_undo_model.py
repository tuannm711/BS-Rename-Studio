#!/usr/bin/env python3
"""Independent Python reference for memory-only inverse logical rename rehearsal.

Exhaustively checks small permutations and chains. No C# runtime, no disk file
mutation and no claim about physical undo/recovery on Windows.
"""
import unittest
from itertools import permutations
from check_schedule_model import check_mapping
from test_m5_readonly_rehearsal_model import replay, RehearsalError


def invert_steps(mapping, forward_steps):
    """Owner token of each inverse step is the FINAL name of the same file."""
    inverse = []
    for kind, original_owner, target in reversed(forward_steps):
        final_owner = mapping[original_owner]
        if kind == "rename":
            inverse.append(("rename", final_owner, original_owner))
        elif kind == "stage":
            inverse.append(("finalize", final_owner, original_owner))
        elif kind == "finalize":
            inverse.append(("stage", final_owner, None))
        else:
            raise RehearsalError("unexpected forward operation")
    return inverse


def forward_and_undo(mapping, *, windows_casefold=False):
    if len(set(mapping.values())) != len(mapping):
        raise RehearsalError("duplicate final occupants")
    forward_steps = check_mapping(mapping) if not windows_casefold else [
        ("stage", "Report.txt", None),
        ("finalize", "Report.txt", "report.txt")
    ]
    replay(mapping, forward_steps, windows_casefold=windows_casefold)
    inverse_mapping = {final: initial for initial, final in mapping.items()}
    if len(inverse_mapping) != len(mapping):
        raise RehearsalError("duplicate final occupants")
    inverse_steps = invert_steps(mapping, forward_steps)
    replay(inverse_mapping, inverse_steps, windows_casefold=windows_casefold)
    return forward_steps, inverse_steps


class UndoReferenceTests(unittest.TestCase):
    def test_all_permutations_up_to_six_files_round_trip(self):
        total = 0
        for count in range(1, 7):
            names = [f"f{i}" for i in range(count)]
            for perm in permutations(names):
                mapping = dict(zip(names, perm))
                forward_and_undo(mapping)
                total += 1
        self.assertEqual(873, total)

    def test_chains_up_to_12_files_round_trip(self):
        for count in range(1, 13):
            names = [f"f{i}" for i in range(count)]
            mapping = {n: names[i + 1] if i + 1 < count else "free"
                       for i, n in enumerate(names)}
            forward_and_undo(mapping)

    def test_swap_reverse_breaks_cycle_again(self):
        forward, undo = forward_and_undo({"A": "B", "B": "A"})
        self.assertEqual(["stage", "rename", "finalize"], [s[0] for s in forward])
        self.assertEqual(["stage", "rename", "finalize"], [s[0] for s in undo])

    def test_single_case_only_round_trip(self):
        forward, undo = forward_and_undo(
            {"Report.txt": "report.txt"}, windows_casefold=True)
        self.assertEqual(["stage", "finalize"], [s[0] for s in forward])
        self.assertEqual(["stage", "finalize"], [s[0] for s in undo])

    def test_noop_does_not_acquire_a_slot(self):
        forward, undo = forward_and_undo({"A": "C", "B": "B"})
        self.assertEqual(1, len(forward))
        self.assertEqual(1, len(undo))

    def test_corrupted_undo_target_is_rejected(self):
        mapping = {"A": "C"}
        _, steps = forward_and_undo(mapping)
        corrupted = [("rename", "C", "X")]
        with self.assertRaises(RehearsalError):
            replay({"C": "A"}, corrupted)
        self.assertNotEqual(steps, corrupted)

    def test_missing_inverse_finalize_is_rejected(self):
        mapping = {"A": "B", "B": "A"}
        _, steps = forward_and_undo(mapping)
        with self.assertRaises(RehearsalError):
            replay({"B": "A", "A": "B"}, steps[:-1])

    def test_missing_inverse_stage_is_rejected(self):
        mapping = {"A": "B", "B": "A"}
        _, steps = forward_and_undo(mapping)
        with self.assertRaises(RehearsalError):
            replay({"B": "A", "A": "B"}, steps[1:])

    def test_unexpected_step_kind_is_rejected(self):
        with self.assertRaises(RehearsalError):
            invert_steps({"A": "B"}, [("delete", "A", "B")])

    def test_duplicate_final_owner_is_rejected(self):
        with self.assertRaises(RehearsalError):
            forward_and_undo({"A": "C", "B": "C"})

    def test_source_collision_is_rejected(self):
        with self.assertRaises(RehearsalError):
            replay({"A": "C", "a": "D"}, [], windows_casefold=True)


if __name__ == "__main__":
    unittest.main(verbosity=2)
