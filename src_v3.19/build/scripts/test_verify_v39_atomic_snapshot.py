"""Deliberately break transaction guards; verify the policy check catches it."""
from pathlib import Path
import tempfile
import unittest
from verify_v39_atomic_snapshot import ROOT, source_checks, sqlite_wal_concurrency_fixture

SOURCES = [
    'src/SmartRename.Application/WorkspaceContracts.cs',
    'src/SmartRename.Application/WorkspaceCoordinator.cs',
    'src/SmartRename.Persistence/SqliteWorkspaceRepository.cs',
    'src/SmartRename.Domain/WorkspaceModels.cs',
    'tests/SmartRename.UnitTests/M1WorkspacePersistenceTests.cs',
]

class AtomicSnapshotGateTests(unittest.TestCase):
    def test_live_repository_fixture(self):
        self.assertTrue(sqlite_wal_concurrency_fixture())
        self.assertTrue(all(source_checks().values()))

    def assert_detected(self, relative, before, after):
        with tempfile.TemporaryDirectory(prefix='srs-v39-gate-') as tmp:
            copy_root=Path(tmp)
            for name in SOURCES:
                target=copy_root/name
                target.parent.mkdir(parents=True, exist_ok=True)
                target.write_text((ROOT/name).read_text(encoding='utf8'),encoding='utf8')
            file=copy_root/relative
            content=file.read_text(encoding='utf8')
            self.assertIn(before,content)
            file.write_text(content.replace(before,after,1),encoding='utf8')
            self.assertFalse(all(source_checks(copy_root).values()))

    def test_catches_split_header_index_read(self):
        self.assert_detected('src/SmartRename.Application/WorkspaceCoordinator.cs',
            '_repository.ReadIndexSnapshotAsync(workspaceId, 10_000, ct)',
            '_repository.LoadWorkspaceAsync(workspaceId, ct)')

    def test_catches_unbound_listing_transaction(self):
        self.assert_detected('src/SmartRename.Persistence/SqliteWorkspaceRepository.cs',
            'listing.Transaction = (SqliteTransaction)transaction;', '// omitted binding')

    def test_catches_unbounded_query(self):
        self.assert_detected('src/SmartRename.Persistence/SqliteWorkspaceRepository.cs',
            'maximumEntries + 1', 'int.MaxValue')

    def test_catches_unordered_index(self):
        self.assert_detected('src/SmartRename.Persistence/SqliteWorkspaceRepository.cs',
            'ORDER BY RelativePath COLLATE BINARY, FullPath COLLATE BINARY, FileItemId COLLATE BINARY LIMIT $limit;',
            'ORDER BY RelativePath COLLATE BINARY LIMIT $limit;')

if __name__ == '__main__': unittest.main()
