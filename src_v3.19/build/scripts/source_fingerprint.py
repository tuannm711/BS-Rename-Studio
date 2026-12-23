"""Record or verify SHA-256 fingerprint of source inputs for the Windows gate.

Does NOT build or modify a user file; only stores a JSON proof in the
build/verification directory. Packaging must compare this same fingerprint.
"""
from __future__ import annotations
import argparse
import json
from pathlib import Path
import sys
from package_windows_evidence import source_digest


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument('--root', default='.')
    actions = parser.add_mutually_exclusive_group(required=True)
    actions.add_argument('--write', help='Write a fingerprint JSON file')
    actions.add_argument('--verify', help='Compare current source to a fingerprint JSON file')
    args = parser.parse_args()
    try:
        root = Path(args.root).resolve(strict=True)
        digest, files = source_digest(root)
        if args.write:
            output = Path(args.write).resolve()
            # A build-gate report is only allowed under the verification tree.
            evidence = root / 'build' / 'verification' / 'M0-M5'
            if not output.is_relative_to(evidence):
                raise ValueError('Fingerprint report must remain in M0-M5 verification folder.')
            output.parent.mkdir(parents=True, exist_ok=True)
            output.write_text(json.dumps({'schema': 1, 'sourceFingerprintSha256': digest,
                                          'sourceFileCount': files}, indent=2), encoding='utf-8')
            print(f'[SOURCE] Recorded {files} source files: {digest}')
            return 0
        recorded = json.loads(Path(args.verify).read_text(encoding='utf-8-sig'))
        if not isinstance(recorded, dict) or recorded.get('schema') != 1 or \
           recorded.get('sourceFingerprintSha256') != digest or \
           recorded.get('sourceFileCount') != files:
            print('[FAIL] Source has changed since build verification started.', file=sys.stderr)
            return 1
        print(f'[SOURCE] Unchanged fingerprint for {files} source files: {digest}')
        return 0
    except (OSError, ValueError, json.JSONDecodeError) as exc:
        print(f'[FAIL] Source fingerprint unavailable: {exc}', file=sys.stderr)
        return 2


if __name__ == '__main__':
    raise SystemExit(main())
