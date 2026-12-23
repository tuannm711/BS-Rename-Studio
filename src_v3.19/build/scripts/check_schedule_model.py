#!/usr/bin/env python3
"""Independent Python reference model of abstract graph rename order.

This verifies the logical design under permutations, NOT the C# implementation,
Windows file identity, filesystem writes or crash recovery.
"""
from itertools import permutations


def check_mapping(mapping):
    # mapping: distinct source names -> distinct target names; no-op permitted
    live = {a:b for a,b in mapping.items() if a != b}
    stationary = {a for a,b in mapping.items() if a == b}
    assert not any(dst in stationary for dst in live.values())
    occupancy = {k:k for k in mapping}
    pending = dict(live)
    slots = {}
    steps = []
    while pending:
        ready = [x for x in pending if pending[x] not in occupancy]
        if ready:
            source = sorted(ready)[0]
            target = pending.pop(source)
            if source in slots:
                assert slots[source] == source
                del slots[source]
                kind = 'finalize'
            else:
                assert source in occupancy and occupancy[source] == source
                del occupancy[source]
                kind = 'rename'
            assert target not in occupancy
            occupancy[target] = source
            steps.append((kind, source, target))
        else:
            # traverse occupancies to locate a cycle; never stage a chain node
            pivot = None
            for start in sorted(pending):
                seen, trail = {}, []
                current = start
                while current in pending and current not in slots:
                    if current in seen:
                        pivot = sorted(trail[seen[current]:])[0]
                        break
                    seen[current] = len(trail)
                    trail.append(current)
                    target = pending[current]
                    current = occupancy.get(target)
                    if current is None: break
                if pivot is not None: break
            assert pivot is not None and pivot not in slots
            assert occupancy.pop(pivot) == pivot
            slots[pivot] = pivot
            steps.append(('stage', pivot, None))
        assert len(steps) <= 2*len(live)
    assert not slots
    assert {target:source for source,target in mapping.items()} == occupancy
    assert sum(step[0] == 'stage' for step in steps) == sum(step[0] == 'finalize' for step in steps)
    return steps


def main():
    cases = 0
    for n in range(1,7):
        names = [f'File-{i}' for i in range(n)]
        for order in permutations(names):
            check_mapping(dict(zip(names,order)))
            cases += 1
        # Every possible length chain with last target genuinely unoccupied
        for chain_size in range(1,n+1):
            mapping={names[i]:names[i+1] for i in range(chain_size-1)}
            mapping[names[chain_size-1]] = 'Unused-destination'
            check_mapping(mapping)
            cases += 1
    print(f'PASS: {cases} independent Python logical graph simulations (permutations + chains).')
    print('NOT a C# build, xUnit execution, Windows filesystem test, or execution authorization.')


if __name__ == '__main__': main()
