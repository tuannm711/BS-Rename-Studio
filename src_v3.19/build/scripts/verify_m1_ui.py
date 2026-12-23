#!/usr/bin/env python3
"""Source/XAML consistency checks for M1 candidate UI. Not a Windows build."""
from pathlib import Path
import re
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parents[2]
view = root / 'src/SmartRename.Desktop/MainWindow.xaml'
x = ET.parse(view).getroot()
ns = {'w': 'http://schemas.microsoft.com/winfx/2006/xaml/presentation'}
tabs = x.findall('.//w:TabItem', ns)
expected = ['Quick Rename', 'Advanced Rename', 'Metadata Explorer', 'Metadata Rule Builder',
            'Excel/CSV Mapping', 'Presets', 'History & Recovery', 'Settings']
actual = [tab.attrib.get('Header') for tab in tabs]
assert actual == expected, f'tab mismatch: {actual}'
grid = x.find('.//w:DataGrid', ns)
assert grid is not None, 'Missing workspace list'
assert grid.attrib.get('IsReadOnly') == 'True', 'Read-only safety regression'
assert grid.attrib.get('EnableRowVirtualization') == 'True', 'Row virtualization required'
assert '{Binding Files}' == grid.attrib.get('ItemsSource'), 'Workspace grid not bound'
assert grid.find('.//w:DataGridTextColumn', ns) is not None
code = (root / 'src/SmartRename.Desktop/MainWindow.xaml.cs').read_text(encoding='utf-8')
view_model = (root / 'src/SmartRename.Desktop/ViewModels/WorkspaceViewModel.cs').read_text(encoding='utf-8')
service = (root / 'src/SmartRename.Application/WorkspaceCoordinator.cs').read_text(encoding='utf-8')
assert 'WindowsWorkspaceComposition.CreateDefault()' in code
for name in ['ImportAsync', 'OpenWorkspaceAsync', 'RescanAsync', 'ApplyFilterAsync', 'MovePageAsync', 'Cancel']:
    assert name in view_model, f'missing UI operation {name}'
for forbidden in [r'\bFile\.Move\s*\(', r'\bFile\.Delete\s*\(', r'\bDirectory\.Delete\s*\(']:
    assert not re.search(forbidden, code + view_model + service), f'unsafe mutation {forbidden}'
print('M1 UI STATIC GATE: PASS (8 tabs, bound paged list, virtualization, actions, no direct file mutations)')
print('NOTE: This does not verify XAML compilation, interactive Windows behavior, or tests.')
