#!/usr/bin/env python3
"""Supplemental source/XAML policy check; C# compilation still required on Windows."""
from pathlib import Path
import xml.etree.ElementTree as ET
import sys
root=Path(__file__).resolve().parents[2]
checks={
    'src/SmartRename.Application/TableContracts.cs':['IManualTableMappingService','ITableNameTemplateService','ITableSheetCatalogService','ExportXlsxAsync'],
    'src/SmartRename.Mapping/SafeXlsxMappingReport.cs':['ZipArchive','inlineStr','FileMode.CreateNew','WriteString','ct.ThrowIfCancellationRequested'],
    'src/SmartRename.Mapping/ManualTableMappingService.cs':['selectedRelativePaths','FileItemId','MAPPING_DUPLICATE','Path.IsPathRooted','IsReparsePoint'],
    'src/SmartRename.Mapping/TableMetadataTemplateService.cs':['Table.','new MetadataPolicy(PermitGps: false)','MAPPING_TEMPLATE_FAILED','Exif.GPS','ApplyTemplateAsync'],
    'src/SmartRename.Mapping/XlsxTableImportService.cs':['ListSheetNamesAsync','ReadXml'],
    'src/SmartRename.Desktop/ViewModels/WorkspaceMappingViewModel.cs':['MappingManualRow','MappingNameTemplate','PreviewTableTemplateAsync','MappingSheetName'],
    'tests/SmartRename.UnitTests/M4ExtendedMappingTests.cs':['XlsxReportIsValidPackageWithLiteralFormulaAndLeadingZero','ManualMappingRejectsTwoRowsSelectingOneFile','MissingMetadataFallbackUsesFilesystemDateWithoutGuessing'],
}
issues=[]
for name,terms in checks.items():
    p=root/name
    if not p.exists(): issues.append(f'missing {name}');continue
    src=p.read_text(encoding='utf-8')
    for term in terms:
        if term not in src:issues.append(f'{name}: missing {term}')
try:
    xaml=ET.parse(root/'src/SmartRename.Desktop/MainWindow.xaml').getroot()
    cs=(root/'src/SmartRename.Desktop/MainWindow.xaml.cs').read_text(encoding='utf8')
    for handler in ('MappingImport_Click','MappingImportSelected_Click','MappingManual_Click','MappingTemplate_Click','MappingExport_Click'):
        if not any(e.attrib.get('Click')==handler for e in xaml.iter()):issues.append(f'XAML handler {handler} missing')
        if handler not in cs:issues.append(f'C# handler {handler} missing')
except Exception as e:issues.append(str(e))
for project in root.glob('src/*/*.csproj'):
    try:ET.parse(project)
    except Exception as e:issues.append(f'{project.name}: {e}')
for name in ('SafeXlsxMappingReport.cs','ManualTableMappingService.cs','TableMetadataTemplateService.cs'):
    src=(root/'src/SmartRename.Mapping'/name).read_text(encoding='utf8')
    if 'File.Move(' in src or 'File.Copy(' in src:issues.append(f'{name}: unexpected filesystem mutation')
print('M4 v1.3 EXTENDED STATIC GATE:', 'FAIL' if issues else 'PASS')
for item in issues:print('FAIL:',item)
print('LIMIT: text/XML checks only, NOT a C# build, .NET xUnit or Windows WPF smoke.')
sys.exit(bool(issues))
