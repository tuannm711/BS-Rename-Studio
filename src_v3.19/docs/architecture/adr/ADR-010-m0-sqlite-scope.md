# ADR-010 — Resolve M0/M1 SQLite milestone wording

**Status:** Proposed / clarification required before marking M0 complete  
**Date:** 2026-10-31

## Conflict

The technical specification v0.3 milestone summary (`§J`) mentions *SQLite migrations* under M0, but the more detailed issue backlog (`§J1`) assigns those migrations to `SRS-003` and the explicitly scoped Codex handoff authorizes only `SRS-001` and `SRS-002` at M0. The current tracking and original M0 report reflect this narrower handoff.

## Proposed resolution

- M0 exit checks apply to SRS-001/002 only (solution, contracts, tests, CI, UI shell).
- SRS-003 (SQLite migrations and workspace persistence) is the FIRST task in M1 after Windows build/test and manual WPF smoke gates.
- `docs/product/technical-spec-v0.3.md` stays unchanged until the wording is explicitly reconciled.
- This is a sequencing clarification, not removal of SQLite or any merged V1+V2 functionality.

## Effect

No SQLite adapter was added during M0 verification hardening. M0 remains **in progress** pending Windows evidence.
