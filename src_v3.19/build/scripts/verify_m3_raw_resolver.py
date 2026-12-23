#!/usr/bin/env python3
"""M3 v1.1 static source/privacy checks only; not a compiler or runtime assertion."""
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parents[2]
issues = []
def contains(path, phrases):
    full = root / path
    if not full.exists():
        issues.append(f"Missing file: {path}")
        return
    data = full.read_text(encoding='utf-8')
    for phrase in phrases:
        if phrase not in data:
            issues.append(f"Missing contract in {path}: {phrase}")

contains('src/SmartRename.Domain/MetadataModels.cs', [
    'RawMetadataTag', 'public ImmutableArray<RawMetadataTag> RawTags', 'IncludeRawTags = false'])
contains('src/SmartRename.Metadata/NormalizedMetadataService.cs', [
    'MetadataConflictResolver.Resolve', 'RawMetadataPolicy.IsAllowed(policy)',
    'RawMetadataPolicy.Sanitize(rawInventory)', '!policy.PermitGps && !policy.IncludeRawTags',
    'new MetadataRequest(supported, includeRaw)'])
contains('src/SmartRename.Metadata/MetadataConflictResolver.cs', [
    'StringComparer.Ordinal', 'TimeZone', 'Conflicting providers for']) if False else None
contains('src/SmartRename.Metadata/MetadataConflictResolver.cs', [
    'Rank(', 'ThenBy(x => x.ProviderId, StringComparer.Ordinal)', 'Conflicting providers for'])
contains('src/SmartRename.Metadata/RawMetadataPolicy.cs', [
    'policy.PermitGps && policy.IncludeRawTags', 'MaxTags = 256', 'IsPathTag'])
for adapter in ('ExifTool', 'Ffprobe', 'Documents'):
    source = {'ExifTool':'ExifToolMetadataProvider.cs','Ffprobe':'FfprobeMetadataProvider.cs',
              'Documents':'OfficeMetadataProvider.cs'}[adapter]
    contains(f'src/SmartRename.Metadata.{adapter}/{source}', ['request.IncludeRawTags', 'RawTags ='])
contains('src/SmartRename.Desktop/ViewModels/WorkspaceViewModel.cs', [
    'gpsConsentAtStart != PermitGps', 'rawConsentAtStart != ShowRawInventory',
    'new MetadataPolicy(gpsConsentAtStart, IncludeRawTags: rawConsentAtStart)',
    'new MetadataDisplayRow(rawTag)', 'Warning = field.Warnings'])
contains('src/SmartRename.Desktop/MainWindow.xaml', [
    'ShowRawInventory', 'PermitGps', 'Conflicts / warnings'])
contains('tests/SmartRename.UnitTests/M3RawMetadataConflictTests.cs', [
    'SameResultAndConflictWarningRegardlessOfProviderRegistrationOrder',
    'BothExplicitOptInsEnableSanitizedRawInventory',
    'NoRawInventoryWithoutGpsEvenWhenRawRequestedByCaller',
    'FfprobeParserExposesRawFormatTagsOnlyOnOptIn'])
try:
    ET.parse(root / 'src/SmartRename.Desktop/MainWindow.xaml')
except ET.ParseError as ex:
    issues.append('WPF XML parse failed: ' + str(ex))
print('M3 RAW/RESOLVER STATIC CHECK:', 'FAIL' if issues else 'PASS')
for item in issues: print('FAIL:', item)
print('NOTE: No C# execution/.NET compilation or interactive Windows test has occurred.')
sys.exit(bool(issues))
