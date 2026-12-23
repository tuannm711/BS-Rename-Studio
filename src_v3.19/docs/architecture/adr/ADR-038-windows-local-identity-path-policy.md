# ADR-038 — Conservative local file-identity observation namespace (M5 v3.3)

**Status:** Accepted as provisional design; source candidate **NOT built/tested on Windows**. 2026-11-01.

## Context

`WindowsHandleBoundRenamePrimitive` deliberately accepts only canonical local Windows drive paths. The earlier read-only `WindowsHandleIdentityReader` accepted other fully-qualified names (including UNC, device/extended paths, and NTFS alternate data stream syntax). This inconsistency could result in treating an identity observation as relevant to a later operation for which the native mutation boundary would refuse the path.

## Decision

Before any Win32 `CreateFileW` call, the reader now permits only exact canonical `X:\...` paths and volume roots `X:\`. It rejects UNC and `\\?\` / `\\.\` namespaces, ADS colons after the drive colon, mixed slash components, empty and relative segments, trailing dot/space components, and Win32 DOS-device aliases in **every** path component. `Path.GetFullPath` must preserve the exact input string. Non-conforming paths return `Unavailable / NonCanonicalPath` without opening a handle.

This is a narrow, fail-closed read boundary. File enumeration and workspace browsing may still index files whose File ID is unavailable, including network shares, but such files cannot pass M5 execution-design identity auditing. The feature does not create a lock and does not authorize any mutation.

## Verification and evidence

- New Windows xUnit cases in `M5FileIdentityAuditTests.cs` exercise rejected input forms and positive volume root/local-file observation on a temporary file.
- `verify_v33_identity_path_boundary.py` checks the source policy; its negative mutation tests are **Python static tests**, not C# execution.
- Windows CI invokes the complete `verify-current-windows.ps1` plus the independent policy check. Build/xUnit/WPF and actual Windows API behavior remain pending.

## Consequences and limitations

Mapped/network and extended-length paths remain unsupported for M5 execution and must not be misrepresented as safely executable. A future feature for those namespaces requires explicit design and Windows tests. This still cannot eliminate TOCTOU between observation and mutation. M5 batch execution remains unwired and unavailable; Undo/Recovery are not implemented.
