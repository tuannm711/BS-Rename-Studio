#!/usr/bin/env python3
"""Offline reference-model test for M5 memory-only schedule rehearsal.

Tests Python trace invariants against the existing independent graph generator.
It does NOT execute C# code or mutate real files.
"""
import unittest
from itertools import permutations
from check_schedule_model import check_mapping


class RehearsalError(Exception):
    pass


def replay(mapping, steps, *, windows_casefold=False):
    key = (lambda path: path.casefold()) if windows_casefold else (lambda path: path)
    occupied = {}
    position = {}
    targets = dict(mapping)
    slots = set()
    finished = set()
    for source in mapping:
        k = key(source)
        if k in occupied:
            raise RehearsalError("source alias")
        occupied[k] = source
        position[source] = source
    for step in steps:
        if len(step) != 3:
            raise RehearsalError("invalid step shape")
        kind, source, target = step
        if source not in position or source in finished:
            raise RehearsalError("invalid or completed file")
        current = position[source]
        if kind == "stage":
            if target is not None or current is None or source in slots or occupied.get(key(current)) != source:
                raise RehearsalError("invalid staging")
            del occupied[key(current)]
            slots.add(source)
            position[source] = None
        elif kind == "rename":
            if current is None or source in slots or target != targets[source] or occupied.get(key(current)) != source:
                raise RehearsalError("invalid direct source")
            if key(target) in occupied:
                raise RehearsalError("target occupied")
            del occupied[key(current)]
            occupied[key(target)] = source
            position[source] = target
            finished.add(source)
        elif kind == "finalize":
            if current is not None or source not in slots or target != targets[source]:
                raise RehearsalError("invalid finalize slot")
            if key(target) in occupied:
                raise RehearsalError("final target occupied")
            slots.remove(source)
            occupied[key(target)] = source
            position[source] = target
            finished.add(source)
        else:
            raise RehearsalError("unknown operation")
        if len(occupied) + len(slots) != len(mapping):
            raise RehearsalError("lost or duplicated file")
    if slots or any(position[source] != destination for source, destination in mapping.items()):
        raise RehearsalError("incomplete or incorrect final state")
    if any(occupied.get(key(destination)) != source for source, destination in mapping.items()):
        raise RehearsalError("incorrect final occupancy")
    return True


class RehearsalReferenceTests(unittest.TestCase):
    def test_all_permutations_up_to_six_files(self):
        cases = 0
        for size in range(1, 7):
            names = [f"f{i}" for i in range(size)]
            for targets in permutations(names):
                mapping = dict(zip(names, targets))
                self.assertTrue(replay(mapping, check_mapping(mapping)))
                cases += 1
        self.assertEqual(873, cases)

    def test_chains(self):
        for size in range(1, 9):
            names = [f"f{i}" for i in range(size)]
            mapping = {name: names[i + 1] if i < size-1 else "free"
                       for i, name in enumerate(names)}
            self.assertTrue(replay(mapping, check_mapping(mapping)))

    def test_case_only_uses_symbolic_slot(self):
        self.assertTrue(replay({"Report.txt": "report.txt"},
            [("stage", "Report.txt", None), ("finalize", "Report.txt", "report.txt")],
            windows_casefold=True))

    def test_case_only_direct_is_not_safe(self):
        with self.assertRaises(RehearsalError):
            replay({"Report.txt": "report.txt"},
                   [("rename", "Report.txt", "report.txt")], windows_casefold=True)

    def test_swap_without_stage_cannot_replace(self):
        with self.assertRaises(RehearsalError):
            replay({"A": "B", "B": "A"}, [("rename", "A", "B"), ("rename", "B", "A")])

    def test_duplicate_source_alias_rejected(self):
        with self.assertRaises(RehearsalError):
            replay({"A": "C", "a": "D"}, [], windows_casefold=True)

    def test_missing_finalize_rejected(self):
        with self.assertRaises(RehearsalError):
            replay({"A": "B", "B": "A"}, [("stage", "A", None), ("rename", "B", "A")])

    def test_double_stage_rejected(self):
        with self.assertRaises(RehearsalError):
            replay({"A": "B"}, [("stage", "A", None), ("stage", "A", None)])

    def test_wrong_finalize_owner_rejected(self):
        with self.assertRaises(RehearsalError):
            replay({"A": "B", "B": "A"}, [("stage", "A", None),
                ("rename", "B", "A"), ("finalize", "B", "B")])

    def test_stationary_target_remains_protected(self):
        with self.assertRaises(RehearsalError):
            replay({"A": "B", "B": "B"}, [("rename", "A", "B")])

    def test_wrong_destination_rejected(self):
        with self.assertRaises(RehearsalError):
            replay({"A": "C"}, [("rename", "A", "D")])

    def test_unrecognized_kind_rejected(self):
        with self.assertRaises(RehearsalError):
            replay({"A": "C"}, [("copy", "A", "C")])

    def test_noop_preserved_during_chain(self):
        self.assertTrue(replay({"A": "C", "B": "B"}, [("rename", "A", "C")]))


if __name__ == "__main__":
    unittest.main(verbosity=2)
