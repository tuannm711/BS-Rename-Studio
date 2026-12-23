#!/usr/bin/env python3
"""Static source/XAML integration guard for M5 v1.9. Not a build or WPF runtime test."""
from pathlib import Path
import re
import xml.etree.ElementTree as ET

root=Path(__file__).resolve().parents[2]
file=lambda s: (root/s).read_text(encoding='utf-8')
checks={}
main_xaml=file('src/SmartRename.Desktop/MainWindow.xaml')
main_cs=file('src/SmartRename.Desktop/MainWindow.xaml.cs')
modal_xaml=file('src/SmartRename.Desktop/OperationReviewWindow.xaml')
modal_cs=file('src/SmartRename.Desktop/OperationReviewWindow.xaml.cs')
vm=file('src/SmartRename.Desktop/ViewModels/WorkspaceViewModel.cs')
map_vm=file('src/SmartRename.Desktop/ViewModels/WorkspaceMappingViewModel.cs')
comp=file('src/SmartRename.Windows/WindowsWorkspaceComposition.cs')
review=file('src/SmartRename.Application/ReadOnlyOperationReviewService.cs')

for fn in ('src/SmartRename.Desktop/MainWindow.xaml','src/SmartRename.Desktop/OperationReviewWindow.xaml'):
    xml=ET.parse(root/fn).getroot()
    checks[f'{fn} XAML is XML-valid']=True
    backing=main_cs if fn.endswith('MainWindow.xaml') else modal_cs
    handlers={v for n in xml.iter() for k,v in n.attrib.items()
              if k in ('Click','Checked','Unchecked','Loaded','SelectionChanged','Drop','DragOver')}
    checks[f'{fn} event handlers exist']=all(re.search(r'\b'+re.escape(h)+r'\s*\(',backing) for h in handlers)

checks['review command gated by CanReview']=bool(re.search(r'Click="Review_Click"\s+IsEnabled="\{Binding CanReview\}"',main_xaml))
checks['review modal displays exact proposed source and target']=all(t in modal_xaml for t in
    ('Binding SourcePath','Binding TargetPath','Binding RequiresTemporaryStaging','Binding Severity','Binding Code','Binding Message'))
checks['modal requires explicit consent plus staging if needed']=all(t in modal_cs for t in
    ('ConfirmReview.IsChecked == true','ConfirmStaging.IsChecked == true','_requiresStaging','DialogResult = true','DialogResult = false'))
checks['modal does not directly write filesystem or journal']=not any(t in modal_cs for t in
    ('File.Move(', 'File.Copy(', 'File.Delete(', 'File.Create(', 'AppendEventAsync(', 'AcknowledgeAsync(', 'ApprovedOperationPlan'))
checks['parent waits until user approves before acknowledging']=bool(re.search(
    r'if\s*\(dialog\.ShowDialog\(\)\s*!=\s*true\)\s*return\s*;[^}]*AcknowledgeReadOnlyReviewAsync',main_cs,re.S))
checks['composition wires real read-only preflight and journal']=all(t in comp for t in
    ('CreateReadOnlyReview','ReadOnlyOperationReviewService','ReadOnlyExecutionPreflightService','FileSystemPathObservationReader','SqliteOperationJournal'))
checks['composition does not register executor']=not any(t in comp for t in ('IOperationExecutor','ApprovedOperationPlan','File.Move('))
checks['preview keeps exact snapshot plus validated preview']=all(t in vm for t in
    ('SetPreview(WorkspaceSnapshot snapshot, ValidatedPreview preview)', '_reviewSnapshot = snapshot;', '_reviewPreview = preview;', 'SetPreview(snapshot, validated)'))
checks['all 4 preview paths bind the original snapshot']=vm.count('SetPreview(snapshot, validated)')==3 and 'SetPreview(snapshot, validation)' in map_vm
checks['stale preview invalidated on input/settings change']=all(t in vm+map_vm for t in
    ('_previewRevision++', 'ClearReviewablePreview();','revision != _previewRevision'))
checks['review digest and workspace checked before acknowledgement']=all(t in vm for t in
    ('_reviewSnapshot.WorkspaceId != draft.WorkspaceId', '_reviewPreview.SnapshotDigest != draft.PreviewDigest', 'ReferenceEquals(_reviewSnapshot, currentSnapshot)'))
checks['review never yields executor authorization']=all(t in review for t in
    ('ExecutionAuthorized = false','ReadOnly = true')) and 'ApprovedOperationPlan' not in vm+main_cs+modal_cs
checks['no filesystem mutations in UI and Application']=not any(term in p.read_text(encoding='utf-8')
    for base in ('src/SmartRename.Desktop','src/SmartRename.Application')
    for p in (root/base).rglob('*.cs')
    for term in ('File.Move(', 'File.Delete(', 'Directory.Move(', 'Directory.Delete(', 'File.Copy(', 'File.WriteAllBytes('))

for name, result in checks.items():
    print(('PASS' if result else 'FAIL')+': '+name)
print(f'M5 review UI static: {sum(checks.values())}/{len(checks)} checks pass. No C# compilation attempted.')
if not all(checks.values()): raise SystemExit(1)
