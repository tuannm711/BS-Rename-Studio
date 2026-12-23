#!/usr/bin/env python3
"""Source-boundary checks for M5 v2.6. NOT a C# compiler or Windows test."""
from pathlib import Path
import sys
root = Path(__file__).resolve().parents[2]
read = lambda f: (root/f).read_text(encoding='utf-8')
service = read('src/SmartRename.Filesystem/ReadOnlyPhysicalStagingPreparationService.cs')
digest = read('src/SmartRename.Domain/PhysicalStagingCandidateDigest.cs')
model = read('src/SmartRename.Domain/PhysicalStagingCandidateModels.cs')
contract = read('src/SmartRename.Application/Contracts.cs')
tests = read('tests/SmartRename.UnitTests/M5PhysicalStagingCandidatesTests.cs')
gate = read('build/scripts/verify-current-windows.ps1')
checks = {
 'dedicated read-only service contract': 'interface IReadOnlyPhysicalStagingPreparationService' in contract,
 'read-only return model': 'record ReadOnlyPhysicalStagingPlan' in model,
 'model has no execute capability': 'CanExecuteFileMutation => false' in model,
 'model has no automatic recovery': 'CanAutomaticallyRecover => false' in model,
 'no reservation claim': 'HasReservedPhysicalNames => false' in model,
 'regenerate schedule before candidate': '_scheduler.Build(snapshot, preview, preflight)' in service,
 'compare digest AND steps': 'schedule.Steps.SequenceEqual(regenerated.Steps)' in service,
 'stage/finalize slot pairing': 'byFinish.TryGetValue(slot, out var finish)' in service,
 'scan-time File ID required': 'file.Descriptor.FileSystemIdentity' in service and 'ValidBaseline' in service,
 'parent junction checked': 'ParentChainIsSafeAsync' in service and 'a.IsReparsePoint' in service,
 'source read twice': 'MatchesSourceTwiceAsync' in service and 'a.Identity, b.Identity' in service,
 'crypto RNG name token': 'RandomNumberGenerator.GetBytes(16)' in service,
 'bounded retry': 'attempt < 8' in service,
 'check name absent twice': 'first.Status != WindowsIdentityStatus.Missing || second.Status != WindowsIdentityStatus.Missing' in service,
 'unavailable path blocks': 'M5_STAGING_PATH_UNOBSERVABLE' in service,
 'conservative path length': 'proposed.Length > 240' in service,
 'manifest digest ties schedule': 'PhysicalStagingCandidateDigest.Calculate' in service and 'SmartRename-StagingCandidates-v1' in digest and 'writer.Write(schedule)' in digest,
 'source tests include collision & stale schedule': 'OccupiedCandidate_Retries' in tests and 'TamperedSchedule_StopsWithoutObservingDisk' in tests,
 'source tests include cancellation & reparse': 'CancellationStopsBeforeObservations' in tests and 'ParentReparsePoint_BlocksCandidatePreparation' in tests,
 'no mutation calls in new service': all(v not in service for v in ['File.Move(', 'File.Copy(', 'File.Delete(', 'Directory.Move(', 'SetFileInformationByHandle(', 'CreateFile(', '.AppendEventAsync(']),
 'not wired to WPF or CLI': 'ReadOnlyPhysicalStagingPreparationService' not in '\n'.join(read(f) for f in ['src/SmartRename.Windows/WindowsWorkspaceComposition.cs','src/SmartRename.Application/ServiceRegistration.cs']),
 'Windows gate contains v2.6 static check': 'verify_m5_physical_staging_candidates.py' in gate,
 'Windows gate contains runtime xUnit': all(x in gate for x in ("Run-Step 'Dotnet UnitTests'", "Run-Step 'Dotnet ContractTests'", "Run-Step 'TRX evidence gate'")),
}
for label, ok in checks.items(): print(('PASS' if ok else 'FAIL') + ': ' + label)
print(f'v2.6 source-boundary checks: {sum(checks.values())}/{len(checks)}; .NET build/xUnit/Windows NOT executed')
sys.exit(0 if all(checks.values()) else 1)
