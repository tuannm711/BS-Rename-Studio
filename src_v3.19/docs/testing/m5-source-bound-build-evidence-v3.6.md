# M5 v3.6 — Source-bound Windows build evidence

## Change and reason

In v3.5, a locally produced PASS from valid TRX and successful build step names could be bundled
with a **different, subsequently modified** source tree. The packaging script computed a current
fingerprint but did not compare it against the source used at build time. This was an evidence
integrity flaw, not a demonstrated Windows app bug.

v3.6 records a SHA-256 fingerprint (source input paths and bytes) **before** the static/build/test
gate, verifies the same fingerprint **after** both xUnit suites and TRX validation, then refuses to
report PASS during packaging if the current source differs from `verification-summary.json`.

## Invariants

- Build gate stores `sourceFingerprintSha256` in `verification-summary.json` and
  `source-fingerprint.json` under `build/verification/M0-M5/`.
- `package_windows_evidence.py` re-verifies TRX, successful build/test steps **and source digest**.
- Any absent, modified, stale or mismatched fingerprint produces `FAILED_OR_INCOMPLETE` in the
  evidence ZIP manifest, even if the original summary still claims PASS.
- If the build/test fails, logs still package for diagnosis without asserting acceptance.
- Generated `bin`, `obj`, verification logs and Python cache files do not affect the fingerprint.
- This binds current evidence to the candidate source inputs but is **not a digital signature**
  and does not protect against deliberate editing of both logs and source after the fact.
- No modification to user files, no runtime executor integration and no WPF/Windows acceptance.

## Validation

`python -m unittest discover -s build/scripts -p test_package_windows_evidence.py -v`

`python -m unittest discover -s build/scripts -p test_source_fingerprint.py -v`

Full Windows build remains required: double-click `Verify-on-Windows.cmd` on a Windows test PC
with .NET 10 SDK, Python 3 and PowerShell 7. Review logs for local paths before sharing.
