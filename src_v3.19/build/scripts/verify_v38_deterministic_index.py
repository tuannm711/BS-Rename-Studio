"""Static + real SQLite ordering guard for deterministic Workspace previews.

This verifies the source contract and exercises SQLite ordering, not C# runtime.
Windows .NET xUnit must run before M0/M5 acceptance.
"""
from pathlib import Path
import sqlite3
import sys


def validate(root: Path) -> list[str]:
    repo = (root / 'src/SmartRename.Persistence/SqliteWorkspaceRepository.cs').read_text(encoding='utf-8')
    coordinator = (root / 'src/SmartRename.Application/WorkspaceCoordinator.cs').read_text(encoding='utf-8')
    tests = (root / 'tests/SmartRename.UnitTests/M1WorkspaceUiServiceTests.cs').read_text(encoding='utf-8')
    full_order = 'ORDER BY RelativePath COLLATE BINARY, FullPath COLLATE BINARY, FileItemId COLLATE BINARY'
    checks = {
        'Repository listing and page use a total UTF-8 binary order': repo.count(full_order) >= 3,
        'Coordinator canonicalizes snapshot contents': 'var files = index.Files' in coordinator
            and 'OrderBy(file => file.RelativePath, SqliteBinaryTextComparer)' in coordinator
            and 'ThenBy(file => file.Descriptor.FullPath, SqliteBinaryTextComparer)' in coordinator
            and 'ThenBy(file => file.Descriptor.FileItemId)' in coordinator,
        'Comparer uses SQLite-compatible UTF-8 byte ordering':
            'Encoding.UTF8.GetBytes(left ?? string.Empty).AsSpan()' in coordinator
            and 'SequenceCompareTo(Encoding.UTF8.GetBytes(right ?? string.Empty))' in coordinator,
        'Multi-root insertion-order xUnit regression present':
            'PreviewSnapshot_SameMultiRootIndex_ReorderedInsertsKeepOrderAndDigest' in tests,
        'Supplementary Unicode xUnit regression present':
            'PreviewSnapshot_SupplementaryUnicode_OrderAgreesWithSqliteBinaryPaging' in tests,
    }
    # A real SQLite test, not a mock: duplicate relative names with different
    # absolute paths should be insensitive to the order in which rows are inserted.
    def ordered(paths):
        with sqlite3.connect(':memory:') as db:
            db.execute('CREATE TABLE FileItems(RelativePath TEXT, FullPath TEXT, FileItemId TEXT)')
            db.executemany('INSERT INTO FileItems VALUES(?,?,?)', paths)
            return db.execute('SELECT FullPath FROM FileItems '
                + full_order).fetchall()
    pairs = [('same.txt','/b/same.txt','z'),('same.txt','/a/same.txt','a')]
    checks['Real SQLite tie order independent of insert order'] = (
        ordered(pairs) == ordered(list(reversed(pairs))) == [('/a/same.txt',),('/b/same.txt',)])
    unicode_pairs = [('\U00010000.txt', '/x/\U00010000.txt','b'), ('\uE000.txt', '/x/\uE000.txt','a')]
    checks['Real SQLite supplementary Unicode order'] = ordered(unicode_pairs) == [
        ('/x/\uE000.txt',),('/x/\U00010000.txt',)]
    for name, ok in checks.items():
        print(f'[{"PASS" if ok else "FAIL"}] {name}')
    return [name for name, ok in checks.items() if not ok]


def main() -> int:
    return 1 if validate(Path(__file__).resolve().parents[2]) else 0


if __name__ == '__main__':
    raise SystemExit(main())
