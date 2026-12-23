#!/usr/bin/env python3
"""Static regression gate for Windows rename primitive invariants.

This check inspects source and authored tests; it cannot compile C# or replace
Windows xUnit/Win32 integration testing. It deliberately fails closed if a
critical device-name or no-overwrite guard disappears.
"""
from __future__ import annotations
import argparse
from pathlib import Path
import sys


def checks(root: Path) -> dict[str, bool]:
    source = (root / 'src/SmartRename.Windows/WindowsHandleBoundRenamePrimitive.cs').read_text(encoding='utf-8')
    tests = (root / 'tests/SmartRename.UnitTests/M5HandleRenamePrimitiveTests.cs').read_text(encoding='utf-8')
    rules = (root / 'src/SmartRename.Rules/DeterministicPreviewService.cs').read_text(encoding='utf-8')
    mapping = (root / 'src/SmartRename.Mapping/ManualTableMappingService.cs').read_text(encoding='utf-8')
    auto_mapping = (root / 'src/SmartRename.Mapping/ExactTableMappingService.cs').read_text(encoding='utf-8')
    method = source.split('private static bool SafeWindowsFileName(',1)[1].split('private static bool SafeParentChain(',1)[0]
    other_calls = [str(p.relative_to(root)) for p in (root / 'src').rglob('*.cs')
                   if p.name != 'WindowsHandleBoundRenamePrimitive.cs' and
                   'WindowsHandleBoundRenamePrimitive' in p.read_text(encoding='utf-8')]
    return {
        'Win32 primitive explicitly blocks both console-device aliases':
            all(f'"{name}"' in method for name in ('CONIN$', 'CONOUT$')),
        'all preview/mapping paths explicitly block both aliases':
            all(f'"{name}"' in part for name in ('CONIN$', 'CONOUT$') for part in (rules, mapping, auto_mapping)),
        'native primitive rejects Win32 control/ADS names':
            'ch <' in method and '<>:\\"/\\\\|?*' in method and 'stem' in method,
        'no-replace semantics retained':
            'Marshal.WriteInt32(buffer, 0, 0)' in source and
            'RenameByHandle(handle, FileRenameInfo' in source and
            'File.Move(' not in source and 'MoveFileEx(' not in source,
        'handle-bound identity check retained':
            'GetIdentity(handle, FileIdInfo' in source and
            'observed != expectedIdentity' in source and
            'using var handle = CreateFile(' in source,
        'source/target same-directory and ancestry checks retained':
            'CanonicalLocalPath(sourcePath)' in source and
            'CanonicalLocalPath(targetPath)' in source and
            source.count('SafeParentChain(sourcePath)') >= 2,
        'interop buffer regression test present':
            'RenameNativeBufferLayout_MatchesX64Win32FileRenameInfo' in tests and
            all(f'layout, "{field}"' in tests for field in ('RootDirectory', 'FileNameLength', 'FirstFileNameChar')),
        'device names tested without native OS call':
            'Win32DeviceNamesAndAlternateStreams_AreRejectedByNativeGate' in tests and
            'Win32SafeNormalFileNames_RemainAllowedByNativeGate' in tests and
            all(f'[InlineData("{name}")]' in tests for name in ('CONIN$', 'CONOUT$', 'conin$.txt')),
        'primitive remains unwired from production UI/CLI and DI': not other_calls,
    }


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument('--root', type=Path, default=Path(__file__).resolve().parents[2])
    args = parser.parse_args(argv)
    try:
        result = checks(args.root.resolve())
    except (OSError, IndexError, ValueError) as exc:
        print(f'FAIL: unavailable or malformed source: {exc}')
        return 1
    for name, good in result.items():
        print(f'{"PASS" if good else "FAIL"}: {name}')
    print(f'Native safety gate: {sum(result.values())}/{len(result)} static invariants. NOT C# execution proof.')
    return 0 if all(result.values()) else 1


if __name__ == '__main__':
    sys.exit(main())
