"""Mutation self-checks for guard, not .NET execution."""
import unittest
from verify_v319_staging_disk_reconciliation import SERVICE, MODEL, TESTS, check

class StagingSourceGuardTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.service = SERVICE.read_text()
        cls.model = MODEL.read_text()
        cls.tests = TESTS.read_text()

    def test_baseline(self):
        self.assertEqual([], check(self.service, self.model, self.tests))

    def test_missing_journal(self):
        self.assertTrue(check(self.service.replace('_inspector.InspectAsync(operationId', 'InspectDisabled(operationId'), self.model, self.tests))

    def test_missing_stage_seal(self):
        self.assertTrue(check(self.service.replace('StagingIntentStatus.Sealed', 'StagingIntentStatus.Incomplete'), self.model, self.tests))

    def test_missing_durable_entry_match(self):
        self.assertTrue(check(self.service.replace('!intent.Entries.SequenceEqual(candidates.Candidates)', 'false'), self.model, self.tests))

    def test_missing_two_probe(self):
        self.assertTrue(check(self.service.replace('f2 = await ObserveAsync(orderedPaths', 'f2 = f1'), self.model, self.tests))

    def test_stage_collision_removed(self):
        self.assertTrue(check(self.service.replace('monitored.Contains(c.ProposedTemporaryPath)', 'false'), self.model, self.tests))

    def test_readonly_flag_enabled(self):
        self.assertTrue(check(self.service, self.model.replace('CanAutomaticallyUndo => false', 'CanAutomaticallyUndo => true'), self.tests))

    def test_mutation_inserted(self):
        self.assertTrue(check(self.service + '\nFile.Move("a", "b");', self.model, self.tests))

    def test_xunit_case_missing(self):
        self.assertTrue(check(self.service, self.model, self.tests.replace('MissingStageFile_FailsClosed', 'RemovedMissingTest')))

if __name__ == '__main__': unittest.main()
