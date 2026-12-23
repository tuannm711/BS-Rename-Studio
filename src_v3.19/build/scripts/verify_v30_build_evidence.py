#!/usr/bin/env python3
"""Static integration checks for the v3.0 two-suite evidence gate (not a compiler)."""
from pathlib import Path
import re
import subprocess
import sys

root = Path(__file__).resolve().parents[2]
win = (root / 'build/scripts/verify-current-windows.ps1').read_text()
ci = (root / '.github/workflows/ci-windows.yml').read_text()
parser = root / 'build/scripts/verify_trx_results.py'
tests = root / 'build/scripts/test_verify_trx_results.py'
checks = {
    'source_provenance_v3': bool(re.search(r"sourceCandidate\s*=\s*'v3\.\d+-[a-z0-9-]+'", win)),
    'explicit_unit_suite': "tests/SmartRename.UnitTests/SmartRename.UnitTests.csproj" in win,
    'explicit_contract_suite': "tests/SmartRename.ContractTests/SmartRename.ContractTests.csproj" in win,
    'separate_result_dirs': "Join-Path $testResults 'unit'" in win and "Join-Path $testResults 'contract'" in win,
    'clean_stale_trx': "Remove-Item $unitTrx, $contractTrx" in win,
    'strict_parser_runs_before_pass': win.index("Run-Step 'TRX evidence gate'") < win.index("$report.dotnetBuildAndTests = 'PASS'"),
    'strict_parser_registered': 'verify_trx_results.py' in win,
    'parser_summary_retained': 'trx-evidence-summary.json' in win,
    'windows_sdk_gate': "if (-not $IsWindows)" in win and "Run-Step 'Dotnet build'" in win,
    'metadata_and_wpf_manual_gate_open': "interactiveWpf = 'NOT_RUN_MANUAL_REQUIRED'" in win and
        "metadataToolIntegration = 'NOT_RUN_MANUAL_REQUIRED'" in win,
    'ci_windows_invokes_gate': 'verify-current-windows.ps1' in ci and 'runs-on: windows-latest' in ci,
    'ci_parser_selftests': 'evidence-parser-selftests:' in ci and 'test_verify_trx_results.py' in ci,
    'parser_and_tests_exist': parser.is_file() and tests.is_file(),
    'unwired_file_mutation': 'WindowsHandleBoundRenamePrimitive' not in
        (root / 'src/SmartRename.Desktop/MainWindow.xaml.cs').read_text(),
}
for name, ok in checks.items():
    print(('PASS' if ok else 'FAIL') + ' ' + name)
if not all(checks.values()):
    raise SystemExit(1)
print(f'{len(checks)}/{len(checks)} integration checks passed; build not performed on this platform.')
