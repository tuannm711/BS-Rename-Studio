#!/usr/bin/env python3
"""Fail-closed source boundary check for C# memory-only rehearsal candidate.
Not a substitute for .NET build, xUnit or Windows runtime verification.
"""
from pathlib import Path
from xml.etree import ElementTree as ET

root = Path(__file__).resolve().parents[2]
service = (root / 'src/SmartRename.Filesystem/ReadOnlyRenameRehearsalService.cs').read_text(encoding='utf-8')
model = (root / 'src/SmartRename.Domain/LogicalScheduleRehearsalModels.cs').read_text(encoding='utf-8')
tests = (root / 'tests/SmartRename.UnitTests/M5ReadOnlyRenameRehearsalTests.cs').read_text(encoding='utf-8')
checks = {
    'schedule_regeneration': '_scheduler.Build(snapshot, preview, preflight)' in service,
    'step_and_digest_match': 'SequenceEqual(schedule.Steps)' in service and
        'rebuilt.ScheduleDigest' in service,
    'occupied_destination_guard': 'occupants.ContainsKey(destination)' in service,
    'conservation_guard': 'occupants.Count + slots.Count != changes.Length' in service,
    'final_slot_guard': 'slots.Count != 0' in service,
    'exact_final_spelling': 'StringComparison.Ordinal))' in service,
    'no_mutation': not any(token in service for token in (
        'File.Move(', 'File.Copy(', 'File.Delete(', 'Directory.Move(',
        'SetFileInformationByHandle', 'CreateFile(', 'SqliteConnection', 'FileStream(')),
    'explicit_no_permissions': model.count('=> false') >= 3 and
        'CanAutomaticallyRecover' in model,
    'eight_xunit_tests_authored': tests.count('[Fact]') == 8,
    'not_registered_in_ui_or_di': 'ReadOnlyRenameRehearsalService' not in (
        (root/'src/SmartRename.Application/ServiceRegistration.cs').read_text(encoding='utf-8') +
        (root/'src/SmartRename.Desktop/MainWindow.xaml.cs').read_text(encoding='utf-8')),
    'windows_verification_wired': 'test_m5_readonly_rehearsal_model.py' in (
        root/'build/scripts/verify-current-windows.ps1').read_text(encoding='utf-8'),
    'ci_wired': 'test_m5_readonly_rehearsal_model.py' in (
        root/'.github/workflows/ci-windows.yml').read_text(encoding='utf-8'),
}
for key, result in checks.items():
    print(f"{'PASS' if result else 'FAIL'} {key}")
if not all(checks.values()):
    raise SystemExit(1)
print(f'PASS: {len(checks)} v3.15 source boundary conditions; NOT .NET validation')
