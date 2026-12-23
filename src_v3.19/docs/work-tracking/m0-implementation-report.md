# SMART RENAME STUDIO — M0 IMPLEMENTATION REPORT

**Date:** 2026-10-31  
**Source:** Functional Spec v0.2; Technical Architecture v0.3; Codex Handoff M0  
**Scope:** SRS-001 and SRS-002 only. The full project remains ONE unified release (V1+V2).

## 1. Artifacts created

- `SmartRenameStudio.slnx`, `global.json`, `Directory.Build.props`, `Directory.Packages.props`, `.editorconfig`, `.gitignore`.
- 13 production C# projects: Domain, Application, Rules, Metadata, ExifTool, Ffprobe, Documents, Mapping, Filesystem, Persistence, Windows, CLI, Desktop.
- Two test projects: UnitTests and ContractTests; the later E2E, Recovery, UI and Benchmark test suites are only directories with READMEs.
- C# domain records for files/workspace, structured errors, metadata fields and provenance, rule sets, preview, mapping rows, operation plan/journal state types.
- Application interfaces for scanner, metadata providers/service, rule compiler, preview, planner, executor, recovery, mapping and operation journal.
- DI skeleton only registers real `SystemClock`. Other modules do not register dummy implementations.
- Desktop 8-tab WPF shell with explicit non-functional labels; CLI returns code 2 and says not implemented.
- Windows GitHub Actions CI, architecture static checker, issue-tracking docs and ADR-009 proposal.

## 2. Local validation — verbatim

Execution environment: Debian GNU/Linux 13, no `dotnet` executable installed.  

Command: `python build/scripts/verify_dependencies.py`  
Output:

```text
PASS: 15 project files, 29 references, no project cycles.
```

Additional Python structural validation: parsed all `.csproj`, `.slnx`, `.xaml`, `.props`; resolved local references and verified package version entries.

```text
STATIC QA: package versions, project references, required documents: PASS
Projects 15 C# files 25
```

## 3. Not executed (do not claim PASS)

```powershell
dotnet restore SmartRenameStudio.slnx
dotnet build SmartRenameStudio.slnx -c Release --no-restore
dotnet test SmartRenameStudio.slnx -c Release --no-build --no-restore
```

These MUST be executed on Windows with .NET 10 SDK and GitHub Actions. Unit/contract test sources exist, but the tests were not executed. M0 exit gate not met. Real rename/metadata/parser/SQLite implementation is NOT provided.

## 4. Acceptance status

| Criterion | Status |
|---|---|
| Source scaffold, central NuGet config, project boundaries | PREPARED |
| Structured errors / immutable records / application contracts | PREPARED, NOT COMPILED |
| WPF shell | PREPARED, NOT COMPILED |
| Windows CI workflow | PREPARED, NOT RUN |
| No cyclic project references | PASS static checker |
| Clean Windows build and unit/contract tests | PENDING |
| Safe rename / metadata / Excel/CSV / recovery functions | NOT IMPLEMENTED, later milestones |

## 5. Known risks & ADR

- ADR-009 (plan approval): an `ApprovedOperationPlan` transport model can be constructed by callers; the M5 executor must use a real authorization service with persistence/snapshot rechecks.
- Current model types and interfaces are designed for M0 but must be compiled and evaluated against the entire pipeline before being considered stable.
- Third-party executable binary licenses and redistributability must be verified in M3/M7.
- The current UI is a navigation shell, NOT the HTML functional prototype ported to production.

## 6. Precise next Codex task

**Task SRS-001/SRS-002 — Windows M0 verification and corrections.**

1. On Windows with .NET 10 SDK, run architecture checker, restore, build, test and capture complete outputs; ensure WPF shell starts.
2. Correct only compile/contract/reference/package/test issues that arise within SRS-001 and SRS-002. Avoid implementing M1/M2/M3 features before the gate.
3. Check serialization contracts, DI registration and errors from real test results, and update ADRs if changes are necessary.
4. Update `current-work.md`, `work-debt.md` and this report with actual environment, commands, results, files changed.
5. Only after CI green, mark M0 complete and plan SRS-003 (SQLite migration) and SRS-004 (safe scanner).
