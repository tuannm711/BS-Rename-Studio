//! Folder scanning. Never follows symbolic links or junctions (reparse points),
//! so a rename can never reach files outside the folders the user picked.

use crate::lang::tr;
use crate::fsops;
use crate::model::FileEntry;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

#[derive(Debug, Clone, Copy)]
pub struct ScanOptions {
    pub recursive: bool,
    pub skip_hidden: bool,
    /// Add folders themselves as rename items.
    pub include_folders: bool,
    pub max_files: usize,
}

impl Default for ScanOptions {
    fn default() -> Self {
        ScanOptions { recursive: true, skip_hidden: true, include_folders: false, max_files: 200_000 }
    }
}

#[derive(Debug, Default)]
pub struct ScanResult {
    pub files: Vec<FileEntry>,
    pub skipped: Vec<(PathBuf, String)>,
    pub truncated: bool,
}

const HIDDEN: u32 = 0x2;
const SYSTEM: u32 = 0x4;
const REPARSE: u32 = 0x400;

fn attrs(md: &std::fs::Metadata) -> u32 {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        md.file_attributes()
    }
    #[cfg(not(windows))]
    {
        let _ = md;
        0
    }
}

fn hidden_name(p: &Path) -> bool {
    p.file_name().map(|n| n.to_string_lossy().starts_with('.')).unwrap_or(false) && cfg!(not(windows))
}

/// Scan files and folders. `next_id` hands out stable internal ids.
pub fn scan(inputs: &[PathBuf], opts: ScanOptions, next_id: &AtomicU64, cancel: &AtomicBool, progress: &dyn Fn(usize)) -> ScanResult {
    let mut res = ScanResult::default();
    for input in inputs {
        let input = &std::path::absolute(input).unwrap_or_else(|_| input.clone());
        let md = match std::fs::symlink_metadata(fsops::long_path(input)) {
            Ok(m) => m,
            Err(e) => {
                res.skipped.push((input.clone(), e.to_string()));
                continue;
            }
        };
        if md.file_type().is_symlink() || attrs(&md) & REPARSE != 0 {
            res.skipped.push((input.clone(), tr("Liên kết tượng trưng/junction — không đi theo", "Symbolic link or junction — not followed").into()));
            continue;
        }
        if md.is_file() {
            let root = input.parent().map(|p| p.to_path_buf()).unwrap_or_default();
            push(&mut res, input.clone(), root, &md, next_id, opts);
        } else if md.is_dir() {
            walk(input, input, opts, next_id, cancel, progress, &mut res);
        }
        if res.truncated || cancel.load(Ordering::Relaxed) {
            break;
        }
    }
    res
}

fn push(res: &mut ScanResult, path: PathBuf, root: PathBuf, md: &std::fs::Metadata, next_id: &AtomicU64, opts: ScanOptions) {
    if res.files.len() >= opts.max_files {
        res.truncated = true;
        return;
    }
    let id = next_id.fetch_add(1, Ordering::Relaxed);
    res.files.push(FileEntry::new(id, path, root, md.is_dir(), if md.is_dir() { 0 } else { md.len() }, md.modified().ok(), md.created().ok()));
}

fn walk(dir: &Path, root: &Path, opts: ScanOptions, next_id: &AtomicU64, cancel: &AtomicBool, progress: &dyn Fn(usize), res: &mut ScanResult) {
    let rd = match std::fs::read_dir(fsops::long_path(dir)) {
        Ok(r) => r,
        Err(e) => {
            res.skipped.push((dir.to_path_buf(), e.to_string()));
            return;
        }
    };
    let mut entries: Vec<_> = rd.flatten().collect();
    entries.sort_by_key(|a| a.file_name());
    let mut subdirs = Vec::new();
    for e in entries {
        if cancel.load(Ordering::Relaxed) || res.truncated {
            return;
        }
        let md = match e.metadata() {
            Ok(m) => m,
            Err(err) => {
                res.skipped.push((e.path(), err.to_string()));
                continue;
            }
        };
        let a = attrs(&md);
        let path = dir.join(e.file_name());
        if opts.skip_hidden && (a & (HIDDEN | SYSTEM) != 0 || hidden_name(&path)) {
            continue;
        }
        if md.file_type().is_symlink() || a & REPARSE != 0 {
            res.skipped.push((path, tr("Liên kết tượng trưng/junction — không đi theo", "Symbolic link or junction — not followed").into()));
            continue;
        }
        if md.is_dir() {
            if opts.include_folders {
                push(res, path.clone(), root.to_path_buf(), &md, next_id, opts);
            }
            subdirs.push(path);
        } else {
            push(res, path, root.to_path_buf(), &md, next_id, opts);
        }
        if res.files.len().is_multiple_of(500) {
            progress(res.files.len());
        }
    }
    if opts.recursive {
        for s in subdirs {
            walk(&s, root, opts, next_id, cancel, progress, res);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scans_recursively_with_relative_dirs() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join("Ngày 1")).unwrap();
        std::fs::write(d.path().join("Ảnh bìa.jpg"), "x").unwrap();
        std::fs::write(d.path().join("Ngày 1").join("IMG_1.JPG"), "x").unwrap();
        let ids = AtomicU64::new(1);
        let r = scan(&[d.path().to_path_buf()], ScanOptions::default(), &ids, &AtomicBool::new(false), &|_| {});
        assert_eq!(r.files.len(), 2);
        let img = r.files.iter().find(|f| f.name() == "IMG_1.JPG").unwrap();
        assert_eq!(img.rel_dir(), "Ngày 1");
        let cover = r.files.iter().find(|f| f.name() == "Ảnh bìa.jpg").unwrap();
        assert_eq!(cover.rel_dir(), "");
        let r2 = scan(&[d.path().to_path_buf()], ScanOptions { recursive: false, ..Default::default() }, &ids, &AtomicBool::new(false), &|_| {});
        assert_eq!(r2.files.len(), 1);
        let r3 = scan(&[d.path().to_path_buf()], ScanOptions { include_folders: true, ..Default::default() }, &ids, &AtomicBool::new(false), &|_| {});
        assert_eq!(r3.files.len(), 3);
        let r4 = scan(&[d.path().to_path_buf()], ScanOptions { max_files: 1, ..Default::default() }, &ids, &AtomicBool::new(false), &|_| {});
        assert!(r4.truncated);
    }
}
