#!/usr/bin/env python3
"""v2.3 source policy checks; cannot establish compile/runtime safety."""
import re, sys
from pathlib import Path
root=Path(__file__).resolve().parents[2]
def read(path): return (root/path).read_text(encoding='utf-8')
p=read('src/SmartRename.Windows/WindowsHandleBoundRenamePrimitive.cs')
t=read('tests/SmartRename.UnitTests/M5HandleRenamePrimitiveTests.cs')
a=read('docs/architecture/adr/ADR-029-unwired-handle-bound-no-overwrite-primitive.md')
uses=[]
for path in (root/'src').rglob('*.cs'):
    if path.name != 'WindowsHandleBoundRenamePrimitive.cs' and 'WindowsHandleBoundRenamePrimitive' in path.read_text(encoding='utf-8'):
        uses.append(str(path.relative_to(root)))
checks={
    'primitive is internal and explicitly unwired': 'internal sealed class WindowsHandleBoundRenamePrimitive' in p and not uses,
    'no registration for internal primitive': 'WindowsHandleBoundRenamePrimitive' not in read('src/SmartRename.Application/ServiceRegistration.cs'),
    'no File.Move/MoveFileEx replacement fallback in primitive': not re.search(r'\b(?:File\.Move|MoveFileEx|MoveFile|File\.Replace)\s*\(',p),
    'source opened with DELETE and READ_ATTRIBUTES': 'Delete | ReadAttributes' in p,
    'handle remains open and denies share delete': 'using var handle = CreateFile(' in p and 'ShareReadWrite' in p and 'FileShareDelete' not in p,
    'GetFileInformationByHandleEx verifies identity from same handle': 'GetIdentity(handle, FileIdInfo' in p and 'observed != expectedIdentity' in p,
    'source reparse point and directory rejected': 'ReparseAttribute | DirectoryAttribute' in p,
    'no replacement flag and explicit FileRenameInfo': 'Marshal.WriteInt32(buffer, 0, 0)' in p and 'RenameByHandle(handle, FileRenameInfo' in p,
    'Unicode byte length/struct offsets': 'Encoding.Unicode.GetBytes(targetPath)' in p and 'Marshal.OffsetOf<RenameBufferLayout>' in p and 'FileNameLength' in p,
    'paths canonical local and same directory': 'CanonicalLocalPath(sourcePath)' in p and 'CanonicalLocalPath(targetPath)' in p and 'Path.GetDirectoryName(sourcePath)' in p,
    'blocks invalid, ADS, and reserved names': 'SafeWindowsFileName' in p and 'COM' in p and 'LPT' in p and 'ReservedAndStreamTargets_AreRejected' in t,
    'ancestor reparse guards': p.count('SafeParentChain(sourcePath)') >= 2,
    'Windows and cancellation gates': 'OperatingSystem.IsWindows()' in p and 'cancellationToken.ThrowIfCancellationRequested()' in p,
    'tests use temporary GUID sandbox': 'Path.GetTempPath()' in t and 'Guid.NewGuid().ToString("N")' in t,
    'tests cover occupied, changed-ID, Unicode, no-op, cross-directory': all(x in t for x in ('ExistingTarget_IsNotOverwritten','MismatchingFileId_LeavesSourceAndTargetUntouched','UnicodeSameDirectoryRename_PreservesFileContent','NoChange_LeavesFileUntouched','DifferentDirectory_IsRejectedWithoutMutation','ReplacedSourceSinceScan_IsRejected')),
    'ADR explicitly prohibits UI/CLI wiring': 'registered or consumed by Application, Desktop or CLI' in a and 'No durable' in a,
    'Windows build script runs this gate': 'verify_m5_handle_primitive.py' in read('build/scripts/verify-current-windows.ps1'),
}
for desc, result in checks.items(): print(f"{'PASS' if result else 'FAIL'}: {desc}")
print(f"v2.3 static policy checks: {sum(checks.values())}/{len(checks)} (NOT .NET build/runtime proof)")
sys.exit(0 if all(checks.values()) else 1)
