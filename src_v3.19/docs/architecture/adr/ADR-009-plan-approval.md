# ADR-009 — plan approval authorization boundary

Status: **Proposed**, 2026-10-31

Issue: `ApprovedOperationPlan` is an immutable transport record, but callers can construct it. This record alone does not authorize file mutation.

Recommended decision for M5: create application-side `IApprovalService` that issues a scoped internal capability after preview digest revalidation, risk acknowledgement, and filesystem precondition check. Executor entry point validates the approval against persisted plan authorization and journal state. CLI and UI must not bypass this step. No implementation until M5; never assume `record ApprovedOperationPlan` is sufficient authorization.
