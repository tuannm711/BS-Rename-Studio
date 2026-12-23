# M5 v2.6 — Physical staging candidate preparation (source candidate)

Date: 2026-10-31. **NOT build-verified or accepted.**

- Introduced a domain-only read-only staging-candidate model with explicit `HasReservedPhysicalNames=false`, `CanExecuteFileMutation=false`, `CanAutomaticallyRecover=false`.
- Added new application contract `IReadOnlyPhysicalStagingPreparationService` and injected testable random token source.
- Implemented bounded cryptographic candidate generation for each validated symbolic staging slot. Rebuilds schedule, rejects stale/tampered/different steps; requires scan-time File ID, stable parent chain without reparse, stable source read and two missing-name observations. Incomplete batch yields no partial usable candidates.
- Added pure fake-reader xUnit scenarios: A↔B, occupied candidate retry, eight-collision limit, unknown candidate state, changed source File ID, reparse parent, unstable reads, stale plan, no-stage case, invalid token, cancellation.
- Added new static verification script and registered it in Windows verification.
- Source-side only. Does NOT reserve filenames, journal an actual temporary path, execute rename, allow Undo, or fix unresolved staging recovery from v2.5.
- Windows `dotnet build`, xUnit, Win32 tests, UI smoke remain **NOT RUN**. Do not mark M0–M5 accepted.

Next: run full build/test on Windows; design execution-time no-overwrite staging + durable physical path journal before adding mutation orchestration. Only then pursue crash-safe Undo/recovery.
