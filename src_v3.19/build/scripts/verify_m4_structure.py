#!/usr/bin/env python3
"""M4 independent static structural checks. Does NOT run C# importer or WPF."""
from pathlib import Path
import subprocess
import sys
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parents[2]
checks = {
    'src/SmartRename.Domain/TabularModels.cs': ['TableImportOptions', 'TableMappingOptions', 'TableMappingResult', 'TableMatchMode'],
    'src/SmartRename.Application/TableContracts.cs': ['ITableImportService', 'ITableMappingService', 'ITableReportExportService'],
    'src/SmartRename.Mapping/CsvTableImportService.cs': ['StreamReader', 'SHA256.HashDataAsync', 'DecoderFallback.ExceptionFallback', 'inQuotes', 'MaxColumns'],
    'src/SmartRename.Mapping/XlsxTableImportService.cs': ['ZipArchive', 'DtdProcessing.Prohibit', 'sharedStrings.xml', 'formatCode', 'Formula cell has no cached value'],
    'src/SmartRename.Mapping/ExactTableMappingService.cs': ['MappingMatchStatus.Ambiguous','MappingMatchStatus.Duplicate','FileItemId', 'TableMatchMode.NameAndParent'],
    'src/SmartRename.Mapping/SafeCsvMappingReport.cs': ['FileMode.CreateNew', 'SafeField', 'UTF8Encoding(true)'],
    'src/SmartRename.Desktop/ViewModels/WorkspaceMappingViewModel.cs': ['ImportTableAsync', 'ResolveTableMappingAsync', 'ExportTableMappingAsync','MappingRows'],
    'src/SmartRename.Windows/WindowsWorkspaceComposition.cs': ['CreateTableImporter', 'CreateTableMapper', 'CreateTableExporter'],
    'tests/SmartRename.UnitTests/M4TableMappingTests.cs': ['NameOnlyCollisionBlocksAllCandidates','DuplicateRowsRejectOneToMany','LeadingZerosAndVietnameseUnicodeArePreserved','SpreadsheetFormulaInjectionIsNeutralized','XlsxReadKeepsDisplayLeadingZerosAndNeverRunsMacros'],
}
issues=[]
for file,tokens in checks.items():
    target=root/file
    if not target.is_file(): issues.append(f'Missing {file}'); continue
    body=target.read_text(encoding='utf8')
    for token in tokens:
        if token not in body: issues.append(f'{file}: token {token!r} not found')
try:
    e=ET.parse(root/'src/SmartRename.Desktop/MainWindow.xaml').getroot()
    if not any(t.attrib.get('Header')=='Excel/CSV Mapping' for t in e.iter()):issues.append('Mapping tab missing')
    for action in ['MappingImport_Click','MappingResolve_Click','MappingExport_Click']:
        if not any(n.attrib.get('Click')==action for n in e.iter()):issues.append(action+' missing in XAML')
except Exception as ex:issues.append(str(ex))
for project in root.glob('src/*/*.csproj'):
    try:ET.parse(project)
    except Exception as ex:issues.append(f'{project.name}: {ex}')
print('M4 STRUCTURAL CHECK:', 'FAIL' if issues else 'PASS')
for issue in issues:print('FAIL:',issue)
print('WARNING: C# import/mapping/export logic and WPF interaction NOT executed by this script.')
sys.exit(bool(issues))
