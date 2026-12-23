#!/usr/bin/env python3
"""Guard M4 Windows target-collision semantics; this is NOT C# execution."""
from pathlib import Path
import unicodedata

root = Path(__file__).resolve().parents[2]
source = (root/'src/SmartRename.Mapping/ExactTableMappingService.cs').read_text(encoding='utf-8')
tests = (root/'tests/SmartRename.UnitTests/M4TableMappingTests.cs').read_text(encoding='utf-8')
segment = source.split('var duplicateTargetRows =', 1)[1].split('var final =', 1)[0]
assert 'new TargetComparer(StringComparer.OrdinalIgnoreCase)' in segment, 'Windows target comparer must never depend on table key matching mode'
assert '(r.ProposedName ?? "").Normalize(NormalizationForm.FormC)' in segment, 'Windows target names must be Unicode NFC-normalized'
assert 'new TargetComparer(comparer)' not in segment
for name in ['CaseSensitiveTableKeysNeverPermitCaseOnlyWindowsTargetCollision',
             'EquivalentUnicodeTargetNamesAreRejectedInOneDirectory',
             'IdenticalTargetNamesInSeparateDirectoriesAreAllowed']:
    assert name in tests, f'Missing C# regression test: {name}'

def target_key(folder, name):
    # A conservative reference model, not an exact reimplementation of .NET OrdinalIgnoreCase.
    return folder.casefold(), unicodedata.normalize('NFC', name).casefold()

assert target_key('C:/Docs','Report.txt') == target_key('c:/docs','report.TXT')
assert target_key('C:/Docs','Café.txt') == target_key('C:/Docs','Cafe\u0301.txt')
assert target_key('C:/A','Report.txt') != target_key('C:/B','report.TXT')
print('M4 v3.12 source contract: PASS (3 structural invariants, 3 C# regression test fixtures, 3 Python model assertions)')
print('NOTE: .NET build, xUnit and Windows filename behavior remain UNVERIFIED.')
