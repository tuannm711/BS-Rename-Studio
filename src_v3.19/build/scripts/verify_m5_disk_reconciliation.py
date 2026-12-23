#!/usr/bin/env python3
"""v2.5 source-boundary checks only. NOT C# compilation/runtime validation."""
from pathlib import Path
import sys
root = Path(__file__).resolve().parents[2]
def read(p): return (root / p).read_text(encoding='utf-8')
code = read('src/SmartRename.Filesystem/ReadOnlyDiskReconciliationService.cs')
models = read('src/SmartRename.Domain/DiskReconciliationModels.cs')
contracts = read('src/SmartRename.Application/Contracts.cs')
tests = read('tests/SmartRename.UnitTests/M5DiskReconciliationTests.cs')
gate = read('build/scripts/verify-current-windows.ps1')
checks = {
    'read-only interface': 'interface IReadOnlyDiskReconciliationService' in contracts,
    'read-only service': 'class ReadOnlyDiskReconciliationService' in code,
    'verified journal service': 'await _inspector.InspectAsync' in code,
    'regenerates logical schedule': '_scheduler.Build(snapshot, preview, preflight)' in code,
    'binds schedule and journal digest': 'evidence.ScheduleDigest, schedule.ScheduleDigest' in code,
    'blocks corrupt/legacy journal': 'ExecutionEvidenceDisposition.UnsupportedProtocol' in code and 'ExecutionEvidenceDisposition.InvalidJournal' in code,
    'requires baseline File ID': 'Descriptor.FileSystemIdentity' in code and 'ValidBaseline' in code,
    'observes each path twice': all(token in code for token in ['sourceFirst', 'targetFirst', 'sourceSecond', 'targetSecond']),
    'detects unstable observations': 'ObservationUnstable' in code and 'SameObservation(sourceFirst, sourceSecond)' in code,
    'guards parent reparse': 'SafeParentChainAsync' in code and 'observed.IsReparsePoint' in code,
    'unresolved staging fails closed': 'PhysicalStagingPathUnknown' in code and 'step.Kind != LogicalRenameKind.RenameDirect' in code,
    'case-only alias unresolved': 'CaseAliasUnresolved' in code,
    'no automatic authorization': all(x in models for x in ['CanAutomaticallyResume => false', 'CanAutomaticallyUndo => false', 'CanExecuteFileMutation => false']),
    'no filesystem mutation APIs': all(x not in code for x in ['File.Move(', 'File.Copy(', 'File.Delete(', 'Directory.Move(', 'SetFileInformationByHandle(', '.AppendEventAsync(', 'CreateFile(']),
    'reconciliation is not an executor': 'IOperationExecutor' not in code and 'IRecoveryService' not in code,
    'tests include ambiguous crash states': all(x in tests for x in ['StartedStep_SourceStillPresent', 'AppliedStep_DestinationHasScannedIdentity', 'UnsupportedJournal_StopsBeforeDiskReads']),
    'tests include staging/parent/race': all(x in tests for x in ['SwappingFiles_RequiresUnrecordedPhysicalSlot', 'ParentJunction_IsUnsafe', 'DifferentIdentityOnSecondRead_IsUnstable']),
    'Windows gate includes v2.5 check': 'verify_m5_disk_reconciliation.py' in gate,
}
for title, ok in checks.items(): print(('PASS' if ok else 'FAIL') + ': ' + title)
print(f'v2.5 static checks {sum(checks.values())}/{len(checks)}; .NET build / xUnit / Windows API tests NOT executed')
sys.exit(0 if all(checks.values()) else 1)
