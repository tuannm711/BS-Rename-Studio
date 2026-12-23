# M5 v2.6 staging candidates — Windows acceptance checklist

Candidate stage only, no writes to user files. Run complete Windows build and xUnit gate, and inspect TRX files. For any actual test that mutates files, use ONLY an isolated, disposable test folder after separate code review; v2.6 candidate generation itself is read-only.

- [ ] `pwsh -NoProfile -File .\\build\\scripts\\verify-current-windows.ps1` succeeded with real logs.
- [ ] All M5PhysicalStagingCandidatesTests passed, and inherited M5 identity/scheduler/reconciliation tests passed.
- [ ] A↔B and 3-cycle yield distinct proposed candidates tied to correct file File IDs.
- [ ] Existing candidate filename produces retry; eight consecutive collisions blocks.
- [ ] Reparse parent, changed File ID, read access failure, unstable observations, stale preflight or schedule all block.
- [ ] Cancellation stops observations; no file created by candidate service.
- [ ] Inspect network share / SMB / path-length behavior; permission and delete-pending errors must fail closed.
- [ ] Verify UI/CLI never expose execute/undo for candidate manifest.
- [ ] Do NOT claim atomic reservation or recovery readiness from passed candidate tests.
