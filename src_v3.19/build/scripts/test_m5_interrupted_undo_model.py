#!/usr/bin/env python3
"""Independent Python reference for simulated verified-prefix undo.

This does not inspect Windows File IDs, journal hash chains, or real paths, and
cannot authorize real batch execution, undo or recovery. Exhaustively checks
all prefixes of small permutations/chains and fails on ambiguous evidence.
"""
import unittest
from itertools import permutations
from check_schedule_model import check_mapping


class PrefixError(ValueError):
    pass


def invert_prefix(mapping, steps, prefix, states=None, *, casefold=False):
    if not 0 <= prefix <= len(steps):
        raise PrefixError('prefix out of bounds')
    if states is None:
        states = ['verified'] * prefix + ['pending'] * (len(steps) - prefix)
    if len(states) != len(steps) or states != ['verified'] * prefix + ['pending'] * (len(steps) - prefix):
        raise PrefixError('ambiguous or non-contiguous journal phases')
    k = str.casefold if casefold else (lambda x: x)
    positions = dict((owner, owner) for owner in mapping)
    occupied = {}
    for owner in mapping:
        if k(owner) in occupied:
            raise PrefixError('original aliases')
        occupied[k(owner)] = owner
    slots = set()

    def apply(kind, owner, target):
        if owner not in positions:
            raise PrefixError('missing file owner')
        old = positions[owner]
        if kind == 'rename':
            if old is None or target is None or occupied.get(k(old)) != owner or k(target) in occupied:
                raise PrefixError('replacement or missing direct source')
            del occupied[k(old)]
            occupied[k(target)] = owner
            positions[owner] = target
        elif kind == 'stage':
            if target is not None or old is None or occupied.get(k(old)) != owner or owner in slots:
                raise PrefixError('invalid stage')
            del occupied[k(old)]
            slots.add(owner)
            positions[owner] = None
        elif kind == 'finalize':
            if old is not None or owner not in slots or target is None or k(target) in occupied:
                raise PrefixError('invalid finalize')
            slots.remove(owner)
            occupied[k(target)] = owner
            positions[owner] = target
        else:
            raise PrefixError('invalid operation kind')
        if len(occupied) + len(slots) != len(mapping):
            raise PrefixError('lost file')

    for kind, owner, target in steps[:prefix]:
        apply(kind, owner, target)

    inverse = []
    for kind, owner, target in reversed(steps[:prefix]):
        if kind == 'rename':
            reverse = ('rename', owner, owner)
        elif kind == 'stage':
            reverse = ('finalize', owner, owner)
        elif kind == 'finalize':
            reverse = ('stage', owner, None)
        else:
            raise PrefixError('unknown inverse operation')
        apply(*reverse)
        inverse.append(reverse)

    if slots or positions != dict((owner, owner) for owner in mapping):
        raise PrefixError('not restored')
    if occupied != {k(owner): owner for owner in mapping}:
        raise PrefixError('wrong occupancy')
    return inverse


class PrefixReferenceTests(unittest.TestCase):
    def test_all_permutation_prefixes_through_six_files(self):
        cases = 0
        for size in range(1, 7):
            names = [f'f{i}' for i in range(size)]
            for perm in permutations(names):
                mapping = dict(zip(names, perm))
                schedule = check_mapping(mapping)
                for prefix in range(len(schedule) + 1):
                    inverse = invert_prefix(mapping, schedule, prefix)
                    self.assertEqual(len(inverse), prefix)
                    cases += 1
        self.assertGreater(cases, 2000)
        print('Verified all prefixes of 873 permutations:', cases, 'prefix round trips')

    def test_chain_prefixes_through_12_files(self):
        cases = 0
        for count in range(1, 13):
            names = [f'c{i}' for i in range(count)]
            mapping = {name: names[i+1] if i+1 < count else 'free'
                       for i, name in enumerate(names)}
            steps = check_mapping(mapping)
            for prefix in range(len(steps)+1):
                self.assertEqual(prefix, len(invert_prefix(mapping, steps, prefix)))
                cases += 1
        self.assertEqual(90, cases)

    def test_swap_first_verified_stage_reverses_to_finalize(self):
        mapping = {'A': 'B', 'B': 'A'}
        steps = check_mapping(mapping)
        self.assertEqual('stage', steps[0][0])
        self.assertEqual([('finalize', steps[0][1], steps[0][1])],
                         invert_prefix(mapping, steps, 1))

    def test_swap_two_verified_steps_reversed_with_slot(self):
        mapping = {'A': 'B', 'B': 'A'}
        steps = check_mapping(mapping)
        self.assertEqual(['rename', 'finalize'],
                         [x[0] for x in invert_prefix(mapping, steps, 2)])

    def test_case_only_two_step_staging(self):
        mapping = {'Report.txt': 'report.txt'}
        steps = [('stage', 'Report.txt', None),
                 ('finalize', 'Report.txt', 'report.txt')]
        self.assertEqual(['finalize'], [x[0] for x in invert_prefix(mapping, steps, 1, casefold=True)])
        self.assertEqual(['stage', 'finalize'],
                         [x[0] for x in invert_prefix(mapping, steps, 2, casefold=True)])

    def test_unverified_states_are_not_accepted(self):
        mapping = {'A': 'B', 'B': 'A'}
        steps = check_mapping(mapping)
        for state in ('intent', 'started', 'applied', 'failed'):
            with self.subTest(state=state), self.assertRaises(PrefixError):
                invert_prefix(mapping, steps, 1, ['verified', state, 'pending'])

    def test_noncontiguous_verified_evidence_is_rejected(self):
        mapping = {'A': 'B', 'B': 'A'}
        steps = check_mapping(mapping)
        with self.assertRaises(PrefixError):
            invert_prefix(mapping, steps, 1, ['pending', 'verified', 'pending'])

    def test_missing_journal_step_is_rejected(self):
        mapping = {'A': 'B', 'B': 'A'}
        steps = check_mapping(mapping)
        with self.assertRaises(PrefixError):
            invert_prefix(mapping, steps, 2, ['verified', 'verified'])

    def test_corrupt_rename_target_is_rejected(self):
        mapping = {'A': 'C'}
        with self.assertRaises(PrefixError):
            invert_prefix(mapping, [('rename', 'A', 'A')], 1)

    def test_duplicate_source_alias_is_rejected(self):
        with self.assertRaises(PrefixError):
            invert_prefix({'A': 'C', 'a': 'D'}, [], 0, casefold=True)

    def test_invalid_prefix_bounds_rejected(self):
        with self.assertRaises(PrefixError):
            invert_prefix({'A': 'B'}, [('rename', 'A', 'B')], 2)

    def test_fake_missing_owner_rejected(self):
        with self.assertRaises(PrefixError):
            invert_prefix({'A': 'B'}, [('rename', 'Ghost', 'B')], 1)


if __name__ == '__main__':
    unittest.main(verbosity=2)
