import tempfile
import unittest
from pathlib import Path
from verify_v38_deterministic_index import validate


class DeterministicIndexGuardTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory(prefix='srs-v38-')
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        source = Path(__file__).resolve().parents[2]
        self.paths = [
            'src/SmartRename.Persistence/SqliteWorkspaceRepository.cs',
            'src/SmartRename.Application/WorkspaceCoordinator.cs',
            'tests/SmartRename.UnitTests/M1WorkspaceUiServiceTests.cs',
        ]
        for name in self.paths:
            dest = self.root / name
            dest.parent.mkdir(parents=True, exist_ok=True)
            dest.write_bytes((source / name).read_bytes())

    def mutate(self, name, before, after):
        path = self.root / name
        content = path.read_text(encoding='utf-8')
        self.assertIn(before, content)
        path.write_text(content.replace(before, after), encoding='utf-8')

    def test_current_candidate_passes(self):
        self.assertFalse(validate(self.root))

    def test_sql_fallback_removed_detected(self):
        self.mutate(self.paths[0],
            'FullPath COLLATE BINARY, FileItemId COLLATE BINARY',
            'FileItemId')
        self.assertTrue(validate(self.root))

    def test_coordinator_canonical_order_removed_detected(self):
        self.mutate(self.paths[1],
            'OrderBy(file => file.RelativePath, SqliteBinaryTextComparer)',
            'OrderBy(file => file.RelativePath, StringComparer.Ordinal)')
        self.assertTrue(validate(self.root))

    def test_utf16_order_instead_of_utf8_detected(self):
        self.mutate(self.paths[1],
            'SequenceCompareTo(Encoding.UTF8.GetBytes(right ?? string.Empty))',
            'SequenceCompareTo(System.Text.Encoding.Unicode.GetBytes(right ?? string.Empty))')
        self.assertTrue(validate(self.root))

    def test_missing_multiroot_regression_detected(self):
        self.mutate(self.paths[2],
            'PreviewSnapshot_SameMultiRootIndex_ReorderedInsertsKeepOrderAndDigest',
            'RemovedMultiRootTest')
        self.assertTrue(validate(self.root))


if __name__ == '__main__':
    unittest.main()
