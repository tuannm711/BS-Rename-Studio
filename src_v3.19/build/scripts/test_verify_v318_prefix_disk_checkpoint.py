"""Mutation checks for the v3.18 source-policy guard."""
import sys
from pathlib import Path
import unittest
sys.path.insert(0, str(Path(__file__).resolve().parent))
import verify_v318_prefix_disk_checkpoint as gate


class GateMutationTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.s = gate.SERVICE.read_text(encoding='utf-8')
        cls.m = gate.MODEL.read_text(encoding='utf-8')
        cls.t = gate.TESTS.read_text(encoding='utf-8')

    def test_unmodified_source_passes(self):
        self.assertFalse(gate.check(self.s, self.m, self.t))

    def test_missing_double_observation_fails(self):
        self.assertTrue(gate.check(self.s.replace('secondFiles = await ObserveAllAsync', 'removed'), self.m, self.t))

    def test_staging_guard_removed_fails(self):
        self.assertTrue(gate.check(self.s.replace('M5_CHECKPOINT_PHYSICAL_STAGE_UNBOUND', 'removed'), self.m, self.t))

    def test_mutation_api_added_fails(self):
        self.assertTrue(gate.check(self.s + '\n// File.Move(', self.m, self.t))

    def test_permission_enabled_fails(self):
        self.assertTrue(gate.check(self.s, self.m.replace('CanAutomaticallyUndo => false',
                                                          'CanAutomaticallyUndo => true'), self.t))

    def test_missing_csharp_regression_fails(self):
        self.assertTrue(gate.check(self.s, self.m,
                                    self.t.replace('ReplacedFileId_RefusesCheckpoint', 'removed')))


if __name__ == '__main__':
    unittest.main()
