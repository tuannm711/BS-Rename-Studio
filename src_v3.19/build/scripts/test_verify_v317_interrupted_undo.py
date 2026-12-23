"""Mutation self-tests of static guard only (not xUnit or an OS test)."""
import unittest
from pathlib import Path
from verify_v317_interrupted_undo import checks, ROOT


class InterruptedUndoGuardTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.original = tuple(p.read_text() for p in [
            ROOT/'src/SmartRename.Filesystem/ReadOnlyInterruptedUndoRehearsalService.cs',
            ROOT/'src/SmartRename.Domain/InterruptedUndoRehearsalModels.cs',
            ROOT/'tests/SmartRename.UnitTests/M5InterruptedUndoRehearsalTests.cs',
            ROOT/'build/scripts/verify-current-windows.ps1',
            ROOT/'.github/workflows/ci-windows.yml'])

    def test_baseline_all_guards(self):
        self.assertTrue(all(checks(*self.original).values()))

    def assert_mutation_rejected(self, index, old, new, key):
        items = list(self.original)
        self.assertIn(old, items[index])
        items[index] = items[index].replace(old, new, 1)
        self.assertFalse(checks(*items)[key])

    def test_missing_prefix_guard(self):
        self.assert_mutation_rejected(0, 'case ExecutionEvidenceStepPhase.Verified when !pendingSeen',
                                      'case ExecutionEvidenceStepPhase.Verified:', 'verified_prefix_only')

    def test_missing_schedule_digest_binding(self):
        self.assert_mutation_rejected(0, 'evidence.ExpectedSteps != schedule.Steps.Length',
                                      'false', 'require_journal_schedule_binding')

    def test_unbounded_forward_replay(self):
        self.assert_mutation_rejected(0, 'index < verifiedCount',
                                      'index < schedule.Steps.Length', 'forward_prefix_bound')

    def test_unbounded_inverse_replay(self):
        self.assert_mutation_rejected(0, 'index = verifiedCount - 1; index >= 0; index--',
                                      'index = schedule.Steps.Length - 1; index >= 0; index--',
                                      'inverse_only_verified')

    def test_mutation_api_detected(self):
        items = list(self.original)
        items[0] += '\n// File.Move(x, y)\n'
        self.assertFalse(checks(*items)['no_io_mutation'])

    def test_enabled_automatic_undo_detected(self):
        self.assert_mutation_rejected(1, 'CanAutomaticallyUndo => false',
                                      'CanAutomaticallyUndo => true', 'no_permissions')

    def test_ci_disconnected_detected(self):
        self.assert_mutation_rejected(4, 'test_m5_interrupted_undo_model.py',
                                      'UNWIRED.py', 'ci_wired')


if __name__ == '__main__':
    unittest.main(verbosity=2)
