#!/usr/bin/env python3
"""Fail-closed validation of TWO independent VSTest TRX result artifacts.

This gate is not a substitute for Windows manual WPF validation, metadata fixtures,
or crash-injection testing of the actual C# execution path. It prevents the
common false positive where `dotnet test` succeeds without discovering tests.
"""
from __future__ import annotations

import argparse
import json
from pathlib import Path
import sys
import xml.etree.ElementTree as ET

FAILED_OUTCOMES = {"Failed", "Error", "Timeout", "Aborted", "Inconclusive"}


def validate_trx(path: Path, suite: str) -> dict[str, object]:
    if not path.is_file():
        raise ValueError(f"{suite}: TRX file missing: {path}")
    try:
        tree = ET.parse(path)
        root = tree.getroot()
    except (ET.ParseError, OSError) as exc:
        raise ValueError(f"{suite}: TRX unreadable or malformed: {exc}") from exc
    if root.tag.rsplit('}', 1)[-1] != 'TestRun':
        raise ValueError(f"{suite}: root element is not TestRun")
    summaries = [node for node in root.iter() if node.tag.rsplit('}', 1)[-1] == 'ResultSummary']
    if len(summaries) != 1 or summaries[0].get('outcome') not in ('Completed', 'Passed'):
        raise ValueError(f"{suite}: run summary does not report completed test execution")
    counters = [node for node in root.iter() if node.tag.rsplit('}', 1)[-1] == 'Counters']
    if len(counters) != 1:
        raise ValueError(f"{suite}: expected exactly one result Counters element")
    raw = counters[0].attrib
    numbers: dict[str, int] = {}
    for key in ('total', 'executed', 'passed', 'failed', 'error', 'timeout', 'aborted', 'inconclusive'):
        try:
            n = int(raw[key])
        except (KeyError, ValueError) as exc:
            raise ValueError(f"{suite}: missing or invalid counter '{key}'") from exc
        if n < 0:
            raise ValueError(f"{suite}: negative counter '{key}'")
        numbers[key] = n
    for key in ('failed', 'error', 'timeout', 'aborted', 'inconclusive'):
        if numbers[key] != 0:
            raise ValueError(f"{suite}: unexpected {key}={numbers[key]}")
    if not 0 < numbers['passed'] == numbers['executed'] == numbers['total']:
        raise ValueError(f"{suite}: zero tests, unfinished tests, or counters inconsistent")
    results = [node for node in root.iter() if node.tag.rsplit('}', 1)[-1] == 'UnitTestResult']
    if not results:
        raise ValueError(f"{suite}: no individual test results recorded")
    outcomes = [node.get('outcome') for node in results]
    if any(outcome in FAILED_OUTCOMES for outcome in outcomes):
        raise ValueError(f"{suite}: individual test reports a failure")
    if outcomes.count('Passed') != numbers['passed']:
        raise ValueError(f"{suite}: passed counter differs from individual passing tests")
    if len(results) != numbers['total']:
        raise ValueError(f"{suite}: individual results do not match total test count")
    return {"suite": suite, "file": str(path), "status": "PASS", **numbers,
            "resultRows": len(results)}


def validate(unit: Path, contract: Path) -> list[dict[str, object]]:
    if unit.resolve() == contract.resolve():
        raise ValueError("Unit and Contract TRX must be distinct files")
    return [validate_trx(unit, "SmartRename.UnitTests"),
            validate_trx(contract, "SmartRename.ContractTests")]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--unit', type=Path, required=True)
    parser.add_argument('--contract', type=Path, required=True)
    parser.add_argument('--summary', type=Path, required=False)
    args = parser.parse_args(argv)
    summary: dict[str, object]
    try:
        suites = validate(args.unit, args.contract)
        summary = {"status": "PASS", "suites": suites, "totalPassed": sum(int(s['passed']) for s in suites)}
        print("PASS: Unit and Contract test suites both ran and have passing tests")
        for s in suites:
            print(f"  {s['suite']}: {s['passed']} passed / {s['total']} total")
        code = 0
    except (ValueError, OSError) as exc:
        summary = {"status": "FAIL", "failure": str(exc)}
        print(f"FAIL: {exc}", file=sys.stderr)
        code = 1
    if args.summary:
        args.summary.parent.mkdir(parents=True, exist_ok=True)
        args.summary.write_text(json.dumps(summary, indent=2, ensure_ascii=False) + '\n', encoding='utf-8')
    return code


if __name__ == '__main__':
    raise SystemExit(main())
