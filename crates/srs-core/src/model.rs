//! File entries shared by every screen.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Broad file family, decided from the extension (never from content guessing).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum FileKind {
    Folder,
    Image,
    Audio,
    Video,
    Pdf,
    Office,
    Other,
}

impl FileKind {
    pub fn from_path(path: &Path, is_dir: bool) -> FileKind {
        if is_dir {
            return FileKind::Folder;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .unwrap_or_default();
        match ext.as_str() {
            "jpg" | "jpeg" | "jpe" | "tif" | "tiff" | "png" | "webp" | "heic" | "heif" | "avif" | "gif" | "bmp"
            | "dng" | "cr2" | "cr3" | "nef" | "nrw" | "arw" | "srf" | "sr2" | "orf" | "rw2" | "raf" | "pef" | "srw" => {
                FileKind::Image
            }
            "mp3" | "flac" | "wav" | "m4a" | "ogg" | "oga" | "opus" | "aac" | "wma" | "aif" | "aiff" | "ape" | "wv" => {
                FileKind::Audio
            }
            "mp4" | "m4v" | "mov" | "qt" | "mkv" | "webm" | "avi" | "wmv" | "3gp" | "mts" | "m2ts" => FileKind::Video,
            "pdf" => FileKind::Pdf,
            "docx" | "docm" | "xlsx" | "xlsm" | "pptx" | "pptm" => FileKind::Office,
            _ => FileKind::Other,
        }
    }

    pub fn label_vi(self) -> &'static str {
        match self {
            FileKind::Folder => "Thư mục",
            FileKind::Image => "Ảnh",
            FileKind::Audio => "Nhạc",
            FileKind::Video => "Video",
            FileKind::Pdf => "PDF",
            FileKind::Office => "Office",
            FileKind::Other => "Khác",
        }
    }

    pub fn label_en(self) -> &'static str {
        match self {
            FileKind::Folder => "Folder",
            FileKind::Image => "Image",
            FileKind::Audio => "Audio",
            FileKind::Video => "Video",
            FileKind::Pdf => "PDF",
            FileKind::Office => "Office",
            FileKind::Other => "Other",
        }
    }

    pub const ALL: [FileKind; 7] = [
        FileKind::Image,
        FileKind::Audio,
        FileKind::Video,
        FileKind::Pdf,
        FileKind::Office,
        FileKind::Folder,
        FileKind::Other,
    ];
}

/// One file or folder in the workspace list. `id` is an internal identifier that
/// stays stable for the lifetime of the list; it is never derived from the name.
#[derive(Debug, Clone)]
pub struct FileEntry {
    pub id: u64,
    pub path: PathBuf,
    /// The folder the user added; used to show a relative directory.
    pub root: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub created: Option<SystemTime>,
    pub kind: FileKind,
}

impl FileEntry {
    pub fn new(id: u64, path: PathBuf, root: PathBuf, is_dir: bool, size: u64, modified: Option<SystemTime>, created: Option<SystemTime>) -> Self {
        let kind = FileKind::from_path(&path, is_dir);
        FileEntry { id, path, root, is_dir, size, modified, created, kind }
    }

    pub fn name(&self) -> String {
        self.path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
    }

    pub fn parent(&self) -> &Path {
        self.path.parent().unwrap_or_else(|| Path::new(""))
    }

    /// Directory relative to the added root ("" means the root itself).
    pub fn rel_dir(&self) -> String {
        let parent = self.parent();
        match parent.strip_prefix(&self.root) {
            Ok(p) => p.to_string_lossy().into_owned(),
            Err(_) => parent.to_string_lossy().into_owned(),
        }
    }

    /// Path relative to the root, e.g. `Ngày 1\IMG_0412.JPG`.
    pub fn rel_path(&self) -> String {
        match self.path.strip_prefix(&self.root) {
            Ok(p) => p.to_string_lossy().into_owned(),
            Err(_) => self.path.to_string_lossy().into_owned(),
        }
    }

    pub fn parts(&self) -> NameParts {
        NameParts::split(&self.name(), self.is_dir)
    }
}

/// A file name split into stem and extension (extension without the dot).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NameParts {
    pub stem: String,
    pub ext: Option<String>,
}

impl NameParts {
    /// Split like Windows Explorer: the extension is the text after the last dot,
    /// unless the dot is the first character (".gitignore" has no extension).
    /// Folders never have an extension.
    pub fn split(name: &str, is_dir: bool) -> NameParts {
        if is_dir {
            return NameParts { stem: name.to_string(), ext: None };
        }
        match name.rfind('.') {
            Some(i) if i > 0 && i + 1 < name.len() => NameParts {
                stem: name[..i].to_string(),
                ext: Some(name[i + 1..].to_string()),
            },
            _ => NameParts { stem: name.to_string(), ext: None },
        }
    }

    pub fn join(&self) -> String {
        match &self.ext {
            Some(e) if !e.is_empty() => format!("{}.{}", self.stem, e),
            _ => self.stem.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_names() {
        assert_eq!(NameParts::split("IMG_0412.JPG", false), NameParts { stem: "IMG_0412".into(), ext: Some("JPG".into()) });
        assert_eq!(NameParts::split(".gitignore", false), NameParts { stem: ".gitignore".into(), ext: None });
        assert_eq!(NameParts::split("archive.tar.gz", false).ext.as_deref(), Some("gz"));
        assert_eq!(NameParts::split("noext", false).ext, None);
        assert_eq!(NameParts::split("trailing.", false), NameParts { stem: "trailing.".into(), ext: None });
        assert_eq!(NameParts::split("Folder.v2", true).ext, None);
        assert_eq!(NameParts::split("a.b", false).join(), "a.b");
    }

    #[test]
    fn kinds() {
        assert_eq!(FileKind::from_path(Path::new("x.HEIC"), false), FileKind::Image);
        assert_eq!(FileKind::from_path(Path::new("x.flac"), false), FileKind::Audio);
        assert_eq!(FileKind::from_path(Path::new("x.mkv"), false), FileKind::Video);
        assert_eq!(FileKind::from_path(Path::new("x"), true), FileKind::Folder);
    }
}
