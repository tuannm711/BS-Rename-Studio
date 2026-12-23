# M5 — Read-only execution preflight v1.6

**Date:** 2026-10-31  
**State:** SOURCE CANDIDATE — not built/tested using .NET; M0–M4 remain unaccepted.

## Implemented in this source candidate

- Domain transport types for preflight observation and non-authorizing results.
- Application contracts separating read-only preflight from future mutation/approval.
- Filesystem adapter reading attributes, size and last-write timestamp only.
- Fail-closed preflight service for source freshness, reparse points, absolute paths, root containment and destination occupancy.
- Detect rename chains, cycles and case-only rename staging requirements (no temporary files or file writes).
- Skip no-ops, including unchanged directories, without enabling directory rename.
- xUnit test source for swap cycles, occupied destinations, missing/changed sources, reparse ancestors, no-ops, case-only, mismatched IDs and unsupported directory renames.

## Not implemented / not claimed

- Real rename/move/copy, journaling, undo, recovery, approval tokens, OS file identity, atomic multi-step commits.
- C# build, Windows xUnit, WPF smoke; no .NET SDK in authoring environment.
- Full Windows file name edge cases during preflight; input preview validator remains the first gate, executor MUST revalidate.
- Directory rename or cross-folder move planning (explicit blocking on this slice).

## Next steps

1. Run Windows verifier, fix compile/xUnit problems and capture actual logs.
2. Design journal schema and OS file identity guard; include root/target security and TOCTOU rechecks.
3. Implement staged execution **only** after Windows tests and recovery simulations pass, with separate user approval.
