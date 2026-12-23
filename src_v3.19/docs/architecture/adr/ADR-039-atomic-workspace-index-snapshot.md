# ADR-039 — Atomic Workspace index snapshot for Preview

Status: PROPOSED, source candidate only (Windows build unverified). 2026-11-01.

## Decision

Load Workspace settings and associated index entries under the same SQLite
transaction through `ReadIndexSnapshotAsync`, return an immutable combined value,
and reject results exceeding the configured preview limit. Keep the original
`LoadWorkspaceAsync` and streaming enumeration for non-Preview operations.

## Rationale

A SHA-256 over individually consistent values is insufficient if those values
were fetched from two different database generations. A read transaction is the
minimum reliable contract for a snapshot used by Rename Preview and Review.

## Consequences

A read transaction remains open while at most 10,001 rows are read; this creates
a bounded lock/snapshot lifetime but does not freeze the physical filesystem.
Preflight and File ID rechecks remain mandatory for any eventual write path.
No user-file mutation is introduced by this ADR.
