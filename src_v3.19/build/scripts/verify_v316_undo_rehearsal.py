#!/usr/bin/env python3
"""Non-runtime safety/source guards for v3.16 inverse simulation. Not .NET acceptance."""
from pathlib import Path
ROOT = Path(__file__).resolve().parents[2]
service = (ROOT / 'src/SmartRename.Filesystem/ReadOnlyUndoRehearsalService.cs').read_text()
model = (ROOT / 'src/SmartRename.Domain/LogicalUndoRehearsalModels.cs').read_text()
tests = (ROOT / 'tests/SmartRename.UnitTests/M5ReadOnlyUndoRehearsalTests.cs').read_text()
ps = (ROOT / 'build/scripts/verify-current-windows.ps1').read_text()
workflow = (ROOT / '.github/workflows/ci-windows.yml').read_text()
checks = {
    'forward_proof_required': '_forward.Inspect(snapshot, preview, preflight, schedule)' in service and
        '!forward.IsConsistent' in service,
    'steps_reversed': 'schedule.Steps.Length - 1' in service and 'index--' in service,
    'direct_inverse': 'LogicalRenameKind.RenameDirect => new LogicalRenameStep' in service and
        'forwardStep.TargetPath, forwardStep.SourcePath, null' in service,
    'stage_inverse_finalizes': 'LogicalRenameKind.StageInReservedSlot => new LogicalRenameStep' in service and
        'LogicalRenameKind.FinalizeReservedSlot' in service,
    'finalize_inverse_stages': 'LogicalRenameKind.FinalizeReservedSlot => new LogicalRenameStep' in service and
        'LogicalRenameKind.StageInReservedSlot' in service,
    'no_target_replace': 'occupied.ContainsKey(inverse.TargetPath)' in service and
        'occupied.TryGetValue(current, out var directOwner)' in service,
    'file_count_preservation': 'occupied.Count + slots.Count != changes.Length' in service,
    'original_spelling_restore': 'c.OriginalPath' in service and 'StringComparison.Ordinal)' in service,
    'distinct_undo_digest': 'SmartRename-LogicalUndo-v1' in service and 'SHA256.HashData' in service,
    'no_user_file_or_journal_write': not any(x in service for x in (
        'File.Move(', 'File.Delete(', 'File.Copy(', 'Directory.Move(',
        'SetFileInformationByHandle', 'CreateFile(', 'AppendEventAsync(', 'FileStream(')),
    'permissions_denied': all(token in model for token in (
        'CanExecuteFileMutation => false', 'CanAutomaticallyUndo => false',
        'CanAutomaticallyRecover => false', 'HasReservedPhysicalNames => false')),
    'xunit_authored': tests.count('[Fact]') >= 9,
    'not_ui_registered': 'ReadOnlyUndoRehearsalService' not in (
        (ROOT / 'src/SmartRename.Application/ServiceRegistration.cs').read_text() +
        (ROOT / 'src/SmartRename.Desktop/MainWindow.xaml.cs').read_text()),
    'windows_gate_integrated': 'verify_v316_undo_rehearsal.py' in ps and
        'test_m5_readonly_undo_model.py' in ps,
    'ci_integrated': 'verify_v316_undo_rehearsal.py' in workflow and
        'test_m5_readonly_undo_model.py' in workflow,
}
for name, ok in checks.items():
    print(f"{'PASS' if ok else 'FAIL'} {name}")
if not all(checks.values()):
    raise SystemExit(1)
print(f'PASS {len(checks)}/{len(checks)} source checks; no .NET compilation or runtime acceptance')
