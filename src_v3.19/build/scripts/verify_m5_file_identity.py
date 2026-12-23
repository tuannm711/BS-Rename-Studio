#!/usr/bin/env python3
"""Static source-contract checks only; never claims C# correctness or Windows execution."""
from pathlib import Path
import re
import sys
import xml.etree.ElementTree as ET

root = Path(__file__).resolve().parents[2]
read = lambda p: (root / p).read_text(encoding='utf-8')
domain = read('src/SmartRename.Domain/WindowsFileIdentityModels.cs')
contracts = read('src/SmartRename.Application/Contracts.cs')
native = read('src/SmartRename.Windows/WindowsHandleIdentityReader.cs')
audit = read('src/SmartRename.Filesystem/ReadOnlyFileIdentityAuditService.cs')
tests = read('tests/SmartRename.UnitTests/M5FileIdentityAuditTests.cs')
composition = read('src/SmartRename.Windows/WindowsWorkspaceComposition.cs')
csproj = ET.parse(root / 'tests/SmartRename.UnitTests/SmartRename.UnitTests.csproj')
refs = [x.attrib.get('Include','') for x in csproj.findall('.//ProjectReference')]
checks = {
 'domain file identity includes volume and 128-bit ID': all(x in domain for x in ('VolumeSerialNumber', 'FileId128Hex', 'WindowsIdentityStatus', 'ReadOnlyFileIdentityAudit')),
 'new read-only interfaces': all(x in contracts for x in ('IWindowsFileIdentityReader', 'IReadOnlyFileIdentityAuditService')),
 'native OPEN_EXISTING only, no delete access': all(x in native for x in ('OpenExisting = 3', 'FileReadAttributes = 0x0080', 'OpenReparsePoint', 'BackupSemantics', 'FileShareAll')),
 'native 128-bit identity API': all(x in native for x in ('GetFileInformationByHandleEx', 'FileIdInfo = 18', 'IdLow', 'IdHigh', 'VolumeSerialNumber')),
 'native reads attribute tag and handle stat': all(x in native for x in ('GetTagInfo', 'GetBasicInfo', 'GetStandardInfo', 'AttributeReparsePoint', 'FileAttributeTagInfo = 9')),
 'non-windows unsupported fail-closed': 'if (!OperatingSystem.IsWindows())' in native and 'WindowsIdentityStatus.Unsupported' in native,
 'no Win32 mutation functions': not re.search(r'\b(?:MoveFile(?:Ex)?|ReplaceFile|SetFileInformationByHandle|DeleteFile|CopyFile|WriteFile|RemoveDirectory|CreateDirectory)\b', native),
 'no filesystem write methods in audit': not re.search(r'\b(?:File|Directory)\s*\.\s*(?:Move|Copy|Delete|Write|Replace|Create|OpenWrite)\s*\(', audit),
 'audit rechecks exact schedule and preflight': all(x in audit for x in ('_scheduler.Build', 'M5_IDENTITY_STALE_SCHEDULE', '_preflight.InspectAsync', 'M5_IDENTITY_STALE_PREFLIGHT')),
 'audit checks source stability and target occupant': all(x in audit for x in ('M5_IDENTITY_CHANGED_DURING_AUDIT', 'M5_IDENTITY_TARGET_OCCUPIED', 'M5_IDENTITY_CASE_ALIAS', 'M5_IDENTITY_UNSAFE_PARENT', 'M5_IDENTITY_TARGET_CHANGED_DURING_AUDIT')),
 'identity not execution authorization': 'CanContinueToExecutionDesign' in domain and 'ApprovedOperationPlan' not in audit,
 'Windows composition factory': 'CreateReadOnlyIdentityAudit' in composition and 'WindowsHandleIdentityReader' in composition,
 'unit tests reference Windows adapter': any('SmartRename.Windows.csproj' in x for x in refs),
 'unit tests cover critical cases': all(x in tests for x in ('UnexpectedNewTargetOccupant_', 'Swap_ExpectedTargetFileIds_', 'ScanIdentityMismatch_', 'ReparseParent_', 'IdentityChangesBetweenTwoReads_', 'CaseOnlyAliasDifferentIdentity_', 'ModifiedPreflight_', 'AlteredSchedule_', 'NativeReaderOnWindows_', 'TargetAppearsDuringAudit_')),
 'release doc explicitly unverified': 'NOT BUILT' in read('docs/work-tracking/m5-identity-v2.1-progress.md'),
}
for label,ok in checks.items():
    print(f"{'PASS' if ok else 'FAIL'}: {label}")
print(f'File identity source checks: {sum(checks.values())}/{len(checks)}; not a .NET compile/test result.')
if not all(checks.values()): sys.exit(1)
