"""Static guard for M5 v3.7: M2 workspace snapshot IDs must be index-content-bound.

This does not compile C# or prove runtime behavior. The corresponding xUnit tests
must execute on Windows before any milestone can be accepted.
"""
from pathlib import Path
import re
import sys


def validate(root: Path) -> list[str]:
    source = (root / 'src/SmartRename.Application/WorkspaceCoordinator.cs').read_text(encoding='utf-8')
    tests = (root / 'tests/SmartRename.UnitTests/M1WorkspaceUiServiceTests.cs').read_text(encoding='utf-8')
    checks = {
        'JSON binds entire file array': 'Files = files' in source and 'JsonSerializer.SerializeToUtf8Bytes' in source,
        'SHA-256 used for snapshot': 'SHA256.HashData(fingerprintInput)' in source,
        'snapshot ID includes content digest': 'm2-index-sha256-{indexDigest}' in source,
        'old settings-timestamp digest absent': 'm2-index-{workspaceId}-{workspace.UpdatedAtUtc:O}' not in source,
        'file-content change regression authored': 'PreviewSnapshotDigest_ChangesWhenIndexChanges_EvenIfWorkspaceClockDoesNot' in tests,
        'File ID change regression authored': 'PreviewSnapshotDigest_ChangesWhenIndexedFileIdentityChanges' in tests,
        'same content yields stable digest test': 'Assert.Equal(first.SnapshotDigest, repeat.SnapshotDigest)' in tests,
    }
    failed = [name for name, value in checks.items() if not value]
    for name, value in checks.items():
        print(f'[{"PASS" if value else "FAIL"}] {name}')
    return failed


def main() -> int:
    root = Path(__file__).resolve().parents[2]
    return 1 if validate(root) else 0


if __name__ == '__main__':
    raise SystemExit(main())
