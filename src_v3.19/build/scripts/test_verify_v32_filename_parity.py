"""Mutation checks ensure our source-level policy gate detects missing guards."""
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
import shutil
import verify_v32_filename_parity as policy

ROOT = Path(__file__).resolve().parents[2]
PATHS = [
    'src/SmartRename.Windows/WindowsHandleBoundRenamePrimitive.cs',
    'src/SmartRename.Rules/DeterministicPreviewService.cs',
    'src/SmartRename.Mapping/ManualTableMappingService.cs',
    'src/SmartRename.Mapping/ExactTableMappingService.cs',
    'tests/SmartRename.UnitTests/M5HandleRenamePrimitiveTests.cs',
    'tests/SmartRename.UnitTests/M4SafetyHardeningTests.cs',
    'tests/SmartRename.UnitTests/M2RulesPreviewTests.cs',
]

class FilenameParityGateTests(unittest.TestCase):
    def setUp(self):
        self.tmp = TemporaryDirectory(prefix='srs-v32-policy-')
        self.root = Path(self.tmp.name)
        for rel in PATHS:
            target = self.root / rel
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(ROOT / rel, target)

    def tearDown(self):
        self.tmp.cleanup()

    def change(self, rel, old, new):
        path = self.root / rel
        source = path.read_text(encoding='utf-8')
        self.assertIn(old, source)
        path.write_text(source.replace(old, new, 1), encoding='utf-8')

    def test_unmodified_candidate_passes(self):
        self.assertTrue(all(policy.checks(self.root).values()))

    def test_native_stem_trim_removed_is_detected(self):
        self.change(PATHS[0], "name.Split('.')[0].TrimEnd(' ').ToUpperInvariant()",
                    "name.Split('.')[0].ToUpperInvariant()")
        self.assertFalse(all(policy.checks(self.root).values()))

    def test_native_length_limit_removed_is_detected(self):
        self.change(PATHS[0], 'name.Length > 255', 'name.Length > 9999')
        self.assertFalse(all(policy.checks(self.root).values()))

    def test_mapping_test_case_missing_is_detected(self):
        self.change(PATHS[5], '[InlineData("CONIN$ .txt")]', '')
        self.assertFalse(all(policy.checks(self.root).values()))

    def test_native_no_overwrite_guard_removed_is_detected(self):
        self.change(PATHS[0], 'Marshal.WriteInt32(buffer, 0, 0)',
                    'Marshal.WriteInt32(buffer, 0, 1)')
        self.assertFalse(all(policy.checks(self.root).values()))

if __name__ == '__main__':
    unittest.main()
