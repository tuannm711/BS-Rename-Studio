#!/usr/bin/env python3
"""Static source checks for v2.2; DOES NOT build C# or prove runtime behavior."""
from pathlib import Path
import re, sys
root = Path(__file__).resolve().parents[2]
def read(path): return (root / path).read_text(encoding='utf-8')
decorator=read('src/SmartRename.Windows/WindowsIdentityCapturingScanner.cs')
reader=read('src/SmartRename.Windows/WindowsHandleIdentityReader.cs')
audit=read('src/SmartRename.Filesystem/ReadOnlyFileIdentityAuditService.cs')
composition=read('src/SmartRename.Windows/WindowsWorkspaceComposition.cs')
repository=read('src/SmartRename.Persistence/SqliteWorkspaceRepository.cs')
tests=read('tests/SmartRename.UnitTests/M5ScanIdentityTests.cs')
audit_tests=read('tests/SmartRename.UnitTests/M5FileIdentityAuditTests.cs')
checks={
 'scan enrichment is an IFileScanner, not execution service': 'class WindowsIdentityCapturingScanner : IFileScanner' in decorator and 'IWindowsFileIdentityReader' in decorator,
 'read-only scanner composition': 'new WindowsIdentityCapturingScanner(new SafeFileScanner(), new WindowsHandleIdentityReader())' in composition,
 'captures only two agreeing read-attributes-only observations': all(x in decorator for x in ('first = await _reader.ObserveAsync', 'second = await _reader.ObserveAsync','Consistent(descriptor, first)', 'Consistent(descriptor, second)', 'Same(first, second)')),
 'drops stale/unverified IDs on scan': 'FileSystemIdentity = null' in decorator and 'FileSystemIdentity = first.Identity!.StableDisplay' in decorator,
 'reparse points never promoted': 'if (!entry.IsReparsePoint)' in decorator and '!observed.IsReparsePoint' in decorator,
 'source file type and stats match scan': all(x in decorator for x in ('observed.IsDirectory == descriptor.IsDirectory','descriptor.SizeBytes == observed.SizeBytes','descriptor.LastWriteUtc == observed.LastWriteUtc')),
 'cancel cooperatively': 'WithCancellation(cancellationToken)' in decorator and 'cancellationToken.ThrowIfCancellationRequested()' in decorator,
 'SQLite workspace stores complete FileEntry JSON': 'JsonSerializer.Serialize(entry)' in repository and 'JsonSerializer.Deserialize<FileEntry>' in repository,
 'new or unsupported native IDs are not valid': all(x in reader for x in ('WindowsIdentityStatus.Unsupported','id.IdLow == 0 && id.IdHigh == 0', 'FailureKind: "ZeroFileId"')),
 'correct one-byte Windows BOOLEAN fields': 'public byte DeletePending;' in reader and 'public byte Directory;' in reader and '[MarshalAs(UnmanagedType.Bool)] public bool Directory' not in reader,
 'audit refuses missing scan baseline': 'M5_IDENTITY_SCAN_BASELINE_MISSING' in audit and 'string.IsNullOrWhiteSpace(entry.Descriptor.FileSystemIdentity)' in audit,
 'audit refuses changed scan baseline': 'M5_IDENTITY_SCAN_ID_CHANGED' in audit,
 'read-only contract remains intact': not re.search(r'\b(?:File|Directory)\s*\.\s*(?:Move|Copy|Delete|Write|Replace|Create|OpenWrite)\s*\(', decorator+audit),
 'unit tests exercise stable/changing/unsupported/cancelled Windows scan': all(x in tests for x in ('StableWindowsIdentity_', 'ChangedIdBetweenTwoHandleReads_', 'ReparseOrUnavailable_', 'ChangedFileProperties_', 'Cancellation_', 'NativeCaptureOnWindows_')),
 'audit tests cover missing baseline': 'MissingScanBaseline_IsBlockedEvenWhenHandleAuditLooksValid' in audit_tests,
 'ADR clarifies not an execution authorization': 'NO execution authorization' in read('docs/architecture/adr/ADR-028-workspace-scan-windows-file-identity.md'),
}
for label, ok in checks.items(): print(f"{'PASS' if ok else 'FAIL'}: {label}")
print(f'v2.2 structural checks: {sum(checks.values())}/{len(checks)} (NOT a .NET compile/runtime result)')
sys.exit(0 if all(checks.values()) else 1)
