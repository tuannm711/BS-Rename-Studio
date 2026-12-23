# ADR-025 — Read-only WPF operation review dialog (v1.9)

**Date:** 2026-10-31  
**Status:** SOURCE CANDIDATE, NOT WINDOWS BUILT OR ACCEPTED.

## Context

M5 v1.8 provides a short-lived, read-only operation review service but no WPF presentation. Human review must show the exact planned source/target paths, warnings and staging implications rather than implicitly accepting an invisible manifest. Acknowledgement is evidence of intent only and does not authorize file changes.

## Decision

1. Create `OperationReviewWindow` as a modal, read-only WPF dialog. Show all proposed source/target rows, the `RequiresTemporaryStaging` flag, issue severity/code/message, manifest digest, review expiration (UTC) and an explicit non-execution warning. The dialog enables confirmation only after a deliberate checkbox; staging requires a separate checkbox. Closing without confirmation performs no journal write.
2. Connect the dialog to `IOperationReviewService` through `WorkspaceViewModel`, not by direct access to SQLite or the filesystem. `WindowsWorkspaceComposition.CreateReadOnlyReview()` wires `ReadOnlyExecutionPreflightService`, `FileSystemPathObservationReader`, `SqliteOperationJournal`, and `SystemWorkspaceClock`. Do **not** register an executor.
3. `SetPreview(snapshot, validatedPreview)` keeps the exact snapshot used in M2/M3/M4 validation. All invalidation paths (Quick/Advanced/Builder/Mapping edits, changes to Workspace) clear the reviewable snapshot and increment the preview revision. Async validation only installs results when the workspace and revision still match; preparation also rejects changes while preflight was running.
4. Opening a review calls `PrepareAsync` again for read-only preflight, including physical source/target collision observations. Rejected reviews display blocking issues but cannot be acknowledged. The modal does not create authorization tokens or write source files.
5. Only after the modal returns affirmative consent does the ViewModel call `AcknowledgeAsync` with the digest, user consent and staging consent. After completion, stale/consumed reviews are not reused; a `Recorded` status only means local journal evidence was appended.
6. No telemetry or persistent UI store of raw file paths; they are shown only on screen for review. The journal service stores digests/counts, not individual path strings.

## Security boundaries and limitations

- Preview and preflight are not durable filesystem reservations; source files can change while the dialog is open. This is still not an executable approval. OS handle identity, protected no-overwrite destination staging, cancellation, durable reconciliation and verified Undo remain blocked for future design and Windows testing.
- Dialog consent at UI level helps avoid accidental clicks; the v1.8 service rechecks expiry, manifest digest, single-use status and the separate staging flag.
- Full source/target paths are intentionally displayed locally for human review, not exported, logged or transmitted. Workstations with other viewers should be treated accordingly.
- Holding the full snapshot in the ViewModel makes review convenient but requires large-workspace memory/load testing; existing preview bounds remain. There is no timer/automatic refresh while the dialog is open.
- New WPF XAML was XML-parsed, but compilation, binding functionality, keyboard accessibility and visual layout remain unverified until tested on Windows 11.

## Acceptance gate

1. `python build/scripts/verify_m5_review_ui.py` and all legacy M0–M5 static gates pass.
2. On Windows with .NET 10 SDK + Python 3, run `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1`, collect build logs and TRX, resolve compiler and test failures.
3. Follow `docs/testing/m5-review-ui-windows-smoke.md`, including unchanged, blocked, stale, staging and expiry cases.
4. **Do not** enable file writes, Undo or Recovery based on any review acknowledgement.
