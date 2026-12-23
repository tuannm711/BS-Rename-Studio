# ADR-043 — Read-only physical checkpoint for a verified direct-rename prefix

Status: **Candidate; not built or tested on Windows.** Date: 2026-11-02.

## Decision

Add an isolated read-only `ReadOnlyVerifiedPrefixDiskCheckpointService` to bridge
logical interrupted Undo simulation (ADR-042) and physical inspection. It accepts
an operation identifier, original snapshot/preview/preflight/schedule, and obtains
its own evidence through `IReadOnlyExecutionStateInspector`. The inspector is
responsible for hash-checking the journal before replay. The service rebuilds the
forward schedule via the interrupted-prefix simulator, then reconstructs expected
physical occupancy after the contiguous `Verified` prefix.

It observes every original and proposed destination path **twice** using
`IWindowsFileIdentityReader`, and similarly observes all parent directories.
Expected occupants must match the scanned Windows 128-bit File ID and recorded
size/last-write metadata, and all expected-vacant locations must be missing.
Any reparse-point parent/leaf, missing/changed identity, occupied destination,
unstable observation, duplicate identity, noncanonical path, case alias or
incomplete journal assessment causes an advisory rejection.

**A verified staging step is unsupported**: a symbolic slot has no trustworthy
physical pathname. Its mere presence in the already-executed prefix prevents a
positive checkpoint even after the logical plan finalizes it. A later design
must journal and independently verify the exact physical staging pathname and
identity before relaxing this restriction.

## Critical safety boundary

This is **not an atomic filesystem snapshot**: a third party can modify files
between observations and after the report is produced (TOCTOU / ABA). A valid
Windows File ID and a hash-verified journal do **not** prove a rename was caused
by our application, that a file's content is unchanged, or that a future Undo
is safe. The diagnostic digest binds the verified prefix, observed leaves AND
observed ancestor directory identities. The result is information only. All `CanExecuteFileMutation`,
`CanAutomaticallyUndo`, `CanAutomaticallyResume`, `CanAutomaticallyRecover`,
`HasHeldFileLocks` and `IsAtomicDiskSnapshot` flags stay false. No WPF/CLI,
`IOperationExecutor` or `IRecoveryService` connection is added.

## Acceptance requirements

- Run .NET 10 restore/build and both xUnit suites on Windows.
- Exercise the real Windows handle reader against moved/replaced files,
  external collisions, reparse parents, case-only renames and staging interrupts.
- Only after reliable journaling, handle-bound rename and crash/fault recovery
  pass dedicated Windows fault injection can the product consider safe mutations.
