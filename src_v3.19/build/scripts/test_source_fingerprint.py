"""Independent fingerprint gate tests, without .NET or Windows dependencies."""
import json
import subprocess
import sys
import tempfile
from pathlib import Path
import unittest

SCRIPT = Path(__file__).with_name('source_fingerprint.py')


class SourceFingerprintTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='srs-v36-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        src = self.root / 'src/App'
        src.mkdir(parents=True)
        (src / 'App.cs').write_text('class App {}', encoding='utf-8')
        self.report = self.root / 'build/verification/M0-M5/source-fingerprint.json'

    def run_check(self, *args):
        return subprocess.run([sys.executable, str(SCRIPT), '--root', str(self.root), *args],
                              text=True, capture_output=True)

    def test_record_then_verify_same_tree(self):
        self.assertEqual(0, self.run_check('--write', str(self.report)).returncode)
        self.assertEqual(0, self.run_check('--verify', str(self.report)).returncode)

    def test_changed_source_fails(self):
        self.assertEqual(0, self.run_check('--write', str(self.report)).returncode)
        (self.root / 'src/App/App.cs').write_text('class AppChanged {}')
        self.assertEqual(1, self.run_check('--verify', str(self.report)).returncode)

    def test_new_source_file_fails(self):
        self.assertEqual(0, self.run_check('--write', str(self.report)).returncode)
        (self.root / 'src/App/Extra.cs').write_text('class Extra {}')
        self.assertEqual(1, self.run_check('--verify', str(self.report)).returncode)

    def test_generated_log_does_not_invalidate(self):
        self.assertEqual(0, self.run_check('--write', str(self.report)).returncode)
        (self.report.parent / 'test-results.log').write_text('generated data')
        self.assertEqual(0, self.run_check('--verify', str(self.report)).returncode)

    def test_report_outside_verification_is_rejected(self):
        result = self.run_check('--write', str(self.root / 'outside.json'))
        self.assertEqual(2, result.returncode)

    def test_malformed_record_fails_closed(self):
        self.assertEqual(0, self.run_check('--write', str(self.report)).returncode)
        self.report.write_text('{bad-json')
        self.assertEqual(2, self.run_check('--verify', str(self.report)).returncode)


if __name__ == '__main__':
    unittest.main()
