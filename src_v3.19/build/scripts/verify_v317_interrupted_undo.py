#!/usr/bin/env python3
"""Static, NOT runtime, safety guard for M5 verified-prefix-only rehearsal."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def checks(service: str, model: str, tests: str, windows_gate: str, ci: str) -> dict[str, bool]:
    return {
        'regenerate_full_forward': '_forward.Inspect(snapshot, preview, preflight, schedule)' in service
            and '!proof.IsConsistent' in service,
        'require_journal_schedule_binding': 'evidence.ExpectedSteps != schedule.Steps.Length' in service
            and 'evidence.ScheduleDigest, schedule.ScheduleDigest, StringComparison.Ordinal' in service,
        'strict_step_indices': 'row.StepIndex != index + 1' in service,
        'verified_prefix_only': 'case ExecutionEvidenceStepPhase.Verified when !pendingSeen' in service
            and 'case ExecutionEvidenceStepPhase.Pending' in service
            and 'M5_PREFIX_UNCERTAIN_STEP' in service,
        'unverified_states_not_accepted': 'ExecutionEvidenceDisposition.PreparedOnly' in service
            and 'ExecutionEvidenceDisposition.InterruptedNeedsInspection' in service
            and 'ExecutionEvidenceDisposition.CompletionRecorded or' not in service,
        'forward_prefix_bound': 'index < verifiedCount' in service,
        'inverse_only_verified': 'index = verifiedCount - 1; index >= 0; index--' in service,
        'stage_and_finalize_reversed': 'LogicalRenameKind.StageInReservedSlot => new LogicalRenameStep' in service
            and 'LogicalRenameKind.FinalizeReservedSlot => new LogicalRenameStep' in service,
        'no_replacement': 'occupied.ContainsKey(step.TargetPath)' in service
            and 'occupied.ContainsKey(reverse.TargetPath)' in service,
        'preserves_every_file': 'occupied.Count + slots.Count != changes.Length' in service
            and 'M5_PREFIX_NOT_RESTORED' in service,
        'digest_bound_to_operation_and_prefix': 'SmartRename-InterruptedUndoRehearsal-v1' in service
            and 'writer.Write(operationId.ToByteArray())' in service
            and 'writer.Write(count)' in service,
        'no_io_mutation': all(token not in service for token in (
            'File.Move(', 'File.Copy(', 'File.Delete(', 'Directory.Move(',
            'SetFileInformationByHandle', 'CreateFile(', 'FileStream(',
            'AppendEventAsync(', 'File.WriteAll', 'Directory.Delete(')),
        'no_permissions': all(token in model for token in (
            'CanExecuteFileMutation => false', 'CanAutomaticallyUndo => false',
            'CanAutomaticallyResume => false', 'CanAutomaticallyRecover => false',
            'HasVerifiedPhysicalDiskState => false', 'HasReservedPhysicalNames => false')),
        'xunit_coverage_authored': tests.count('[Fact]') >= 8
            and 'M5InterruptedUndoRehearsalTests' in tests,
        'windows_gate_wired': 'verify_v317_interrupted_undo.py' in windows_gate
            and 'test_m5_interrupted_undo_model.py' in windows_gate,
        'ci_wired': 'verify_v317_interrupted_undo.py' in ci
            and 'test_m5_interrupted_undo_model.py' in ci,
    }


def run():
    paths = [
        ROOT/'src/SmartRename.Filesystem/ReadOnlyInterruptedUndoRehearsalService.cs',
        ROOT/'src/SmartRename.Domain/InterruptedUndoRehearsalModels.cs',
        ROOT/'tests/SmartRename.UnitTests/M5InterruptedUndoRehearsalTests.cs',
        ROOT/'build/scripts/verify-current-windows.ps1',
        ROOT/'.github/workflows/ci-windows.yml'
    ]
    results = checks(*(p.read_text(encoding='utf-8') for p in paths))
    for name, passed in results.items():
        print(('PASS' if passed else 'FAIL'), name)
    print(f"{sum(results.values())}/{len(results)} static source conditions passed; not a C# build")
    if not all(results.values()):
        raise SystemExit(1)


if __name__ == '__main__':
    run()
