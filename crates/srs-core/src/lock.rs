//! One executing run at a time per data folder, across processes.
//!
//! The lock is an exclusive lock that the operating system holds on
//! `journal\\.lock` and drops when the process ends, however it ends. The file
//! itself stays: its presence means nothing.

use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::Path;
use std::time::{Duration, Instant};

pub struct RunLock {
    _file: File,
}

fn open(dir: &Path) -> io::Result<File> {
    std::fs::create_dir_all(dir)?;
    OpenOptions::new().create(true).truncate(false).read(true).write(true).open(dir.join(".lock"))
}

/// The error of a run that could not start because another one is in progress.
fn busy() -> io::Error {
    io::Error::new(io::ErrorKind::WouldBlock, BUSY.1)
}

/// What to tell the user (Vietnamese, English).
pub const BUSY: (&str, &str) = ("Một cửa sổ khác đang đổi tên file — hãy đợi chạy xong rồi thử lại", "Another window is renaming files — try again when it is done");

/// True when `e` comes from [`RunLock::acquire`] finding the lock taken.
pub fn is_busy(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::WouldBlock
}

impl RunLock {
    /// Take the lock, or fail with an [`is_busy`] error. It retries for a moment,
    /// because [`held`] in another window takes the lock for an instant.
    pub fn acquire(dir: &Path) -> io::Result<RunLock> {
        let file = open(dir)?;
        let start = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(RunLock { _file: file }),
                Err(TryLockError::WouldBlock) if start.elapsed() < Duration::from_millis(300) => std::thread::sleep(Duration::from_millis(20)),
                Err(TryLockError::WouldBlock) => return Err(busy()),
                Err(TryLockError::Error(e)) => return Err(e),
            }
        }
    }
}

/// Is a run in progress, in this process or another one?
pub fn held(dir: &Path) -> bool {
    let Ok(file) = OpenOptions::new().read(true).write(true).open(dir.join(".lock")) else { return false };
    matches!(file.try_lock(), Err(TryLockError::WouldBlock))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_holder_at_a_time() {
        let d = tempfile::tempdir().unwrap();
        assert!(!held(d.path()));
        let a = RunLock::acquire(d.path()).unwrap();
        assert!(held(d.path()));
        assert!(is_busy(&RunLock::acquire(d.path()).err().unwrap()));
        drop(a);
        assert!(!held(d.path()));
        RunLock::acquire(d.path()).unwrap();
    }
}
