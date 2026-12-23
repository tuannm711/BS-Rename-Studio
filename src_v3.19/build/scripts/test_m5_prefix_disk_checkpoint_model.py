"""Independent behavioral model, NOT evidence that C# or Win32 has run."""
import itertools
import random
import unittest


def checkpoint(owners, steps, verified, observations_first, observations_second,
               parent_first='dir', parent_second='dir'):
    """Fail-closed reference for *only* a purely-direct verified journal prefix."""
    if verified < 0 or verified > len(steps):
        return False
    if parent_first != 'dir' or parent_second != 'dir':
        return False
    if len(owners) != len(set(owners.values())):
        return False
    expected = dict(owners)
    monitored = set(expected)
    for kind, src, dst in steps:
        if src is not None:
            monitored.add(src)
        if dst is not None:
            monitored.add(dst)
    for kind, src, dst in steps[:verified]:
        if kind != 'direct' or src not in expected or dst in expected:
            return False
        expected[dst] = expected.pop(src)
    for path in monitored:
        if path not in observations_first or path not in observations_second:
            return False
        a, b = observations_first[path], observations_second[path]
        if a != b or a != expected.get(path):
            return False
    return True


def observations(owners, steps, verified):
    current = dict(owners)
    monitored = set(current)
    for kind, src, dst in steps:
        if src is not None:
            monitored.add(src)
        if dst is not None:
            monitored.add(dst)
    for _, src, dst in steps[:verified]:
        current[dst] = current.pop(src)
    return {p: current.get(p) for p in monitored}


class VerifiedPrefixDiskCheckpointReferenceTests(unittest.TestCase):
    def test_prepared_only(self):
        owners, steps = {'A': 'id-a'}, [('direct', 'A', 'B')]
        obs = observations(owners, steps, 0)
        self.assertTrue(checkpoint(owners, steps, 0, obs, obs))

    def test_one_verified_direct(self):
        owners, steps = {'A': 'id-a'}, [('direct', 'A', 'B')]
        obs = observations(owners, steps, 1)
        self.assertTrue(checkpoint(owners, steps, 1, obs, obs))

    def test_chain_partial(self):
        owners = {'A': 'id-a', 'B': 'id-b'}
        steps = [('direct', 'B', 'C'), ('direct', 'A', 'B')]
        for prefix in range(3):
            obs = observations(owners, steps, prefix)
            self.assertTrue(checkpoint(owners, steps, prefix, obs, obs))

    def test_replacement_or_foreign_target(self):
        owners, steps = {'A': 'id-a'}, [('direct', 'A', 'B')]
        obs = observations(owners, steps, 1)
        replaced = dict(obs, B='id-other')
        self.assertFalse(checkpoint(owners, steps, 1, replaced, replaced))
        occupied = dict(obs, A='id-other')
        self.assertFalse(checkpoint(owners, steps, 1, occupied, occupied))

    def test_second_pass_changed(self):
        owners, steps = {'A': 'id-a'}, [('direct', 'A', 'B')]
        obs = observations(owners, steps, 1)
        changed = dict(obs, B=None)
        self.assertFalse(checkpoint(owners, steps, 1, obs, changed))

    def test_staged_prefix_rejected_even_after_finalize(self):
        owners = {'A': 'id-a', 'B': 'id-b'}
        steps = [('stage', 'A', None), ('direct', 'B', 'A'), ('finalize', None, 'B')]
        obs = {'A': 'id-b', 'B': 'id-a'}
        self.assertFalse(checkpoint(owners, steps, 3, obs, obs))

    def test_reparse_parent_rejected(self):
        owners, steps = {'A': 'id-a'}, [('direct', 'A', 'B')]
        obs = observations(owners, steps, 0)
        self.assertFalse(checkpoint(owners, steps, 0, obs, obs, 'reparse', 'reparse'))
        self.assertFalse(checkpoint(owners, steps, 0, obs, obs, 'dir', 'reparse'))

    def test_duplicate_baseline_rejected(self):
        owners = {'A': 'same', 'B': 'same'}
        self.assertFalse(checkpoint(owners, [], 0, owners, owners))

    def test_missing_probe_rejected(self):
        owners, steps = {'A': 'id-a'}, [('direct', 'A', 'B')]
        obs = observations(owners, steps, 0)
        obs.pop('B')
        self.assertFalse(checkpoint(owners, steps, 0, obs, obs))

    def test_random_direct_chain_prefixes(self):
        rng = random.Random(318)
        examined = 0
        for n in range(1, 18):
            for _ in range(32):
                names = list(range(n))
                rng.shuffle(names)
                # Produce a valid order: move the *last* source to a spare path,
                # then move its predecessor into the now-vacant path.
                owners = {f'p{i}': f'id{i}' for i in names}
                steps = [('direct', f'p{names[-1]}', f'free{n}')]
                steps += [('direct', f'p{names[i]}', f'p{names[i+1]}')
                          for i in range(n-2, -1, -1)]
                for prefix in range(len(steps)+1):
                    obs = observations(owners, steps, prefix)
                    self.assertTrue(checkpoint(owners, steps, prefix, obs, obs))
                    examined += 1
        print(f'Reference model: {examined} verified-prefix checkpoint cases')


if __name__ == '__main__':
    unittest.main()
