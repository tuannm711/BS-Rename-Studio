# ADR-035 — Isolated fault-injection reference tests before executable M5

Status: **provisional, requires Windows .NET acceptance** (2026-10-31).

## Decision

Introduce a **separate Python reference-model test suite** in
`build/scripts/m5_fault_injection_sandbox.py`. It creates a fresh private
`tempfile.TemporaryDirectory()` containing disposable files and a SQLite
hash-linked evidence journal; it never accepts user-supplied file paths.
The suite exercises same-directory swaps, cycles, target conflicts and crash
windows both before and after test-only filesystem mutations.

The suite does not invoke the application's unverified C# code, does not
exercise WPF, and does not establish safety of `SetFileInformationByHandle`.
It deliberately uses a POSIX/NTFS *hardlink then unlink* reference sequence to
make the failure windows observable, NOT the future production algorithm. In
particular it can leave *both* paths naming the same file when interrupted.
All nonterminal observations demand **manual review**, and any tampered
journal fails closed. No automatic retry, undo or recovery is implemented.

## Invariants tested

- Source and destination are a single filename beneath a newly created test fixture.
- Occupied target must be rejected without changing contents.
- Journal intent and started events precede the reference mutation.
- An interruption after link creation may produce two filenames referring to one file.
- An interruption after unlink may have completed the physical change even if the
  journal still says started; therefore a started-only event must not trigger retry.
- Hash-chain corruption is rejected instead of interpreted as trusted evidence.
- File contents survive controlled swap and three-file cycles.
- No user workspace, production rename adapter, Desktop or CLI source is called.

## Limits and release gate

The reference model is a separate process with different OS semantics and does
not compile or execute any C# code. Success must **not** be mapped to M5
acceptance. The mandatory outstanding gates are Windows .NET 10 restore, build,
xUnit (including Windows handle tests), WPF smoke, and crash/recovery tests
using `WindowsHandleBoundRenamePrimitive` on private Windows test fixtures.
Future M5 code cannot rely on a successful reference model as execution authority.
