# Single-release roadmap — M0 through M7

| Milestone | Target | Status |
|---|---|---|
| M0 | SRS-001 solution, references, CI; SRS-002 models/interfaces/DI | Scaffold produced; Windows build pending |
| M1 | SRS-003 SQLite, SRS-004 scanner, SRS-005 UI workspace | Candidate SRS-003/004/005 authored; static checks only, not accepted |
| M2 | SRS-006 rules, SRS-007 evaluator, SRS-008 preview | Read-only advanced candidate v0.8; C# build/test not verified; complex conditions and metadata sorting remain |
| M3 | SRS-009–014 complete metadata | Core/provider/Inspector candidate v0.9 + Metadata Rule Builder candidate v1.0; no Windows build, not accepted; full raw-tag and fixture coverage pending |
| M4 | SRS-015–016 Excel/CSV, XLS, mapping | Not started |
| M5 | SRS-017–020 planner, journal, executor, recovery | Not started |
| M6 | SRS-021–023 presets, CLI/Explorer, install/portable | Not started |
| M7 | SRS-024 perf, security, accessibility, release | Not started |

**One release only:** V1+V2 merged, metadata and Excel/CSV required before any release. Work progresses by issue; do not advance without M0 Windows CI green.
