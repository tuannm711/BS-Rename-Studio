# M5 v3.4 — Windows build evidence collection

## Scope and trust boundary

This is a build/test diagnostic aid, **not** a file renamer and **not** a release approval.
No rename, copy, move, delete, Undo or Recovery operation is enabled by this change.
The candidate still requires Windows .NET build/xUnit, native handle tests, metadata tool smoke and WPF verification.

## One-click procedure on a Windows 11 x64 test machine

1. Extract the source ZIP to a local folder (do not run from inside the ZIP).
2. Install **.NET 10 SDK**, **PowerShell 7** (`pwsh`) and **Python 3**. Internet is required for the first NuGet restore.
3. Double-click `Verify-on-Windows.cmd`. It runs the existing full Windows gate, separately verifies UnitTests and ContractTests TRX, then creates `SmartRename_Windows_Verification_Evidence.zip` in the source root.
4. Inspect the logs before sharing; they can contain your local directory paths. The evidence ZIP contains ONLY logs, TRX and JSON from `build/verification/M0-M5`, plus a manifest with SHA-256 hashes of each included file and a digest of source files (not source contents).
5. If build or tests fail, the ZIP is still produced so the exact failure can be diagnosed. A green status for build+tests is not an acceptance of the WPF UI, Win32 rename integration or user-file safety.

## Evidence contract

- `evidence-manifest.json` lists `dotnetBuildAndTests` as reported by the verifier and SHA-256 for each log/TRX/JSON.
- `sourceFingerprintSha256` binds evidence to the specific `.cs`, `.csproj`, `.xaml`, `.slnx`, `.props`, `.targets` plus validation scripts and CI workflow contents from the extracted candidate.
- No user files are scanned by the packaging utility, and output remains local.
- The evidence packer fails if the evidence tree contains symlinks, exceeds 100 MiB or is outside the canonical build path.
- Do not claim M0–M5 accepted without Windows .NET evidence and manual acceptance gates.

## Direct command alternative

```powershell
pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1
python .\build\scripts\package_windows_evidence.py
```


## Updated evidence requirement (v3.6)

The verifier records a source fingerprint before restore/build and verifies it after both tests.
The offline package independently compares this saved build-time fingerprint to the current source.
A changed or missing fingerprint yields FAILED_OR_INCOMPLETE even with valid TRX (see `m5-source-bound-build-evidence-v3.6.md`).
