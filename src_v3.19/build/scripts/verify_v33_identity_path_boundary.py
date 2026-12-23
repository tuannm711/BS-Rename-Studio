#!/usr/bin/env python3
"""Checks M5 v3.3 read-only path-namespace policy. NOT a C# runtime/Win32 test."""
from pathlib import Path
import argparse, sys


def audit(text: str, tests: str, ci: str) -> dict[str, bool]:
    body = text.split('private static bool IsCanonical(', 1)[1].split('private static bool IsDosDeviceAlias(', 1)[0]
    device = text.split('private static bool IsDosDeviceAlias(', 1)[1]
    return {
        'identity reader checks drive-letter root': "char.IsAsciiLetter(path[0])" in body and "path[1] != ':'" in body and "path[2] != '\\\\'" in body,
        'rejects alternate data streams': "path.IndexOf(':', 2) >= 0" in body,
        'rejects mixed slash and empty path segments': "path.Contains('/')" in body and "c.Length == 0" in body,
        'rejects dot and trailing normalized segments': 'c is "." or ".."' in body and "c.EndsWith(' ')" in body and "c.EndsWith('.')" in body,
        'rejects reserved device components': 'IsDosDeviceAlias(c)' in body and all(x in device for x in ('CONIN$', 'CONOUT$', 'COM', 'LPT', '¹', '²', '³')),
        'requires canonical absolute path': 'Path.IsPathFullyQualified(path)' in body and 'Path.GetFullPath(path)' in body,
        'still explicitly permits local volume root': 'if (path.Length > 3)' in body,
        'Windows xUnit includes unsafe and positive probe cases': all(x in tests for x in ('NativeObserverRejectsUnsafePathNamespace_', 'NativeObserverStillSupportsOrdinaryLocalPathAndDriveRoot', 'NonCanonicalPath', 'COM¹', 'file.txt:metadata')),
        'CI executes new static guard': 'verify_v33_identity_path_boundary.py' in ci,
        'identity reader stays read-only': 'SetFileInformationByHandle' not in text and 'File.Move(' not in text,
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('--root', type=Path, default=Path(__file__).resolve().parents[2])
    args=parser.parse_args()
    root=args.root.resolve()
    r=lambda p: (root/p).read_text(encoding='utf-8')
    try:
        result=audit(r('src/SmartRename.Windows/WindowsHandleIdentityReader.cs'),
                     r('tests/SmartRename.UnitTests/M5FileIdentityAuditTests.cs'),
                     r('build/scripts/verify-current-windows.ps1'))
    except (OSError, ValueError, IndexError) as error:
        print('FAIL: unable to audit sources:',error)
        return 1
    for name, ok in result.items():
        print(('PASS' if ok else 'FAIL')+': '+name)
    print(f'{sum(result.values())}/{len(result)} static conditions. NO C# build/runtime evidence.')
    return 0 if all(result.values()) else 1

if __name__=='__main__': sys.exit(main())
