#!/usr/bin/env python3
"""M3 builder source/XAML safety checks. This is NOT a .NET build or runtime test."""
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parents[2]
xaml = root / 'src/SmartRename.Desktop/MainWindow.xaml'
code = root / 'src/SmartRename.Desktop/MainWindow.xaml.cs'
vm = root / 'src/SmartRename.Desktop/ViewModels/WorkspaceViewModel.cs'
composition = root / 'src/SmartRename.Windows/WindowsWorkspaceComposition.cs'
tests = root / 'tests/SmartRename.UnitTests/M3MetadataTemplateBuilderTests.cs'
issues = []
try:
    tree = ET.parse(xaml)
    all_nodes = list(tree.iter())
    headers = {node.attrib.get('Header') for node in all_nodes if node.tag.endswith('TabItem')}
    required_tabs = {'Metadata Explorer', 'Metadata Rule Builder', 'Advanced Rename'}
    if not required_tabs.issubset(headers):
        issues.append(f'Missing tabs: {required_tabs - headers}')
    viewmodel_bindings = {'BuilderTemplate', 'BuilderFields', 'BuilderSelectedKey', 'BuilderStatus',
                          'MetadataRows', 'MetadataSearch', 'MetadataStateFilter', 'PermitGps',
                          'BuilderFallbackFields', 'BuilderFallbackKey'}
    used = set()
    for node in all_nodes:
        for value in node.attrib.values():
            for match in re.finditer(r'\{Binding\s+(\w+)', value):
                used.add(match.group(1))
    if not viewmodel_bindings.issubset(used):
        issues.append(f'Missing WPF bindings: {viewmodel_bindings - used}')
    handlers = set()
    for node in all_nodes:
        for key in ('Click', 'Loaded', 'SelectionChanged', 'Drop', 'DragOver'):
            if key in node.attrib:
                handlers.add(node.attrib[key])
    handlers.discard('')
    behind = code.read_text(encoding='utf-8')
    for handler in sorted(handlers):
        if not re.search(r'\b' + re.escape(handler) + r'\s*\(', behind):
            issues.append(f'Missing event handler: {handler}')
except ET.ParseError as ex:
    issues.append(f'Invalid XAML XML: {ex}')

body = vm.read_text(encoding='utf-8')
for key in ['_ruleCompiler.Compile(CreateBuilderRuleSet())', 'BuilderTemplate = candidate',
            'GPS fields are denied', 'new MetadataPolicy(gpsConsentAtStart, IncludeRawTags: rawConsentAtStart)',
            'ClearMetadata()', 'FilterMetadata()', 'RuleTargetScope.FilesOnly',
            '_preview.ValidateAsync(snapshot, null, ct)']:
    if key not in body:
        issues.append(f'Missing builder or privacy contract: {key}')
if re.search(r'\b(?:File|Directory)\s*\.\s*(?:Move|Delete|Copy)\s*\(', body):
    issues.append('Forbidden direct file mutation in ViewModel')
facade = composition.read_text(encoding='utf-8')
for key in ['GetTemplateTokenKeys()', 'MetadataRegistry.KnownKeys', 'CreateRuleCompiler()']:
    if key not in facade:
        issues.append(f'Composition missing contract: {key}')
if not tests.exists() or not {'MissingPhotoDateFallsBackToFileModifiedUtc',
                              'BuilderUsesRealMetadataAndPreservesLocalDateAndExtension',
                              'MissingRequiredTagWithoutFallbackBlocksPreview'}.issubset(set(re.findall(r'\b\w+(?=\()', tests.read_text(encoding='utf-8')))):
    issues.append('M3 builder C# tests missing')

print('M3 BUILDER SOURCE CHECK:', 'FAIL' if issues else 'PASS')
for issue in issues:
    print('FAIL:', issue)
print('NOTE: The source check does not compile C# or execute WPF. Run Windows .NET validation.')
sys.exit(bool(issues))
