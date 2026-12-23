# Windows safety verification checklist — M5 v2.3 internal primitive

**No end-user file-rename functionality is enabled. Tests are permitted ONLY in a newly created, temporary, GUID-named sandbox folder.** Do not use documents, photo archives, synced folders, or production NAS shares for these tests.

## Automated first

1. On Windows 11 with .NET 10 SDK and Python 3, run:
   `pwsh -NoProfile -File .\build\scripts\verify-current-windows.ps1`
2. Preserve `build/verification/M0-M5/verification-summary.json`, build logs, TRX logs, Windows version and volume type.
3. Confirm xUnit cases including `M5HandleRenamePrimitiveTests` pass. Confirm the test fixture folder exists only during testing and is removed afterwards.

## Targeted manual / independent follow-up

- NTFS temporary file, Unicode rename: source removed, destination has exactly the same bytes and File ID.
- Existing target: target content and source content both unchanged; no replacement, even under concurrent attempts.
- Source swapped for different file after baseline read: operation fails and neither file is lost.
- Reserved names and ADS, source and destination on different parents: rejected before rename syscall.
- Case-only changes and hard-linked files: test independently; not accepted automatically from generic successful primitive tests.
- ACL denied, read-only attributes, other process holding handles, reparse root and parent changes: fail safely.
- Interrupt process immediately before/after rename: inspect actual file layout; no automatic undo exists and recovery remains a blocker.
- Do not turn on an Execute button merely because these tests pass. Execution batch approval and durable state transitions are missing.

## Release restrictions

- No mutation of user files or integration with UI/CLI; this internal class is an isolated building block only.
- Windows parent name-to-object race remains, as does crash-before-journal-commit ambiguity.
- Approval, physical staging, durable per-step journal and Undo/Recovery must be implemented and verified before enabling the actual feature.
