#!/usr/bin/env python3
"""Fail-closed SOURCE check: filename policy parity across rename boundaries.

This checker cannot prove C# compilation, Win32 behavior, or a valid execution engine.
The Windows xUnit/integration gate remains mandatory.
"""
from pathlib import Path
import argparse
import sys


def section(source: str, start: str, stop: str) -> str:
    return source.split(start, 1)[1].split(stop, 1)[0]


def checks(root: Path) -> dict[str, bool]:
    def read(path: str) -> str:
        return (root / path).read_text(encoding='utf-8')

    native = read('src/SmartRename.Windows/WindowsHandleBoundRenamePrimitive.cs')
    rules = read('src/SmartRename.Rules/DeterministicPreviewService.cs')
    manual = read('src/SmartRename.Mapping/ManualTableMappingService.cs')
    automatic = read('src/SmartRename.Mapping/ExactTableMappingService.cs')
    native_tests = read('tests/SmartRename.UnitTests/M5HandleRenamePrimitiveTests.cs')
    mapping_tests = read('tests/SmartRename.UnitTests/M4SafetyHardeningTests.cs')
    preview_tests = read('tests/SmartRename.UnitTests/M2RulesPreviewTests.cs')
    native_body = section(native, 'private static bool SafeWindowsFileName(',
                          'private static bool SafeParentChain(')
    preview_body = section(rules, 'internal static class WindowsNameValidator', '\n}')
    manual_body = section(manual, 'internal static bool ValidName(', '\n    }')
    auto_body = section(automatic, 'private static bool IsWindowsName(', '\n    }')
    probes = ('CON .txt', 'PRN .log', 'CONIN$ .txt', 'COM¹ .txt')
    return {
        'native write boundary trims trailing basename spaces before reserved-name check':
            "name.Split('.')[0].TrimEnd(' ').ToUpperInvariant()" in native_body,
        'native write boundary limits name length to 255 UTF-16 code units':
            'name.Length > 255' in native_body,
        'preview checks trim device basename':
            "name.Split('.')[0].TrimEnd(' ')" in preview_body and
            'name.Length > 255' in preview_body,
        'manual mapping checks trim device basename':
            "name.Split('.')[0].TrimEnd(' ')" in manual_body and
            'name.Length > 255' in manual_body,
        'automatic mapping checks trim device basename':
            "s.Split('.')[0].TrimEnd(' ')" in auto_body and
            's.Length is 0 or > 255' in auto_body,
        'native xUnit has Win32 alias-normalization regression cases':
            all(f'[InlineData("{s}")]' in native_tests for s in probes),
        'mapping xUnit has the same alias-normalization cases':
            all(f'[InlineData("{s}")]' in mapping_tests for s in probes),
        'preview xUnit has the same alias-normalization cases':
            all(f'"{s}"' in preview_tests for s in probes),
        'native xUnit enforces max length without Win32 calls':
            'NativeWriteBoundary_RejectsLongNamesEvenWithoutAnOsCall' in native_tests and
            'new string(\'a\', 256)' in native_tests,
        'native rename is still handle-bound and never overwrites targets':
            'Marshal.WriteInt32(buffer, 0, 0)' in native and
            'using var handle = CreateFile(' in native and
            'File.Move(' not in native and 'MoveFileEx(' not in native,
    }


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument('--root', type=Path, default=Path(__file__).resolve().parents[2])
    args = parser.parse_args()
    try:
        results = checks(args.root.resolve())
    except (OSError, IndexError, ValueError) as exc:
        print('FAIL: unable to inspect sources:', exc)
        return 1
    for title, passed in results.items():
        print(f'{"PASS" if passed else "FAIL"}: {title}')
    print(f'{sum(results.values())}/{len(results)} source invariants; NOT .NET or Win32 execution evidence.')
    return 0 if all(results.values()) else 1


if __name__ == '__main__':
    sys.exit(main())
