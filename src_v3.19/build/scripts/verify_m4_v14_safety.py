#!/usr/bin/env python3
"""Offline *structural* gate for v1.4 safety fixes. Does not compile or run C#."""
from pathlib import Path
import re
import sys
root = Path(__file__).resolve().parents[2]
manual = (root/'src/SmartRename.Mapping/ManualTableMappingService.cs').read_text(encoding='utf8')
exact = (root/'src/SmartRename.Mapping/ExactTableMappingService.cs').read_text(encoding='utf8')
tests = (root/'tests/SmartRename.UnitTests/M4SafetyHardeningTests.cs').read_text(encoding='utf8')
ci = (root/'.github/workflows/ci-windows.yml').read_text(encoding='utf8')
checks = {
    'stale mapping rejected before collision lookups':
        ('if (!byId.TryGetValue(id, out var file))' in manual and
         manual.index('if (!byId.TryGetValue') < manual.index('var targets =')),
    'reparse targets blocked on inherited assignments':
        'if (file.IsReparsePoint)' in manual,
    'collision index uses revalidated rows':
        'var targets = checkedRows.Where' in manual and 'var adjusted = checkedRows.Select' in manual,
    'superscript device names guarded in BOTH validators':
        all(x in manual and x in exact for x in ["'¹'", "'²'", "'³'"]),
    'C# regression tests cover stale / reparse / superscript / valid cases':
        all(x in tests for x in ['StalePreviousAssignmentIsRejectedInsteadOfThrowing',
              'ReparsePointIntroducedAfterMatchingIsRejected',
              'ReservedSuperscriptDeviceNamesAreRejectedInAutomaticAndManualMapping',
              'ValidPreviousMappingRemainsValidWhenWorkspaceIsUnchanged']),
    'CI invokes full current Windows verification runner':
        'verify-current-windows.ps1' in ci,
}
for name, ok in checks.items(): print(('PASS' if ok else 'FAIL') + ': ' + name)
print('Structural checks:', sum(checks.values()), '/',len(checks))
print('LIMIT: does not compile C#, exercise the Windows filesystem, or run xUnit.')
sys.exit(0 if all(checks.values()) else 1)
