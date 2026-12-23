#!/usr/bin/env python3
"""Unit tests for the VSTest evidence parser; runnable without .NET or Windows."""
import tempfile
from pathlib import Path
import unittest
from verify_trx_results import validate, validate_trx

NS = 'http://microsoft.com/schemas/VisualStudio/TeamTest/2010'


def trx(passed=2, total=2, failed=0, missing_counters=False, outcome_override=None):
    counters = '' if missing_counters else (
        f'<Counters total="{total}" executed="{passed+failed}" passed="{passed}" '
        f'failed="{failed}" error="0" timeout="0" aborted="0" inconclusive="0" />')
    outcomes = ['Passed'] * passed + ['Failed'] * failed
    if outcome_override and outcomes:
        outcomes[0] = outcome_override
    results = ''.join(f'<UnitTestResult testName="Test{i}" outcome="{o}"/>' for i,o in enumerate(outcomes))
    return f'<TestRun xmlns="{NS}"><Results>{results}</Results><ResultSummary outcome="Completed">{counters}</ResultSummary></TestRun>'


class EvidenceGateTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.unit = self.root / 'unit.trx'
        self.contract = self.root / 'contract.trx'
        self.unit.write_text(trx(), encoding='utf-8')
        self.contract.write_text(trx(1,1), encoding='utf-8')

    def test_two_suites_pass(self):
        self.assertEqual(sum(x['passed'] for x in validate(self.unit,self.contract)), 3)

    def test_missing_contract_fails(self):
        self.contract.unlink()
        with self.assertRaisesRegex(ValueError,'missing'):
            validate(self.unit,self.contract)

    def test_zero_tests_fails(self):
        self.unit.write_text(trx(0,0),encoding='utf-8')
        with self.assertRaisesRegex(ValueError,'zero tests'):
            validate(self.unit,self.contract)

    def test_incomplete_execution_fails(self):
        self.unit.write_text(trx(1,2),encoding='utf-8')
        with self.assertRaisesRegex(ValueError,'unfinished'):
            validate(self.unit,self.contract)

    def test_failure_counter_fails(self):
        self.unit.write_text(trx(1,2,1),encoding='utf-8')
        with self.assertRaisesRegex(ValueError,'unexpected failed'):
            validate(self.unit,self.contract)

    def test_counter_and_rows_disagree_fails(self):
        self.unit.write_text(trx(2,2).replace('passed="2"','passed="1"'),encoding='utf-8')
        with self.assertRaises(ValueError):
            validate(self.unit,self.contract)

    def test_bad_xml_fails(self):
        self.unit.write_text('<TestRun>',encoding='utf-8')
        with self.assertRaisesRegex(ValueError,'malformed'):
            validate(self.unit,self.contract)

    def test_missing_counters_fails(self):
        self.unit.write_text(trx(missing_counters=True),encoding='utf-8')
        with self.assertRaisesRegex(ValueError,'Counters'):
            validate(self.unit,self.contract)

    def test_same_path_fails(self):
        with self.assertRaisesRegex(ValueError,'distinct'):
            validate(self.unit,self.unit)

    def test_failure_in_rows_with_zero_failure_counter_fails(self):
        self.unit.write_text(trx(1,1,outcome_override='Failed'),encoding='utf-8')
        with self.assertRaisesRegex(ValueError,'individual test'):
            validate(self.unit,self.contract)

    def test_result_summary_failure_fails(self):
        self.unit.write_text(trx().replace('outcome="Completed"','outcome="Failed"'), encoding='utf-8')
        with self.assertRaisesRegex(ValueError, 'summary'):
            validate(self.unit, self.contract)

    def test_wrong_root_fails(self):
        self.unit.write_text('<NotTestRun/>',encoding='utf-8')
        with self.assertRaisesRegex(ValueError,'TestRun'):
            validate(self.unit,self.contract)


if __name__ == '__main__':
    unittest.main()
