#!/usr/bin/env python3
"""Static source-boundary verification ONLY; not C# build/test or runtime safety verification."""
from pathlib import Path
root = Path(__file__).resolve().parents[2]
source = (root/'src/SmartRename.Filesystem/ReadOnlyExecutionReadinessService.cs').read_text()
model = (root/'src/SmartRename.Domain/ReadOnlyExecutionReadinessModels.cs').read_text()
contract = (root/'src/SmartRename.Application/Contracts.cs').read_text()
unit = (root/'tests/SmartRename.UnitTests/M5ReadOnlyExecutionReadinessTests.cs').read_text()
ci = (root/'build/scripts/verify-current-windows.ps1').read_text()
checks={
 'readonly_contract': 'interface IReadOnlyExecutionReadinessService' in contract,
 'readonly_result': 'CanExecuteFileMutation => false' in model,
 'no_reserved_name_claim': 'HasReservedPhysicalNames => false' in model,
 'no_auto_recovery': 'CanAutomaticallyRecover => false' in model,
 'recompute_schedule': '_scheduler.Build(snapshot, preview, preflight)' in source,
 'check_staging_digest': 'PhysicalStagingCandidateDigest.Calculate' in source,
 'inspect_sealed_journal': '_intent.InspectAsync' in source and 'StagingIntentStatus.Sealed' in source,
 'require_exact_intent_entries': 'recorded.Entries.SequenceEqual(stagingPlan.Candidates)' in source,
 'fresh_disk_audit': '_audit.AuditAsync' in source,
 'cross_check_source_file_id': 'row.Source.Identity?.StableDisplay != candidate.ExpectedSourceIdentity' in source,
 'double_check_temporary_name': source.count('_disk.ObserveAsync(candidate.ProposedTemporaryPath') == 2,
 'check_source_after_temp': '_disk.ObserveAsync(candidate.SourcePath' in source,
 'no_write_operation': all(w not in source for w in ('File.Move(', 'File.Delete(', 'Directory.Move(', 'SetFileInformationByHandle(', 'RenameHandle(', 'File.Copy(', 'AppendEventAsync(')),
 'no_user_mutation_wiring': 'IReadOnlyExecutionReadinessService' not in (root/'src/SmartRename.Desktop/App.xaml.cs').read_text() and 'IReadOnlyExecutionReadinessService' not in (root/'src/SmartRename.Cli/Program.cs').read_text(),
 'unit_positive': 'SealedMatchingSwap_ConsistentEvidenceStillNeverAuthorizesRename' in unit,
 'unit_no_seal': 'UnsealedOrUnknownIntent_IsRejected' in unit,
 'unit_target_conflict': 'TemporaryPathOccupiedAfterIntentSealed_IsBlocked' in unit,
 'unit_source_change': 'ChangedSourceFileIdentity_IsBlocked' in unit,
 'unit_race': 'TemporaryPathAppearsBetweenTwoReads_IsBlocked' in unit,
 'windows_verification_registered': 'verify_m5_execution_readiness.py' in ci,
}
for name,pass_check in checks.items(): print(('PASS' if pass_check else 'FAIL')+' '+name)
print(f'{sum(checks.values())}/{len(checks)} static source checks passed. .NET xUnit NOT run.')
if not all(checks.values()): raise SystemExit(1)
