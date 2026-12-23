//! Low-level file-system operations.
//!
//! - [`rename_no_replace`] uses `MoveFileExW` **without** `MOVEFILE_REPLACE_EXISTING`,
//!   so the OS itself refuses to overwrite an existing target. (`std::fs::rename`
//!   on Windows *does* replace, which is why it is never used for user files.)
//! - [`identity`] returns the volume serial + file index, which survives renames
//!   and lets the executor and undo prove "this is still the same file".
//! - Long paths are passed with the `\\?\` prefix.

use serde::{Deserialize, Serialize};
use std::io;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FileIdentity {
    pub volume: u64,
    pub index: u64,
}

/// Add the `\\?\` prefix to absolute paths so names over 260 characters work.
pub fn long_path(p: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        let s = p.as_os_str().to_string_lossy();
        if s.starts_with(r"\\?\") {
            return p.to_path_buf();
        }
        // `\\?\` turns off Win32 path parsing, so the path must already be
        // absolute with backslashes and no `.`/`..`: let Windows normalise it first.
        let abs = std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf());
        let s = abs.as_os_str().to_string_lossy().into_owned();
        if !abs.is_absolute() {
            return abs;
        }
        if let Some(unc) = s.strip_prefix(r"\\") {
            return PathBuf::from(format!(r"\\?\UNC\{unc}"));
        }
        PathBuf::from(format!(r"\\?\{s}"))
    }
    #[cfg(not(windows))]
    {
        p.to_path_buf()
    }
}

/// True if something exists at `p` (without following links).
pub fn exists(p: &Path) -> bool {
    std::fs::symlink_metadata(long_path(p)).is_ok()
}

#[cfg(windows)]
mod win {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, GetFileInformationByHandle, MoveFileExW, BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS,
        FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };

    fn wide(p: &Path) -> Vec<u16> {
        long_path(p).as_os_str().encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn identity(p: &Path) -> io::Result<FileIdentity> {
        let w = wide(p);
        unsafe {
            let h = CreateFileW(
                w.as_ptr(),
                0,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                std::ptr::null_mut(),
            );
            if h == INVALID_HANDLE_VALUE {
                return Err(io::Error::last_os_error());
            }
            let mut info: BY_HANDLE_FILE_INFORMATION = std::mem::zeroed();
            let ok = GetFileInformationByHandle(h, &mut info);
            let err = if ok == 0 { Some(io::Error::last_os_error()) } else { None };
            CloseHandle(h);
            if let Some(e) = err {
                return Err(e);
            }
            Ok(FileIdentity {
                volume: info.dwVolumeSerialNumber as u64,
                index: ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64,
            })
        }
    }

    /// True when another process holds the file open without delete sharing,
    /// which means Windows will refuse to rename it.
    pub fn is_locked(p: &Path) -> bool {
        const DELETE: u32 = 0x0001_0000;
        let w = wide(p);
        unsafe {
            let h = CreateFileW(
                w.as_ptr(),
                DELETE,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                std::ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
                std::ptr::null_mut(),
            );
            if h == INVALID_HANDLE_VALUE {
                let code = GetLastError();
                return code == 32 || code == 33;
            }
            CloseHandle(h);
            false
        }
    }

    pub fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
        let a = wide(from);
        let b = wide(to);
        // dwFlags = 0: no MOVEFILE_REPLACE_EXISTING, no MOVEFILE_COPY_ALLOWED.
        let ok = unsafe { MoveFileExW(a.as_ptr(), b.as_ptr(), 0) };
        if ok == 0 {
            let code = unsafe { GetLastError() };
            return Err(io::Error::from_raw_os_error(code as i32));
        }
        Ok(())
    }
}

#[cfg(windows)]
pub use win::{identity, is_locked, rename_no_replace};

#[cfg(not(windows))]
pub fn identity(p: &Path) -> io::Result<FileIdentity> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::symlink_metadata(p)?;
    Ok(FileIdentity { volume: m.dev(), index: m.ino() })
}

#[cfg(not(windows))]
pub fn is_locked(_p: &Path) -> bool {
    false
}

#[cfg(not(windows))]
pub fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
    if exists(to) {
        return Err(io::Error::from(io::ErrorKind::AlreadyExists));
    }
    std::fs::rename(from, to)
}

/// Human explanation for OS errors that matter when renaming.
pub fn explain(e: &io::Error) -> (String, String) {
    match e.raw_os_error() {
        Some(2) | Some(3) => ("Không còn thấy file nguồn".into(), "Source file no longer exists".into()),
        Some(5) => ("Không có quyền ghi (bị chặn bởi quyền truy cập hoặc thuộc tính chỉ đọc)".into(), "Access denied".into()),
        Some(32) | Some(33) => ("File đang bị ứng dụng khác mở/khoá".into(), "File is locked by another application".into()),
        Some(80) | Some(183) => ("Tên đích đã tồn tại — không ghi đè".into(), "Target already exists — not overwritten".into()),
        Some(17) => ("Không thể đổi tên sang ổ đĩa khác".into(), "Cannot rename across drives".into()),
        Some(123) => ("Tên không hợp lệ với Windows".into(), "Invalid name for Windows".into()),
        Some(206) => ("Đường dẫn quá dài".into(), "Path too long".into()),
        _ => match e.kind() {
            io::ErrorKind::AlreadyExists => ("Tên đích đã tồn tại — không ghi đè".into(), "Target already exists — not overwritten".into()),
            io::ErrorKind::NotFound => ("Không còn thấy file nguồn".into(), "Source file no longer exists".into()),
            io::ErrorKind::PermissionDenied => ("Không có quyền ghi".into(), "Access denied".into()),
            _ => (format!("Lỗi hệ thống: {e}"), format!("System error: {e}")),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_overwrites() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.txt");
        let b = d.path().join("b.txt");
        std::fs::write(&a, "A").unwrap();
        std::fs::write(&b, "B").unwrap();
        let e = rename_no_replace(&a, &b).unwrap_err();
        assert!(explain(&e).0.contains("đã tồn tại"));
        assert_eq!(std::fs::read_to_string(&b).unwrap(), "B");
        assert_eq!(std::fs::read_to_string(&a).unwrap(), "A");
    }

    #[test]
    fn identity_survives_rename() {
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.txt");
        let c = d.path().join("c.txt");
        std::fs::write(&a, "A").unwrap();
        let id = identity(&a).unwrap();
        rename_no_replace(&a, &c).unwrap();
        assert_eq!(identity(&c).unwrap(), id);
        assert!(identity(&a).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn lock_detection() {
        use std::os::windows::fs::OpenOptionsExt;
        let d = tempfile::tempdir().unwrap();
        let a = d.path().join("a.txt");
        std::fs::write(&a, "A").unwrap();
        assert!(!is_locked(&a));
        let h = std::fs::OpenOptions::new().read(true).share_mode(1).open(&a).unwrap();
        assert!(is_locked(&a));
        drop(h);
        assert!(!is_locked(&a));
    }

    #[cfg(windows)]
    #[test]
    fn forward_slashes_and_dots_are_normalised() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("Ảnh Huế")).unwrap();
        std::fs::write(d.path().join("Ảnh Huế").join("a.txt"), "A").unwrap();
        let slashed = format!("{}/Ảnh Huế/./x/../a.txt", d.path().display()).replace('\\', "/");
        assert!(exists(std::path::Path::new(&slashed)), "{slashed}");
        assert!(identity(std::path::Path::new(&slashed)).is_ok());
    }

    #[test]
    fn long_names_work() {
        let d = tempfile::tempdir().unwrap();
        let deep = d.path().join("x".repeat(120)).join("y".repeat(120));
        std::fs::create_dir_all(long_path(&deep)).unwrap();
        let a = deep.join(format!("{}.txt", "a".repeat(100)));
        std::fs::write(long_path(&a), "A").unwrap();
        let b = deep.join(format!("{}.txt", "b".repeat(100)));
        rename_no_replace(&a, &b).unwrap();
        assert!(exists(&b));
        assert!(!exists(&a));
    }
}
