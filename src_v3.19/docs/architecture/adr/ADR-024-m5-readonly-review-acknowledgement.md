# ADR-024 — M5 short-lived read-only operation review (v1.8)

**Date:** 2026-10-31  
**Status:** Candidate only; requires .NET 10 Windows build, xUnit, WPF smoke. No filesystem mutation is authorized.

## Context

M5 v1.6 can only inspect the filesystem at one instant. M5 v1.7 stores append-only, locally auditable events. Neither service proves a preview came from the current Workspace, nor can it present a concrete list of proposed source/target operations for explicit human review. The transport record `ApprovedOperationPlan` is public and constructible; treating it as a capability would be unsafe.

## Decision

Implement `ReadOnlyOperationReviewService` in Application, backed by `IExecutionPreflightService`, the shared `ValidatedPreviewDigest` and `IOperationJournal`.

1. **Read-only manifest.** The review requires a valid preview whose content hash is recomputed against the Workspace snapshot using the exact canonical M2 preview algorithm, including rule configuration, per-file size/time/identity and proposed final targets. It calls preflight again and compares each preflight source/target/file ID/no-op status with the validated preview.
2. **Do not store unsafe reviews.** Any preflight blocking issue, mismatched preview, invalid file ID, zero active steps or batch over 10,000 makes the result non-reviewable. This review is not a live file-handle identity check; it can be stale immediately after creation.
3. **Manifest.** Generate a cryptographically random review ID and a SHA-256 digest over length-delimited serialized workspace ID, snapshot digest, preview digest, registry and mapping digests, expiry, and ordered file source/target/staging rows. The digest is an *integrity fingerprint*, not a MAC or authorization signature.
4. **Explicit acknowledgement.** The application must receive an affirmative user input and an exact manifest digest. Review expires after 10 minutes (configurable maximum one hour); if staging is required, an additional affirmative input is required. Each review can be acknowledged at most once per application process. A newly prepared review of the same workspace supersedes older drafts.
5. **Journal evidence.** Successful acknowledgement appends one `ReviewAcknowledged` event to the v1.7 journal; event content stores only review ID, digests, counts, timestamps, `ReadOnly=true` and `ExecutionAuthorized=false`, not raw paths. Journal error is propagated; the application must not report an acknowledgement as recorded if persistence failed.
6. **No execute path.** Neither `PrepareAsync` nor `AcknowledgeAsync` returns `ApprovedOperationPlan`, an execution token, a file handle, or a mutable operation. No UI action or service is wired to File.Move/Copy/Delete. An acknowledgement only documents user intent and is *not* a durable, unforgeable execution grant.

## Limitations and further safeguards

- M5 still needs file identity from Windows handles, handle-bound revalidation, safe staging/target reservation and a separate non-constructible execution authorization. Avoid trusting a timestamp/size pair or path text against TOCTOU.
- A journal append and a filesystem rename cannot share one transaction; recovery must inspect actual file identity and paths and request confirmation for ambiguous states.
- Journal commit may succeed although the caller observes a subsequent failure; retries require journal event reconciliation before reporting exactly-once durability. Pending review state is in-memory and intentionally discarded after app restart.
- The shared preview hash preserves existing M2 serialization to avoid silently changing persisted previews. It is *not a security primitive*; before real mutation, review serialization should be independently versioned and handle-bound.
- The review service currently has no WPF approval dialog; the source-level service plus tests are a preparatory step, not released functionality.

## Acceptance evidence required

Run `python build/scripts/verify_m5_review.py` for structural checks and `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1` on Windows with .NET 10. Confirm xUnit cases for stale/altered previews, preflight mismatch, expiry, staging warning, consent, journal errors, cancellation and single-use lifecycle. Then manually inspect UI integration and security before any mutation capability is considered. The final release continues to include merged V1+V2, not just M5.
