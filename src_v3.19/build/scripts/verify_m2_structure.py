#!/usr/bin/env python3
"""Lightweight M2 source structural check; NOT a C# compiler or runtime test."""
from pathlib import Path
import xml.etree.ElementTree as ET
root = Path(__file__).resolve().parents[2]
required = {
    'src/SmartRename.Rules/RuleCompiler.cs': ('class RuleCompiler', 'TemplateParser', 'MaxRules', 'RegexTimeout'),
    'src/SmartRename.Rules/DeterministicPreviewService.cs': ('class DeterministicPreviewService', 'PreviewAsync', 'ValidateAsync', 'WindowsNameValidator', 'FILE_BATCH_TARGET_COLLISION'),
    'src/SmartRename.Application/Contracts.cs': ('IPreviewValidationService', 'IPreviewService'),
    'src/SmartRename.Desktop/ViewModels/WorkspaceViewModel.cs': ('PreviewQuickReplaceAsync', 'CreatePreviewSnapshotAsync'),
    'src/SmartRename.Desktop/MainWindow.xaml': ('PreviewQuick_Click', 'PreviewName'),
    'tests/SmartRename.UnitTests/M2RulesPreviewTests.cs': ('CounterUsesSortedFiles', 'BatchTargetCollision', 'CancellationNeverMutatesFiles'),
    'docs/architecture/adr/ADR-013-m2-readonly-rules-preview.md': ('PROPOSED', 'No .NET 10 Windows build'),
}
issues = []
for rel, phrases in required.items():
    p = root / rel
    if not p.exists():
        issues.append(f'Missing: {rel}'); continue
    text = p.read_text('utf-8')
    for phrase in phrases:
        if phrase not in text: issues.append(f'Missing marker {phrase!r}: {rel}')
csproj = ET.parse(root/'tests/SmartRename.UnitTests/SmartRename.UnitTests.csproj')
if not any('SmartRename.Rules.csproj' in e.get('Include','') for e in csproj.iter('ProjectReference')):
    issues.append('M2 xUnit tests do not reference Rules project')
for source in (root/'src/SmartRename.Rules').glob('*.cs'):
    txt = source.read_text('utf-8')
    for forbidden in ('File.Move(', 'File.Delete(', 'File.Copy(', 'Directory.Move(', 'Directory.Delete(', 'Process.Start('):
        if forbidden in txt: issues.append(f'Forbidden mutation/exec marker in Rules: {source.name} {forbidden}')
print('M2 STRUCTURE: ' + ('FAIL' if issues else 'PASS'))
for issue in issues: print('FAIL', issue)
print('NOTE: Static text checks DO NOT compile C#, verify WPF, or prove runtime correctness.')
raise SystemExit(1 if issues else 0)
