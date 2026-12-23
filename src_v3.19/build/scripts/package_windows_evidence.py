"""Pack only Windows build-gate evidence, including failures, for offline review.

This archive is NOT an acceptance certificate and NEVER contains user file contents.
The verifier's own `verification-summary.json` is the sole source of pass/fail.
"""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import sys
import zipfile

from verify_trx_results import validate as validate_trx_suites

EVIDENCE_FILES = {'.log', '.trx', '.json', '.txt'}
SOURCE_EXTS = {'.cs', '.csproj', '.slnx', '.xaml', '.props', '.targets', '.py', '.ps1', '.cmd', '.yml', '.yaml'}
ROOT_INPUTS = {'global.json', 'NuGet.Config', 'nuget.config', 'Directory.Packages.props', 'Directory.Build.props', '.editorconfig', 'SmartRenameStudio.slnx'}
REQUIRED_SUCCESSFUL_STEPS = {'Dotnet restore', 'Dotnet build', 'Dotnet UnitTests',
                             'Dotnet ContractTests', 'TRX evidence gate'}
LIMIT_BYTES = 100 * 1024 * 1024


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open('rb') as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b''):
            digest.update(block)
    return digest.hexdigest()


def source_digest(root: Path) -> tuple[str, int]:
    """Fingerprint source inputs, including the SDK pin; exclude generated bin/obj.

    Traversal is restricted to source roots so growing build/verification caches
    cannot make evidence packaging unbounded or change the fingerprint.
    """
    paths: list[Path] = []
    for top in ('src', 'tests', 'build', '.github'):
        base = root / top
        if not base.exists():
            continue
        if base.is_symlink():
            raise ValueError(f'Source tree cannot be a symbolic link: {top}')
        for path in base.rglob('*'):
            if any(part.lower() in ('bin', 'obj', 'verification', '__pycache__')
                   for part in path.relative_to(base).parts):
                continue
            if path.is_symlink():
                raise ValueError(f'Source tree contains a symbolic link: {path.relative_to(root)}')
            if path.is_file() and path.suffix.lower() in SOURCE_EXTS:
                paths.append(path)
    for name in ROOT_INPUTS:
        path = root / name
        if path.is_symlink():
            raise ValueError(f'Source input cannot be a symbolic link: {name}')
        if path.is_file() and path not in paths:
            paths.append(path)
    digest = hashlib.sha256()
    for path in sorted(paths, key=lambda item: item.relative_to(root).as_posix()):
        digest.update(path.relative_to(root).as_posix().encode('utf-8') + b'\0')
        digest.update(bytes.fromhex(sha256(path)))
    return digest.hexdigest(), len(paths)


def verified_build_evidence(evidence: Path, summary: object) -> tuple[str, str, int]:
    """Recheck TRX + successful build steps; summary PASS alone is not evidence.

    A negative result does not stop packaging: failure logs must remain available.
    """
    if not isinstance(summary, dict) or summary.get('dotnetBuildAndTests') != 'PASS':
        return 'FAILED_OR_INCOMPLETE', 'Verification summary does not claim a successful build.', 0
    if summary.get('trxEvidence') != 'PASS' or not summary.get('finishedUtc'):
        return 'FAILED_OR_INCOMPLETE', 'Verification summary lacks completed TRX evidence.', 0
    steps = summary.get('steps')
    if not isinstance(steps, list):
        return 'FAILED_OR_INCOMPLETE', 'Verification summary has no recorded build/test steps.', 0
    successes: set[str] = set()
    for step in steps:
        if not isinstance(step, dict):
            return 'FAILED_OR_INCOMPLETE', 'Verification summary contains a malformed step.', 0
        name = step.get('name')
        if name in REQUIRED_SUCCESSFUL_STEPS:
            if name in successes or step.get('status') != 'PASS' or step.get('exitCode') != 0:
                return 'FAILED_OR_INCOMPLETE', f'Build/test step {name} is missing, duplicated or unsuccessful.', 0
            successes.add(name)
    missing = REQUIRED_SUCCESSFUL_STEPS - successes
    if missing:
        return 'FAILED_OR_INCOMPLETE', 'Required build/test steps missing: ' + ', '.join(sorted(missing)), 0
    try:
        suites = validate_trx_suites(
            evidence / 'test-results/unit/unit.trx',
            evidence / 'test-results/contract/contract.trx')
    except (ValueError, OSError) as exc:
        return 'FAILED_OR_INCOMPLETE', f'Independent TRX validation failed: {exc}', 0
    return 'PASS', 'Build steps and both TRX suites independently verified; manual Windows gates remain open.', sum(int(s['passed']) for s in suites)


def package(root: Path, evidence_path: Path, destination: Path) -> dict:
    root = root.resolve(strict=True)
    if evidence_path.is_symlink():
        raise ValueError('Evidence directory must not be a symlink.')
    evidence = evidence_path.resolve(strict=True)
    # Prevent accidental packaging of workspace or personal files.
    if evidence != root / 'build' / 'verification' / 'M0-M5':
        raise ValueError('Evidence path must be the canonical build/verification/M0-M5 folder.')
    if not evidence.is_dir():
        raise ValueError('Evidence directory does not exist.')
    files = sorted((p for p in evidence.rglob('*') if p.is_file()), key=lambda p: p.relative_to(evidence).as_posix())
    chosen = []
    total = 0
    for p in files:
        if p.is_symlink():
            raise ValueError(f'Unexpected symbolic link in evidence: {p.relative_to(evidence)}')
        if p.suffix.lower() not in EVIDENCE_FILES:
            continue
        size = p.stat().st_size
        total += size
        if total > LIMIT_BYTES:
            raise ValueError('Evidence exceeds the 100 MiB safety bound; review and trim logs manually.')
        chosen.append(p)
    summary_path = evidence / 'verification-summary.json'
    raw_summary = json.loads(summary_path.read_text(encoding='utf-8-sig')) if summary_path.is_file() else None
    claimed_status = raw_summary.get('dotnetBuildAndTests', 'UNKNOWN') if isinstance(raw_summary, dict) else 'UNKNOWN'
    sdk_status, reason, passed = verified_build_evidence(evidence, raw_summary)
    fingerprint, source_count = source_digest(root)
    # Recheck the exact source identity observed by the Windows build gate.
    # A successful TRX from a different revision is NOT proof for this archive.
    if sdk_status == 'PASS':
        expected = raw_summary.get('sourceFingerprintSha256') if isinstance(raw_summary, dict) else None
        if expected != fingerprint:
            sdk_status, reason, passed = ('FAILED_OR_INCOMPLETE',
                'Source fingerprint differs from the build-time fingerprint (or is absent).', 0)
    manifest = {
        'schema': 2,
        'disclaimer': 'Build evidence only; no WPF/manual acceptance or permission to rename files.',
        'dotnetBuildAndTests': sdk_status,
        'reportedGateStatus': claimed_status,
        'evidenceConsistency': reason,
        'independentlyValidatedTestsPassed': passed,
        'sourceFingerprintSha256': fingerprint,
        'buildTimeSourceFingerprintSha256': raw_summary.get('sourceFingerprintSha256') if isinstance(raw_summary, dict) else None,
        'sourceFileCount': source_count,
        'files': [{'path': p.relative_to(evidence).as_posix(), 'sha256': sha256(p), 'bytes': p.stat().st_size}
                  for p in chosen]
    }
    destination = destination.resolve()
    if destination.is_relative_to(evidence):
        raise ValueError('Destination must be outside the evidence directory.')
    destination.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(destination, 'w', compression=zipfile.ZIP_DEFLATED) as z:
        z.writestr('evidence-manifest.json', json.dumps(manifest, indent=2, ensure_ascii=False))
        for p in chosen:
            z.write(p, 'evidence/' + p.relative_to(evidence).as_posix())
    with zipfile.ZipFile(destination) as z:
        if z.testzip() is not None:
            raise ValueError('ZIP integrity check failed.')
    return manifest


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument('--root', default='.')
    ap.add_argument('--output', default='SmartRename_Windows_Verification_Evidence.zip')
    args = ap.parse_args()
    root = Path(args.root).resolve()
    try:
        manifest = package(root, root / 'build/verification/M0-M5', root / args.output)
    except (OSError, ValueError, json.JSONDecodeError) as e:
        print(f'[FAIL] Could not package evidence: {e}', file=sys.stderr)
        return 2
    print(f'[EVIDENCE] {root / args.output}')
    print(f'[STATUS] {manifest["dotnetBuildAndTests"]} (not a manual acceptance result)')
    print(f'[EVIDENCE] {manifest["evidenceConsistency"]}')
    print(f'[FILES] {len(manifest["files"])} logs/TRX/JSON and {manifest["sourceFileCount"]} hashed source files')
    print('[PRIVACY] Review log files and the archive before sharing; local paths may appear in build errors.')
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
