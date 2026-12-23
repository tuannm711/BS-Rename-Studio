#!/usr/bin/env python3
"""M2/M5 conservative Unicode destination-collision source guard.

This is not a C# runtime test. Python normalization is only a reference model.
"""
from pathlib import Path
import unicodedata

root = Path(__file__).resolve().parents[2]
preview = (root / 'src/SmartRename.Rules/DeterministicPreviewService.cs').read_text(encoding='utf-8')
preflight = (root / 'src/SmartRename.Filesystem/ReadOnlyExecutionPreflightService.cs').read_text(encoding='utf-8')
preview_tests = (root / 'tests/SmartRename.UnitTests/M2RulesPreviewTests.cs').read_text(encoding='utf-8')
preflight_tests = (root / 'tests/SmartRename.UnitTests/M5ReadOnlyPreflightTests.cs').read_text(encoding='utf-8')

checks = {
    'Preview canonicalization uses Unicode NFC': 'Path.GetFileName(path).Normalize(NormalizationForm.FormC)' in preview,
    'Preview duplicate targets use canonical keys': 'GroupBy(c => CollisionKey(c.EffectiveTargetPath), PathComparer)' in preview,
    'Preview unchanged sources use canonical keys': 'GroupBy(c => CollisionKey(c.OriginalPath), PathComparer)' in preview,
    'Preview occupancy searches use canonical keys': 'sources.TryGetValue(CollisionKey(row.EffectiveTargetPath)' in preview,
    'M2 keeps distinct parent directories': 'Path.GetDirectoryName(path) ?? string.Empty' in preview,
    'M5 preflight independently compares canonical targets': 'GroupBy(c => CollisionKey(c.EffectiveTargetPath), Paths)' in preflight,
    'M5 preflight reports canonical duplicate targets': 'duplicateTargets.Contains(CollisionKey(change.EffectiveTargetPath))' in preflight,
    'M5 keeps distinct parent directories': 'Path.GetDirectoryName(path) ?? string.Empty' in preflight,
    'M5 preflight detects unchanged canonical occupant': 'unchangedSources.Contains(CollisionKey(change.EffectiveTargetPath))' in preflight,
    'M2 regression tests exercise same-folder NFC/NFD': 'EquivalentUnicodeManualTargetsAreBlockedInOneDirectory' in preview_tests,
    'M2 regression tests exercise unchanged occupant': 'UnicodeEquivalentUnchangedSourceBlocksTargetOccupancy' in preview_tests,
    'M2 regression tests exercise distinct folders': 'SameCanonicalTargetInDifferentFoldersDoesNotCollide' in preview_tests,
    'M2 regression tests retain Unicode-distinct parent folders': 'EquivalentUnicodeFolderNamesDoNotMergeDistinctDirectories' in preview_tests,
    'M5 regression test bypasses M2 flag': 'ForgedPreviewWithUnicodeEquivalentTargetsIsBlockedAgainAtPreflight' in preflight_tests,
    'M5 regression test catches unmodified occupant': 'ForgedPreviewWithUnicodeEquivalentUnchangedOccupantIsBlockedAtPreflight' in preflight_tests,
}
for name, okay in checks.items():
    print(('PASS' if okay else 'FAIL') + ' - ' + name)
if not all(checks.values()):
    raise SystemExit(1)

def key(folder: str, filename: str):
    return (folder.casefold(),
            unicodedata.normalize('NFC', filename).casefold())

assert key('C:/data', 'Café.txt') == key('C:/data', 'Cafe\u0301.txt')
assert key('C:/data', 'REPORT.TXT') == key('c:/data', 'report.txt')
assert key('C:/data/A', 'Café.txt') != key('C:/data/B', 'Cafe\u0301.txt')
assert key('C:/data', 'Café.txt') != key('C:/data', 'Cafes.txt')
assert key('C:/Café', 'same.txt') != key('C:/Cafe\u0301', 'same.txt')
print(f'PASS - {len(checks)} source requirements + 5 Python reference cases (NOT C# tests).')
