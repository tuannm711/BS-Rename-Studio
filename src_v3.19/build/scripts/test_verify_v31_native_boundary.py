#!/usr/bin/env python3
"""Mutation self-tests prove that source safety gate detects missing guards."""
from pathlib import Path
import shutil
import tempfile
import unittest
from verify_v31_native_boundary import checks

ROOT = Path(__file__).resolve().parents[2]
PATHS = [
    'src/SmartRename.Windows/WindowsHandleBoundRenamePrimitive.cs',
    'tests/SmartRename.UnitTests/M5HandleRenamePrimitiveTests.cs',
    'src/SmartRename.Rules/DeterministicPreviewService.cs',
    'src/SmartRename.Mapping/ManualTableMappingService.cs',
    'src/SmartRename.Mapping/ExactTableMappingService.cs',
]

class NativeBoundaryPolicyTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        for relative in PATHS:
            target = self.root / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / relative, target)
        (self.root / 'src/SmartRename.Desktop').mkdir(parents=True)

    def modify(self, relative: str, old: str, new: str):
        path = self.root / relative
        src = path.read_text(encoding='utf-8')
        self.assertIn(old, src)
        path.write_text(src.replace(old, new), encoding='utf-8')

    def test_current_source_passes(self):
        self.assertTrue(all(checks(self.root).values()))

    def test_removing_console_alias_rejected(self):
        self.modify(PATHS[0], ' or "CONIN$"', '')
        self.assertFalse(checks(self.root)['Win32 primitive explicitly blocks both console-device aliases'])

    def test_no_replace_guard_regression_rejected(self):
        self.modify(PATHS[0], 'Marshal.WriteInt32(buffer, 0, 0)', 'Marshal.WriteInt32(buffer, 0, 1)')
        self.assertFalse(checks(self.root)['no-replace semantics retained'])

    def test_unintended_app_wiring_rejected(self):
        (self.root / 'src/SmartRename.Desktop/Accidental.cs').write_text(
            '// WindowsHandleBoundRenamePrimitive used by UI', encoding='utf-8')
        self.assertFalse(checks(self.root)['primitive remains unwired from production UI/CLI and DI'])

if __name__ == '__main__':
    unittest.main()
