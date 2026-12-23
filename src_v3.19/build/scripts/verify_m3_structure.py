#!/usr/bin/env python3
"""M3 source/metadata fixture checks, not a C# compiler."""
from pathlib import Path
import json
import subprocess
import shutil
import tempfile
import zipfile
import xml.etree.ElementTree as ET
from io import BytesIO
root = Path(__file__).resolve().parents[2]
required = {
    'src/SmartRename.Metadata/NormalizedMetadataService.cs': ('class NormalizedMetadataService', 'PermitGps', 'MetadataRegistry.Version', 'SemaphoreSlim'),
    'src/SmartRename.Metadata/ToolProcessRunner.cs': ('ProcessStartInfo', 'ArgumentList', 'Kill(entireProcessTree: true)'),
    'src/SmartRename.Metadata.ExifTool/ExifToolMetadataProvider.cs': ('class ExifToolMetadataProvider', 'ParseJson', 'OffsetTimeOriginal'),
    'src/SmartRename.Metadata.Ffprobe/FfprobeMetadataProvider.cs': ('class FfprobeMetadataProvider', 'ParseJson', 'avg_frame_rate'),
    'src/SmartRename.Metadata.Documents/OfficeMetadataProvider.cs': ('class OfficeMetadataProvider', 'ParseCoreXml', 'DtdProcessing.Prohibit'),
    'src/SmartRename.Windows/WindowsWorkspaceComposition.cs': ('CreateMetadata()', 'CreatePreview(IMetadataService?'),
    'src/SmartRename.Desktop/MainWindow.xaml': ('MetadataRows', 'InspectMetadata_Click'),
    'tests/SmartRename.UnitTests/M3MetadataTests.cs': ('ExifDateWithoutOffset', 'FfprobeSelectsActualVideo', 'OfficeReadsCoreProperties'),
}
issues=[]
for filename, tokens in required.items():
    p=root/filename
    if not p.exists(): issues.append(f'missing {filename}');continue
    body=p.read_text(encoding='utf8')
    for token in tokens:
        if token not in body: issues.append(f'{filename} missing {token}')
xml=ET.parse(root/'src/SmartRename.Desktop/MainWindow.xaml')
if not any(n.attrib.get('Header')=='Metadata Explorer' for n in xml.iter()): issues.append('missing Metadata Explorer tab')
if shutil.which('ffprobe') and shutil.which('ffmpeg'):
    with tempfile.TemporaryDirectory() as temp:
        wav=Path(temp)/'Sóng thử.wav'
        completed=subprocess.run(['ffmpeg','-nostdin','-loglevel','error','-f','lavfi','-i','sine=frequency=1000:duration=0.2','-c:a','pcm_s16le',str(wav)],capture_output=True,text=True,timeout=30)
        if completed.returncode: issues.append('ffmpeg fixture failed: '+completed.stderr)
        else:
            parsed=subprocess.run(['ffprobe','-v','error','-show_format','-show_streams','-of','json','-i',str(wav)],capture_output=True,text=True,timeout=30)
            if parsed.returncode: issues.append('ffprobe fixture failed: '+parsed.stderr)
            else:
                data=json.loads(parsed.stdout)
                assert any(s.get('codec_type')=='audio' for s in data['streams'])
                print('External ffprobe JSON fixture: PASS (actual WAV generated and inspected)')
else: print('External ffprobe fixture: SKIPPED (ffmpeg or ffprobe unavailable)')
# Exercise standard OOXML core-properties ZIP structure with Unicode text; C# reader tests remain unrun.
with tempfile.TemporaryDirectory() as temp:
    filename=Path(temp)/'Thử nghiệm.docx'
    xmltext=('<?xml version="1.0" encoding="utf-8"?>'
        '<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" '
        'xmlns:dc="http://purl.org/dc/elements/1.1/">'
        '<dc:creator>Nguyễn An</dc:creator></cp:coreProperties>')
    with zipfile.ZipFile(filename,'w') as zf: zf.writestr('docProps/core.xml',xmltext)
    with zipfile.ZipFile(filename) as zf:
        props=ET.fromstring(zf.read('docProps/core.xml'))
        assert props.find('{http://purl.org/dc/elements/1.1/}creator').text=='Nguyễn An'
    print('OOXML metadata ZIP fixture: PASS (Unicode core.xml)')
# No ExifTool installed here; provider parser has authored xUnit fixtures, requires dotnet test.
print('M3 STATIC/EXTERNAL TOOL CHECK:', 'FAIL' if issues else 'PASS')
for issue in issues:print('FAIL:',issue)
print('NOTE: ExifTool, .NET xUnit and Windows WPF runtime are NOT verified by this script.')
raise SystemExit(bool(issues))
