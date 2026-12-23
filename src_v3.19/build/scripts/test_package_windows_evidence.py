"""Executable tests for M5 v3.4 evidence packaging. No user filesystem writes."""
import json
from pathlib import Path
import tempfile
import unittest
import zipfile
from package_windows_evidence import package, source_digest


class EvidencePackagingTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory(prefix='srs-v34-')
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        (self.root / 'src/App').mkdir(parents=True)
        (self.root / 'src/App/Test.cs').write_text('class Test {}', encoding='utf-8')
        self.evidence = self.root / 'build/verification/M0-M5'
        self.evidence.mkdir(parents=True)
        (self.evidence / 'verification-summary.json').write_text(
            json.dumps({'dotnetBuildAndTests': 'FAILED_OR_INCOMPLETE'}))
        (self.evidence / 'compile.log').write_text('compiler error')
        (self.root / 'important-user-data.txt').write_text('DO NOT ARCHIVE')
        self.output = self.root / 'SmartRename_Windows_Verification_Evidence.zip'

    def test_packages_failure_logs_without_claiming_pass(self):
        manifest = package(self.root, self.evidence, self.output)
        self.assertEqual('FAILED_OR_INCOMPLETE', manifest['dotnetBuildAndTests'])
        with zipfile.ZipFile(self.output) as z:
            self.assertIn('evidence/compile.log', z.namelist())
            self.assertNotIn('important-user-data.txt', '\n'.join(z.namelist()))
            self.assertIn('evidence-manifest.json', z.namelist())

    def write_valid_trx_and_summary(self):
        suites = (('unit', 2), ('contract', 1))
        for name, count in suites:
            folder = self.evidence / 'test-results' / name
            folder.mkdir(parents=True, exist_ok=True)
            rows = ''.join(f'<UnitTestResult outcome="Passed" testName="t{i}"/>' for i in range(count))
            payload = (f'<TestRun><Results>{rows}</Results><ResultSummary outcome="Completed">'
                       f'<Counters total="{count}" executed="{count}" passed="{count}" '
                       f'failed="0" error="0" timeout="0" aborted="0" inconclusive="0"/>'
                       '</ResultSummary></TestRun>')
            (folder / f'{name}.trx').write_text(payload)
        steps = [{'name': n, 'status': 'PASS', 'exitCode': 0} for n in (
            'Dotnet restore', 'Dotnet build', 'Dotnet UnitTests',
            'Dotnet ContractTests', 'TRX evidence gate')]
        (self.evidence / 'verification-summary.json').write_text(json.dumps({
            'dotnetBuildAndTests': 'PASS', 'trxEvidence': 'PASS',
            'finishedUtc': '2026-11-01T18:00:00+00:00', 'steps': steps,
            'sourceFingerprintSha256': source_digest(self.root)[0]}))

    def test_summary_only_pass_is_not_accepted(self):
        (self.evidence / 'verification-summary.json').write_text(json.dumps({'dotnetBuildAndTests': 'PASS'}))
        manifest = package(self.root, self.evidence, self.output)
        self.assertEqual('FAILED_OR_INCOMPLETE', manifest['dotnetBuildAndTests'])
        self.assertEqual('PASS', manifest['reportedGateStatus'])

    def test_valid_both_suites_are_required_for_pass(self):
        self.write_valid_trx_and_summary()
        manifest = package(self.root, self.evidence, self.output)
        self.assertEqual('PASS', manifest['dotnetBuildAndTests'])
        self.assertEqual(3, manifest['independentlyValidatedTestsPassed'])
        self.assertIn('no WPF/manual acceptance', manifest['disclaimer'])

    def test_source_changed_after_successful_build_fails_closed(self):
        self.write_valid_trx_and_summary()
        (self.root / 'src/App/Test.cs').write_text('class DifferentBuild {}', encoding='utf-8')
        manifest = package(self.root, self.evidence, self.output)
        self.assertEqual('FAILED_OR_INCOMPLETE', manifest['dotnetBuildAndTests'])
        self.assertIn('Source fingerprint differs', manifest['evidenceConsistency'])
        self.assertEqual('PASS', manifest['reportedGateStatus'])

    def test_missing_build_time_fingerprint_fails_closed(self):
        self.write_valid_trx_and_summary()
        path = self.evidence / 'verification-summary.json'
        summary = json.loads(path.read_text())
        summary.pop('sourceFingerprintSha256')
        path.write_text(json.dumps(summary))
        manifest = package(self.root, self.evidence, self.output)
        self.assertEqual('FAILED_OR_INCOMPLETE', manifest['dotnetBuildAndTests'])

    def test_fingerprint_matching_is_recorded_in_manifest(self):
        self.write_valid_trx_and_summary()
        manifest = package(self.root, self.evidence, self.output)
        self.assertEqual('PASS', manifest['dotnetBuildAndTests'])
        self.assertEqual(manifest['sourceFingerprintSha256'],
                         manifest['buildTimeSourceFingerprintSha256'])

    def test_missing_contract_trx_rejects_claimed_pass(self):
        self.write_valid_trx_and_summary()
        (self.evidence / 'test-results/contract/contract.trx').unlink()
        manifest = package(self.root, self.evidence, self.output)
        self.assertEqual('FAILED_OR_INCOMPLETE', manifest['dotnetBuildAndTests'])
        self.assertIn('TRX validation failed', manifest['evidenceConsistency'])

    def test_zero_passed_tests_reject_claimed_pass(self):
        self.write_valid_trx_and_summary()
        path = self.evidence / 'test-results/unit/unit.trx'
        path.write_text('<TestRun><Results></Results><ResultSummary outcome="Completed">'
                        '<Counters total="0" executed="0" passed="0" failed="0" error="0" '
                        'timeout="0" aborted="0" inconclusive="0"/></ResultSummary></TestRun>')
        manifest = package(self.root, self.evidence, self.output)
        self.assertEqual('FAILED_OR_INCOMPLETE', manifest['dotnetBuildAndTests'])

    def test_failed_build_step_rejects_claimed_pass(self):
        self.write_valid_trx_and_summary()
        summary_path = self.evidence / 'verification-summary.json'
        summary = json.loads(summary_path.read_text())
        summary['steps'][1]['exitCode'] = 1
        summary_path.write_text(json.dumps(summary))
        manifest = package(self.root, self.evidence, self.output)
        self.assertEqual('FAILED_OR_INCOMPLETE', manifest['dotnetBuildAndTests'])

    def test_missing_build_step_rejects_claimed_pass(self):
        self.write_valid_trx_and_summary()
        summary_path = self.evidence / 'verification-summary.json'
        summary = json.loads(summary_path.read_text())
        summary['steps'] = [step for step in summary['steps'] if step['name'] != 'Dotnet build']
        summary_path.write_text(json.dumps(summary))
        self.assertEqual('FAILED_OR_INCOMPLETE',
                         package(self.root, self.evidence, self.output)['dotnetBuildAndTests'])

    def test_source_fingerprint_changes_with_source(self):
        before = package(self.root, self.evidence, self.output)['sourceFingerprintSha256']
        (self.root / 'src/App/Test.cs').write_text('class Changed {}', encoding='utf-8')
        after = package(self.root, self.evidence, self.output)['sourceFingerprintSha256']
        self.assertNotEqual(before, after)

    def test_sdk_pin_affects_fingerprint(self):
        (self.root / 'global.json').write_text('{"sdk":{"version":"10.0.100"}}')
        before = package(self.root, self.evidence, self.output)['sourceFingerprintSha256']
        (self.root / 'global.json').write_text('{"sdk":{"version":"10.0.200"}}')
        after = package(self.root, self.evidence, self.output)['sourceFingerprintSha256']
        self.assertNotEqual(before, after)

    def test_generated_logs_do_not_change_source_fingerprint(self):
        before = package(self.root, self.evidence, self.output)['sourceFingerprintSha256']
        (self.evidence / 'another.log').write_text('generated evidence should not be source')
        after = package(self.root, self.evidence, self.output)['sourceFingerprintSha256']
        self.assertEqual(before, after)

    def test_rejects_noncanonical_evidence(self):
        outside = self.root / 'other'
        outside.mkdir()
        with self.assertRaisesRegex(ValueError, 'canonical'):
            package(self.root, outside, self.output)

    def test_rejects_archive_inside_evidence(self):
        with self.assertRaisesRegex(ValueError, 'outside'):
            package(self.root, self.evidence, self.evidence / 'archive.zip')

    def test_rejects_invalid_summary(self):
        (self.evidence / 'verification-summary.json').write_text('NOT JSON')
        with self.assertRaises(json.JSONDecodeError):
            package(self.root, self.evidence, self.output)

    def test_rejects_symlinked_log(self):
        try:
            (self.evidence / 'link.log').symlink_to(self.root / 'important-user-data.txt')
        except OSError:
            self.skipTest('symlink unavailable')
        with self.assertRaisesRegex(ValueError, 'symbolic link'):
            package(self.root, self.evidence, self.output)


if __name__ == '__main__':
    unittest.main()
