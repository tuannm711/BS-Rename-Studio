"""Static v1.5 source gate (not a substitute for C# xUnit or Windows build).

Uses only standard-library Python. Verifies policy wiring, XML parsing of WPF and
constructs representative OOXML parts for fixture sanity, without executing C#.
"""
from pathlib import Path
import xml.etree.ElementTree as ET
import io, zipfile
ROOT=Path(__file__).resolve().parents[2]
read=lambda relative:(ROOT/relative).read_text(encoding='utf-8')
checks={
    'default cached formulas opt-out': 'bool AllowCachedFormulaValues = false' in read('src/SmartRename.Domain/TabularModels.cs'),
    'importer fails closed before cached values': 'formula is not null && !allowCachedFormulaValues' in read('src/SmartRename.Mapping/XlsxTableImportService.cs'),
    'cache explicitly opt-in': 'options.AllowCachedFormulaValues' in read('src/SmartRename.Mapping/XlsxTableImportService.cs'),
    'missing cache rejected': 'formula is not null && value is null' in read('src/SmartRename.Mapping/XlsxTableImportService.cs'),
    'workbook archive checked': read('src/SmartRename.Mapping/XlsxTableImportService.cs').count('ValidateArchive(archive);')==2,
    'OOXML duplicate parts rejected': 'Duplicate OOXML archive part' in read('src/SmartRename.Mapping/XlsxTableImportService.cs'),
    'row ordering checked': 'line <= previousLine' in read('src/SmartRename.Mapping/XlsxTableImportService.cs'),
    'duplicate cell checked': '!seenColumns.Add(col)' in read('src/SmartRename.Mapping/XlsxTableImportService.cs'),
    'WPF explicitly prompts trust': 'MappingAllowCachedFormulaValues' in read('src/SmartRename.Desktop/MainWindow.xaml'),
    'WPF trust switch invalidates imported table': '_importedTable = null;' in read('src/SmartRename.Desktop/ViewModels/WorkspaceMappingViewModel.cs') and 'AllowCachedFormulaValues: MappingAllowCachedFormulaValues' in read('src/SmartRename.Desktop/ViewModels/WorkspaceMappingViewModel.cs'),
    'xUnit formula tests created': 'CachedFormulaIsRejectedByDefaultEvenIfValueIsPresent' in read('tests/SmartRename.UnitTests/M4FormulaSafetyTests.cs'),
    'Windows runner includes new gate': "'verify_m4_formula_safety.py'" in read('build/scripts/verify-current-windows.ps1'),
}
ET.parse(ROOT/'src/SmartRename.Desktop/MainWindow.xaml')
# Sample fixture validity, not C# behavior proof.
parts={
'xl/workbook.xml':'<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"/>',
'xl/worksheets/sheet1.xml':'<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData><row r="1"><c r="A1"><f>1+1</f><v>2</v></c></row></sheetData></worksheet>'}
mem=io.BytesIO()
with zipfile.ZipFile(mem,'w',zipfile.ZIP_DEFLATED) as z:
    for p,b in parts.items():z.writestr(p,b)
with zipfile.ZipFile(io.BytesIO(mem.getvalue())) as z:
    for p in parts:ET.fromstring(z.read(p))
checks['OOXML fixture XML is well-formed']=True
for k,v in checks.items():print(('PASS' if v else 'FAIL')+': '+k)
assert all(checks.values()), 'M4 v1.5 source gate failed'
print(f'M4 v1.5 STATIC SOURCE CHECK PASS ({len(checks)} checks). .NET execution NOT performed.')
