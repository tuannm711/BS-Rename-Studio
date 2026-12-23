# M5 v2.7 — Durable staging intent (source candidate)

Date: 2026-10-31. Not accepted. Built on v2.6.

Implemented:
- Shared canonical digest calculator for physical stage candidates.
- `IDurableStagingIntentService` and standalone intent journal (header, ordered candidate events, final seal).
- Reopen/inspect with integrity/digest and semantic validation, fail-closed on partial/malformed events.
- Local full path evidence deliberately kept out of UI/telemetry; no file write execution or recovery API.
- 8 new xUnit test cases authored; existing Windows gate now includes v2.7 source check.

Validation:
- Python static checks executed, logs in build/verification/M0-M5.
- `.NET restore/build/test`: NOT RUN — SDK not present in this environment.
- Windows API runtime/WPF manual smoke: NOT RUN.

Unresolved: v2.7 still only records preparation intent, never physically reserves an empty name or invokes rename. Physical execution needs actual .NET Windows tests, handle-bound no-overwrite with fresh identities and crash-safe per-step journal+reconciliation. Undo/Recovery remains unimplemented.

One merged V1+V2 release remains required; M0-M5 formally accepted milestone count is zero.
