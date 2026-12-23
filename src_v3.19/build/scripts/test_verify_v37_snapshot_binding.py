"""Mutations proving the static guard notices reintroduction of the stale-ID bug."""
import tempfile
from pathlib import Path
import unittest
from verify_v37_snapshot_binding import validate


class SnapshotBindingGuardTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='srs-v37-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        app = self.root / 'src/SmartRename.Application'
        tests = self.root / 'tests/SmartRename.UnitTests'
        app.mkdir(parents=True)
        tests.mkdir(parents=True)
        source_root = Path(__file__).resolve().parents[2]
        self.source = app / 'WorkspaceCoordinator.cs'
        self.source.write_bytes((source_root / 'src/SmartRename.Application/WorkspaceCoordinator.cs').read_bytes())
        self.testfile = tests / 'M1WorkspaceUiServiceTests.cs'
        self.testfile.write_bytes((source_root / 'tests/SmartRename.UnitTests/M1WorkspaceUiServiceTests.cs').read_bytes())

    def test_unmodified_source_satisfies_guard(self):
        self.assertFalse(validate(self.root))

    def test_old_timestamp_snapshot_id_is_rejected(self):
        content = self.source.read_text()
        self.source.write_text(content.replace('m2-index-sha256-{indexDigest}',
            'm2-index-{workspaceId}-{workspace.UpdatedAtUtc:O}'))
        self.assertTrue(validate(self.root))

    def test_removed_index_contents_is_rejected(self):
        self.source.write_text(self.source.read_text().replace('Files = files', 'Count = files.Length'))
        self.assertTrue(validate(self.root))

    def test_missing_file_id_regression_is_rejected(self):
        self.testfile.write_text(self.testfile.read_text().replace(
            'PreviewSnapshotDigest_ChangesWhenIndexedFileIdentityChanges',
            'RemovedIdentityRegression'))
        self.assertTrue(validate(self.root))


if __name__ == '__main__':
    unittest.main()
