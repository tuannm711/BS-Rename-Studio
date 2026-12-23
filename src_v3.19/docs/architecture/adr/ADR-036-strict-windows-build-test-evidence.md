# ADR-036 — Require real test-run evidence for M0–M5 Windows acceptance

Date: 2026-11-01  
Status: Proposed, pending Windows execution

## Context

The application has accumulated several source-only milestones without a Windows .NET build. Earlier automation treated a zero exit code from solution-wide `dotnet test` as adequate proof of test execution and retained a stale source-candidate label. A test process can exit without discovering expected test assemblies or test cases.

## Decision

Before setting `dotnetBuildAndTests=PASS`, the verification script shall run both the UnitTests and ContractTests projects separately and generate fresh TRX files in distinct directories. The TRX verifier must reject absent, malformed, failed, empty, incomplete or inconsistent test evidence. A copy of the evidence report and step logs shall be retained. CI may test the TRX parser on Linux, but may not count those tests as Windows acceptance. The manual WPF, media metadata, Windows handle-rename fixture and interruption gates remain independent blockers.

## Consequences

- More reliable CI failure detection and a trustworthy artifact to bring back for debugging.
- Additional gate steps and XML parser maintenance.
- Zero advancement of the real file mutation capability; no new executor or automatic Undo/Recovery.
- Windows .NET build/xUnit tests are **still NOT RUN** in the authoring environment.
