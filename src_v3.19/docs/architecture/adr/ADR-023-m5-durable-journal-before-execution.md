# ADR-023 — M5 append-only operation journal before execution

**Status:** Candidate; requires Windows .NET 10/xUnit and durability smoke testing  
**Date:** 2026-10-31

## Context

ADR-022 provides a read-only filesystem preflight. It cannot authorize real changes. A crash between a future file operation and its completion event leaves an ambiguous filesystem state. M5 needs reliable ordered intent/evidence **before** enabling execution.

## Decision

- Implement `SqliteOperationJournal` behind existing `IOperationJournal`; expose separate `IOperationJournalReader` for audit/replay. Store it in a **separate** `operations.db`, never in `workspace.db` or inside user-selected source folders.
- Schema version 1 has an append-only `OperationEvents` table and an independently updated `OperationHeads` row with `(OperationId, Sequence)` primary key, timestamp, event type, JSON object, previous digest and SHA-256 digest. Reject newer, unversioned pre-populated databases rather than silently migrating or deleting them.
- Every append must use one SQLite transaction, WAL mode and `synchronous=FULL`, with serialized write access. Before appending, verify existing event sequence and integrity. A failed append must not issue success feedback.
- Limit event types to an explicit vocabulary; JSON values are capped at 64 KiB and object-root only. Event JSON may contain local paths. Do not put its raw body in ordinary logs or telemetry. The journal is local and must be protected with normal Windows user-directory permissions.
- Hash chaining is **accidental corruption detection**, not tamper-proof authentication; a user who can rewrite the entire DB can recompute all hashes. Truncated tail events can be detected by an intact `OperationHeads` row, but this is not a trusted remote witness and both tables can be rewritten by an attacker. Recovery must inspect current filesystem state even if journal verification passes.
- This source candidate does **not** write to user files, issue operation approval, consider a step verified, automatically undo, or interpret `ApprovedOperationPlan` as trustworthy.
- Do not wire the journal to a live `File.Move` service until the application has an unforgeable approval boundary, locked OS identity or equivalent strong revalidation, safe target reservation, explicit execution protocol and Windows integration tests.

## Verification

1. `python build/scripts/verify_m5_journal.py` must pass (static evidence only).
2. Windows .NET 10 build + xUnit `M5OperationJournalTests` must pass (SQLite round trip, concurrent append, corrupt payload, cancellation, newer schema).
3. Durability smoke: abort the test process after an intent append and verify it remains after restart. Simulate torn operations separately; journal alone does not provide transactional filesystem semantics.
4. Never treat static checks or passing journal tests as permission to enable user-file mutations.
