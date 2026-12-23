# M5 v1.9 — read-only WPF review integration

**Status:** Source candidate, not build-verified. No milestone accepted. 2026-10-31.

## Implemented in source

- WPF `OperationReviewWindow.xaml` and code-behind: read-only source/target plan, warnings, digest, expiry, separate staging acknowledgement and explicit non-execution text.
- `WorkspaceViewModel`: retains the exact snapshot + preview, handles read-only preflight, records consent via application service only, revokes reviewability when preview becomes stale, handles errors via existing UI wrapper.
- `WorkspaceMappingViewModel`: invalidates reviews when source/target mapping fields or import settings change and binds validated table previews to the exact Workspace snapshot.
- `WindowsWorkspaceComposition`: wires real M5 preflight and SQLite journal services; deliberately registers no executor.
- Windows verification script and CI updated with a v1.9 static source/XAML integration check.
- ADR-025, manual WPF smoke checklist and updated debt tracking.

## Verification status

- `verify_m5_review_ui.py`: source + XML checks. Results appear in `build/verification/M0-M5/v1.9-linux-static-validation.log`.
- Legacy source policy checks re-run. Results in the same log.
- Windows .NET restore, build, xUnit, WPF smoke: **NOT RUN (SDK/Windows not available here)**.
- Actual rename/copy/move/delete, Undo/Recovery: **NOT IMPLEMENTED**.

## Next

1. Run Windows build/xUnit, resolve all failures and complete WPF smoke; stop calling any milestone accepted until gates pass.
2. Address remaining M2–M4 release debt and design M5 Windows file-handle identity/no-overwrite executor separately.
3. Add durable recovery inspection, verified Undo and crash tests before enabling any file mutation.
4. Continue merged V1+V2 release scope; metadata and mapping remain mandatory.
