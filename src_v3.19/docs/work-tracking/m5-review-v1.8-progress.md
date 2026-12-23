# M5 v1.8 — Short-lived read-only review manifest

**Status:** Source candidate — no Windows .NET compilation/xUnit/WPF verification, no user-file writes.

## Implemented in source

- `OperationReviewModels.cs`: review rows, draft and explicit acknowledgement outcomes; not an `ApprovedOperationPlan`.
- `ValidatedPreviewDigest.cs`: shared fingerprint calculator extracted from the existing M2 validation service, preserving M2 serialization.
- `ReadOnlyOperationReviewService.cs`: recompute preview fingerprint, re-run read-only preflight, compare rows, bound memory/expiry, require affirmative consent, prevent duplicate acknowledgements, append a privacy-minimal `ReviewAcknowledged` journal event.
- `IOperationReviewService` API and SQLite allowlisted event; no change to journal tables or schema version.
- xUnit source test suite `M5ReadOnlyReviewTests.cs`: ordinary review, stale content, forged digest, separate staging consent, expiry, preflight mismatch, journal failure, cancellation, and supersession.
- Python static gate and Windows verification step updated.

## Acceptance and open issues

- Windows .NET 10 restore/build/xUnit and interactive WPF checks NOT RUN in this environment; M0–M4 remain not formally accepted.
- ExifTool real corpus test, Windows file identity APIs and operation execution/Undo are NOT implemented/accepted.
- No user-facing approval UI yet; service API is not wired to WPF. Do not claim files can be renamed.
- In-memory review is lost on process restart; journal is evidence of acknowledged intent, not permission to execute later.
- Preflight is not atomic with the filesystem. This is intentionally read-only; M5 cannot execute based on this acknowledgement.

## Next work

1. Run full Windows gate and fix any compiler/test issues discovered.
2. Design Windows-handle file identity, protected target reservation and no-overwrite executor with a verified authorization boundary.
3. Extend UI with a read-only per-row review dialog and explicit staging acknowledgement, without enabling file writes until a separate Windows security gate is accepted.
4. Build crash injection and rollback/recovery test matrix before any production rename.
