//! One-click update from the releases on GitHub (`UPD-*` in docs/10-spec.md).
//!
//! The only thing taken from GitHub's answer is the version number: the addresses
//! of the files are built here, so an answer cannot point the app anywhere else.
//! A file is written to disk only after its SHA-256 matched the published sums.

use crate::app::App;
use crate::i18n::{tr, trs};
use crate::jobs::{Bus, Msg};
use crate::theme::Tone;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// First argument of the copy that is started after an update, optionally
/// followed by the id of the process it replaces.
pub const ARG: &str = "--after-update";
pub const PAGE: &str = "https://github.com/tuannm711/BS-Rename-Studio/releases";
const LATEST: &str = "https://api.github.com/repos/tuannm711/BS-Rename-Studio/releases/latest";
const SUMS: &str = "SHA256SUMS.txt";
/// Where Windows notes what the installer put where; the id is `AppId` in the .iss file.
const UNINSTALL: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{7C1B4E0A-6E0B-4C0E-9B52-3B0C4B1D9A61}_is1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(u64, u64, u64);

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

impl Version {
    /// `1.2.3` or `v1.2.3`; nothing else, so test versions are never offered.
    fn parse(s: &str) -> Option<Version> {
        let mut parts = s.strip_prefix('v').unwrap_or(s).split('.').map(|p| if p.bytes().all(|b| b.is_ascii_digit()) { p.parse().ok() } else { None });
        let v = Version(parts.next()??, parts.next()??, parts.next()??);
        parts.next().is_none().then_some(v)
    }

    /// The page of this release on GitHub.
    pub fn page(&self) -> String {
        format!("{PAGE}/tag/v{self}")
    }
}

pub enum Event {
    /// The newer version, if there is one.
    Checked(Result<Option<Version>, String>),
    Progress(u64, Option<u64>),
    /// Installed; this process has to end now.
    Finished(Result<(), String>),
}

pub struct Job {
    pub version: Version,
    pub cancel: Arc<AtomicBool>,
    pub done: u64,
    pub total: Option<u64>,
}

#[derive(Default)]
pub struct UpdateUi {
    pub available: Option<Version>,
    pub checking: bool,
    /// How the last check went, for the Settings screen.
    pub checked: Option<Result<(), String>>,
    pub job: Option<Job>,
}

// ------------------------------------------------------------------ what to get

struct Source {
    latest: String,
    files: String,
}

/// GitHub, or for tests a server on this computer (`SRS_UPDATE_URL`).
fn source(test: Option<&str>) -> Source {
    match test {
        Some(u) if u.starts_with("http://127.0.0.1:") => Source { latest: format!("{u}/latest"), files: format!("{u}/download") },
        _ => Source { latest: LATEST.into(), files: format!("{PAGE}/download") },
    }
}

fn test_source() -> Option<String> {
    std::env::var("SRS_UPDATE_URL").ok()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Installed,
    Portable,
}

impl Kind {
    fn file(self, v: Version) -> String {
        format!("BSRenameStudio-{v}-{}.exe", if self == Kind::Installed { "setup" } else { "portable" })
    }

    /// Installed when `exe` is in the folder the installer used (`location`).
    fn of(exe: &Path, location: Option<&str>) -> Kind {
        // Resolved, because a program can be started through a short (8.3) path.
        let full = |p: &Path| srs_core::names::fold(std::fs::canonicalize(p).unwrap_or(p.into()).to_string_lossy().trim_end_matches('\\'));
        let same = |a: &Path, b: &str| full(a) == full(Path::new(b));
        match (exe.parent(), location) {
            (Some(dir), Some(l)) if same(dir, l) => Kind::Installed,
            _ => Kind::Portable,
        }
    }
}

/// The version in GitHub's answer, when it is newer and all its files are there:
/// a release made by hand is visible before its files are uploaded.
fn newer(answer: &[u8], current: Version) -> Result<Option<Version>, String> {
    let bad = || tr("GitHub trả lời không như mong đợi", "Unexpected answer from GitHub").to_string();
    let v: serde_json::Value = serde_json::from_slice(answer).map_err(|_| bad())?;
    let tag = v["tag_name"].as_str().ok_or_else(bad)?;
    let Some(version) = Version::parse(tag).filter(|v| *v > current) else { return Ok(None) };
    let has = |name: &str| v["assets"].as_array().is_some_and(|a| a.iter().any(|f| f["name"] == name));
    Ok((has(SUMS) && has(&Kind::Installed.file(version)) && has(&Kind::Portable.file(version))).then_some(version))
}

/// The SHA-256 of `name` in a sums file.
fn sum_of(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (sum, file) = l.trim().split_once("  ")?;
        (file == name && sum.len() == 64 && sum.bytes().all(|b| b.is_ascii_hexdigit())).then(|| sum.to_ascii_lowercase())
    })
}

// ------------------------------------------------------------------ getting it

#[derive(Debug, PartialEq)]
enum HttpError {
    Status(u32),
    Other(String),
}

impl From<HttpError> for String {
    fn from(e: HttpError) -> String {
        match e {
            HttpError::Status(n) => trs(format!("GitHub trả về lỗi {n}"), format!("GitHub returned error {n}")),
            HttpError::Other(s) => s,
        }
    }
}

struct Limits<'a> {
    bytes: usize,
    cancel: &'a AtomicBool,
    progress: &'a dyn Fn(u64, Option<u64>),
}

fn small(url: &str, cancel: &AtomicBool) -> Result<Vec<u8>, HttpError> {
    net::get(url, Limits { bytes: 4 << 20, cancel, progress: &|_, _| {} })
}

fn check(src: &Source, current: Version) -> Result<Option<Version>, String> {
    match small(&src.latest, &AtomicBool::new(false)) {
        Ok(b) => newer(&b, current),
        // no release yet
        Err(HttpError::Status(404)) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Download a file of a release and compare it with the published sums.
fn fetch(src: &Source, version: Version, name: &str, cancel: &AtomicBool, progress: &dyn Fn(u64, Option<u64>)) -> Result<Vec<u8>, String> {
    let base = format!("{}/v{version}", src.files);
    let sums = small(&format!("{base}/{SUMS}"), cancel)?;
    let want = sum_of(&String::from_utf8_lossy(&sums), name).ok_or_else(|| trs(format!("{SUMS} không có mã của {name}"), format!("{SUMS} does not list {name}")))?;
    let bytes = net::get(&format!("{base}/{name}"), Limits { bytes: 200 << 20, cancel, progress })?;
    if net::sha256(&bytes)? != want {
        return Err(tr("File tải về không khớp mã SHA-256 đã công bố nên đã bị bỏ", "The downloaded file does not match its published SHA-256 and was discarded").into());
    }
    Ok(bytes)
}

// ------------------------------------------------------------------ installing it

fn beside(exe: &Path, ext: &str) -> PathBuf {
    let mut n = exe.as_os_str().to_os_string();
    n.push(ext);
    n.into()
}

/// Windows lets a running program be renamed, not replaced: the old one steps
/// aside and is deleted by the next start.
fn swap(exe: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let (new, old) = (beside(exe, ".srs-new"), beside(exe, ".srs-old"));
    write(&new, bytes)?;
    let r = match std::fs::remove_file(&old) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => std::fs::rename(exe, &old),
    };
    let r = r.and_then(|_| std::fs::rename(&new, exe).inspect_err(|_| drop(std::fs::rename(&old, exe))));
    if r.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    r
}

/// Undo [`swap`].
fn swap_back(exe: &Path) {
    let new = beside(exe, ".srs-new");
    if std::fs::rename(exe, &new).is_ok() {
        let _ = std::fs::rename(beside(exe, ".srs-old"), exe);
        let _ = std::fs::remove_file(new);
    }
}

fn write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

fn start(program: &Path, args: &[OsString]) -> std::io::Result<()> {
    let mut c = std::process::Command::new(program);
    c.args(args);
    // A scripted run ends with this process.
    for v in ["SRS_SHOTS", "SRS_SHOT_DIR", "SRS_OPEN", "SRS_SCREEN", "SRS_UPDATE_URL"] {
        c.env_remove(v);
    }
    c.spawn().map(|_| ())
}

fn setup_dir() -> PathBuf {
    srs_core::app_data_dir().join("update")
}

fn install(kind: Kind, exe: &Path, version: Version, bytes: &[u8]) -> Result<(), String> {
    // No window or `srs` may start renaming between here and the end of this process.
    let lock = srs_core::lock::RunLock::acquire(&srs_core::history::journal_dir()).map_err(|e| if srs_core::lock::is_busy(&e) { tr(srs_core::lock::BUSY.0, srs_core::lock::BUSY.1).into() } else { e.to_string() })?;
    let done = match kind {
        Kind::Installed => {
            let setup = setup_dir().join(kind.file(version));
            // Its own window shows the progress, and any problem.
            std::fs::create_dir_all(setup_dir()).and_then(|_| write(&setup, bytes)).and_then(|_| start(&setup, &["/SILENT", "/NORESTART", "/RELAUNCH=1"].map(OsString::from)))
        }
        Kind::Portable => swap(exe, bytes).and_then(|_| start(exe, &[ARG.into(), std::process::id().to_string().into()]).inspect_err(|_| swap_back(exe))),
    };
    done.map_err(|e| trs(format!("Không ghi được bản mới: {e}"), format!("Could not write the new version: {e}")))?;
    std::mem::forget(lock);
    Ok(())
}

/// Remove what an update left behind.
pub fn clean_up(updated: bool) {
    std::thread::spawn(move || {
        let Ok(exe) = std::env::current_exe() else { return };
        // The setup program is still closing when it starts the new version.
        for _ in 0..if updated { 40 } else { 1 } {
            if remove_leftovers(&exe, &setup_dir()) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
    });
}

/// True when nothing is left.
fn remove_leftovers(exe: &Path, setups: &Path) -> bool {
    let _ = std::fs::remove_file(beside(exe, ".srs-old"));
    for f in std::fs::read_dir(setups).into_iter().flatten().flatten() {
        let name = f.file_name().to_string_lossy().into_owned();
        // the second name: downloaded by v0.1.0
        if (name.starts_with("BSRenameStudio-") || name.starts_with("SmartRenameStudio-")) && name.ends_with("-setup.exe") {
            let _ = std::fs::remove_file(f.path());
        }
    }
    let _ = std::fs::remove_dir(setups);
    !beside(exe, ".srs-old").exists() && !setups.exists()
}

pub use net::wait_for;

// ------------------------------------------------------------------ the app

impl App {
    /// On start, unless switched off. Scripted runs do not depend on the network.
    pub fn check_for_update_on_start(&mut self) {
        if self.s.check_updates && (self.shots.is_none() || test_source().is_some()) {
            self.check_for_update();
        }
    }

    pub fn check_for_update(&mut self) {
        let Some(current) = Version::parse(env!("CARGO_PKG_VERSION")) else { return };
        if !cfg!(windows) || self.update.checking {
            return;
        }
        self.update.checking = true;
        let bus = self.bus.clone();
        std::thread::spawn(move || bus.send(Msg::Update(Event::Checked(check(&source(test_source().as_deref()), current)))));
    }

    /// Install the new version and start it. The caller has asked the user.
    pub fn start_update(&mut self) {
        let Some(version) = self.update.available.filter(|_| self.exec.is_none() && self.update.job.is_none()) else { return };
        let cancel = Arc::new(AtomicBool::new(false));
        self.update.job = Some(Job { version, cancel: cancel.clone(), done: 0, total: None });
        let bus = self.bus.clone();
        std::thread::spawn(move || {
            let r = update(&bus, version, &cancel);
            let ok = r.is_ok();
            bus.send(Msg::Update(Event::Finished(r)));
            if ok {
                // The new version waits for this process, also when the window does not react.
                std::thread::sleep(std::time::Duration::from_secs(5));
                std::process::exit(0);
            }
        });
    }

    pub fn update_event(&mut self, e: Event) {
        match e {
            Event::Checked(r) => {
                self.update.checking = false;
                self.update.checked = Some(r.map(|v| self.update.available = v));
            }
            Event::Progress(done, total) => {
                if let Some(j) = &mut self.update.job {
                    (j.done, j.total) = (done, total);
                }
            }
            Event::Finished(Ok(())) => self.bus.ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close),
            Event::Finished(Err(e)) => {
                let cancelled = self.update.job.take().is_some_and(|j| j.cancel.load(Ordering::Relaxed));
                if cancelled {
                    self.toast(tr("Đã huỷ cập nhật", "Update cancelled"), Tone::Neutral);
                } else {
                    self.dialog = Some(crate::app::Dialog::UpdateFailed(e));
                }
            }
        }
    }
}

fn update(bus: &Bus, version: Version, cancel: &AtomicBool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let kind = Kind::of(&exe, crate::explorer::read(UNINSTALL, "InstallLocation").as_deref());
    let bytes = fetch(&source(test_source().as_deref()), version, &kind.file(version), cancel, &|done, total| bus.send(Msg::Update(Event::Progress(done, total))))?;
    if cancel.load(Ordering::Relaxed) {
        return Err(String::new());
    }
    install(kind, &exe, version, &bytes)
}

#[cfg(not(windows))]
mod net {
    use super::*;
    pub fn get(_: &str, l: Limits) -> Result<Vec<u8>, HttpError> {
        let _ = (l.bytes, l.cancel, l.progress);
        Err(HttpError::Other("Windows only".into()))
    }
    pub fn sha256(_: &[u8]) -> Result<String, String> {
        Err("Windows only".into())
    }
    pub fn wait_for(_: u32) {}
}

/// HTTPS and SHA-256 as Windows has them, so the exe needs no library of its own.
#[cfg(windows)]
mod net {
    use super::*;
    use std::ffi::c_void;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::Networking::WinHttp::*;
    use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
    use windows_sys::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};

    struct Handle(*mut c_void);

    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }

    fn failed() -> HttpError {
        let n = std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
        HttpError::Other(trs(format!("Không kết nối được GitHub, hãy kiểm tra mạng rồi thử lại (mã {n})"), format!("Could not reach GitHub; check the connection and try again (code {n})")))
    }

    fn opened(h: *mut c_void) -> Result<Handle, HttpError> {
        if h.is_null() { Err(failed()) } else { Ok(Handle(h)) }
    }

    fn ok(r: i32) -> Result<(), HttpError> {
        if r == 0 { Err(failed()) } else { Ok(()) }
    }

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    /// https?, host, port, path
    pub(super) fn split(url: &str) -> Option<(bool, &str, u16, &str)> {
        let (secure, rest) = match url.strip_prefix("https://") {
            Some(r) => (true, r),
            None => (false, url.strip_prefix("http://")?),
        };
        let (host, path) = rest.split_at(rest.find('/')?);
        match host.split_once(':') {
            Some((h, p)) => Some((secure, h, p.parse().ok()?, path)),
            None => Some((secure, host, if secure { 443 } else { 80 }, path)),
        }
    }

    /// GET. Follows redirects, never from https to http (the default of WinHTTP).
    pub fn get(url: &str, l: Limits) -> Result<Vec<u8>, HttpError> {
        let (secure, host, port, path) = split(url).ok_or_else(|| HttpError::Other(format!("bad address: {url}")))?;
        unsafe {
            let session = opened(WinHttpOpen(wide("BSRenameStudio").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
            ok(WinHttpSetTimeouts(session.0, 10_000, 10_000, 15_000, 30_000))?;
            let server = opened(WinHttpConnect(session.0, wide(host).as_ptr(), port, 0))?;
            let request = opened(WinHttpOpenRequest(server.0, wide("GET").as_ptr(), wide(path).as_ptr(), null(), null(), null(), if secure { WINHTTP_FLAG_SECURE } else { 0 }))?;
            ok(WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0))?;
            ok(WinHttpReceiveResponse(request.0, null_mut()))?;
            let number = |what: u32| {
                let (mut n, mut size) = (0u32, 4u32);
                (WinHttpQueryHeaders(request.0, what | WINHTTP_QUERY_FLAG_NUMBER, null(), &mut n as *mut u32 as _, &mut size, null_mut()) != 0).then_some(n)
            };
            match number(WINHTTP_QUERY_STATUS_CODE) {
                Some(200) => {}
                Some(n) => return Err(HttpError::Status(n)),
                None => return Err(failed()),
            }
            let total = number(WINHTTP_QUERY_CONTENT_LENGTH).map(u64::from);
            let mut all = Vec::new();
            let mut buf = vec![0u8; 64 << 10];
            let mut told = std::time::Instant::now();
            loop {
                if l.cancel.load(Ordering::Relaxed) {
                    return Err(HttpError::Other("cancelled".into()));
                }
                let mut n = 0;
                ok(WinHttpReadData(request.0, buf.as_mut_ptr() as _, buf.len() as u32, &mut n))?;
                if n == 0 {
                    break;
                }
                all.extend_from_slice(&buf[..n as usize]);
                if all.len() > l.bytes {
                    return Err(HttpError::Other(tr("File tải về lớn bất thường nên đã dừng", "Stopped: the download is unexpectedly large").into()));
                }
                if told.elapsed().as_millis() > 100 {
                    told = std::time::Instant::now();
                    (l.progress)(all.len() as u64, total);
                }
            }
            (l.progress)(all.len() as u64, total);
            Ok(all)
        }
    }

    pub fn sha256(data: &[u8]) -> Result<String, String> {
        let mut out = [0u8; 32];
        let n = u32::try_from(data.len()).map_err(|e| e.to_string())?;
        let r = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, null(), 0, data.as_ptr(), n, out.as_mut_ptr(), 32) };
        if r != 0 {
            return Err(format!("BCryptHash: {r:#x}"));
        }
        Ok(out.iter().map(|b| format!("{b:02x}")).collect())
    }

    /// Wait for the process this one replaces: until then it holds the pipe that
    /// receives files from Explorer, and its exe cannot be deleted.
    pub fn wait_for(pid: u32) {
        unsafe {
            let h = OpenProcess(PROCESS_SYNCHRONIZE, 0, pid);
            if !h.is_null() {
                let h = OwnedHandle::from_raw_handle(h as _);
                WaitForSingleObject(h.as_raw_handle() as _, 15_000);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const V: Version = Version(0, 2, 0);

    #[test]
    fn only_a_complete_and_newer_release_is_offered() {
        assert_eq!(Version::parse("v1.20.3"), Some(Version(1, 20, 3)));
        for bad in ["", "v1.2", "1.2.3.4", "v1.2.3-beta", "v1..3", "v+1.2.3", "latest"] {
            assert_eq!(Version::parse(bad), None, "{bad}");
        }
        assert!(Version(0, 10, 0) > Version(0, 9, 9), "numbers, not text");
        let answer = |tag: &str, files: &[&str]| serde_json::json!({ "tag_name": tag, "assets": files.iter().map(|f| serde_json::json!({ "name": f })).collect::<Vec<_>>() }).to_string();
        let files = ["BSRenameStudio-0.2.0-setup.exe", "BSRenameStudio-0.2.0-portable.exe", "SHA256SUMS.txt"];
        let ask = |tag, files: &[&str], current| newer(answer(tag, files).as_bytes(), current).unwrap();
        assert_eq!(ask("v0.2.0", &files, Version(0, 1, 9)), Some(V));
        assert_eq!(ask("v0.2.0", &files, V), None);
        assert_eq!(ask("v0.2.0", &files, Version(0, 3, 0)), None, "never back");
        assert_eq!(ask("v0.2.0", &files[..2], Version(0, 1, 0)), None, "still uploading");
        assert_eq!(ask("v0.3.0-rc1", &files, Version(0, 1, 0)), None);
        assert!(newer(b"<html>", V).is_err());
        assert!(newer(b"{}", V).is_err());
    }

    #[test]
    fn the_sum_is_taken_from_the_line_of_the_file() {
        let (a, b) = ("A".repeat(64), "b".repeat(64));
        let sums = format!("{a}  x-setup.exe\r\n{b}  x-portable.exe\r\nshort  y.exe\r\n");
        assert_eq!(sum_of(&sums, "x-setup.exe"), Some(a.to_lowercase()));
        assert_eq!(sum_of(&sums, "x-portable.exe"), Some(b));
        for none in ["y.exe", "setup.exe", ""] {
            assert_eq!(sum_of(&sums, none), None, "{none}");
        }
    }

    #[test]
    fn tests_may_only_use_a_server_on_this_computer() {
        assert_eq!(source(Some("http://127.0.0.1:8000")).latest, "http://127.0.0.1:8000/latest");
        for other in [None, Some("https://example.com"), Some("http://127.0.0.1.example.com:80")] {
            let s = source(other);
            assert!(s.latest == LATEST && s.files.starts_with("https://github.com/tuannm711/BS-Rename-Studio/"), "{other:?}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_portable_copy_is_told_from_the_installed_one() {
        let exe = Path::new(r"C:\Users\Tuấn\Programs\BS Rename Studio\BSRenameStudio.exe");
        assert_eq!(Kind::of(exe, Some(r"c:\users\tuấn\Programs\BS Rename Studio\")), Kind::Installed);
        assert_eq!(Kind::of(exe, Some(r"C:\Users\Tuấn\Programs\")), Kind::Portable);
        assert_eq!(Kind::of(exe, None), Kind::Portable);
        // The installer and this file must agree on the id.
        let iss = include_str!("../../../installer/BSRenameStudio.iss");
        let id = iss.split("AppId={").nth(1).unwrap().split('}').next().unwrap();
        assert!(UNINSTALL.ends_with(&format!("{id}}}_is1")), "{id}");
    }

    #[test]
    fn a_failed_swap_leaves_the_program_as_it_was() {
        let d = tempfile::tempdir().unwrap();
        let exe = d.path().join("app.exe");
        let files = || std::fs::read_dir(d.path()).unwrap().count();
        std::fs::write(&exe, "one").unwrap();
        swap(&exe, b"two").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"two");
        swap_back(&exe);
        assert_eq!((std::fs::read(&exe).unwrap(), files()), (b"one".to_vec(), 1));
        // twice in a row, the second time over the leftover of the first
        swap(&exe, b"two").unwrap();
        swap(&exe, b"three").unwrap();
        assert_eq!(std::fs::read(&exe).unwrap(), b"three");
        assert!(remove_leftovers(&exe, &d.path().join("update")));
        assert_eq!(files(), 1);
        // the old program cannot step aside
        std::fs::create_dir(beside(&exe, ".srs-old")).unwrap();
        assert!(swap(&exe, b"four").is_err());
        assert_eq!((std::fs::read(&exe).unwrap(), files()), (b"three".to_vec(), 2));
    }

    #[test]
    fn only_setup_files_are_cleaned_up() {
        let d = tempfile::tempdir().unwrap();
        let dir = d.path().join("update");
        std::fs::create_dir(&dir).unwrap();
        for f in ["BSRenameStudio-0.2.0-setup.exe", "SmartRenameStudio-0.2.0-setup.exe", "mine.txt"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        assert!(!remove_leftovers(&d.path().join("app.exe"), &dir));
        assert_eq!(std::fs::read_dir(&dir).unwrap().flatten().map(|f| f.file_name()).collect::<Vec<_>>(), ["mine.txt"]);
    }

    /// Serves `routes` (path, raw answer) until the test ends.
    #[cfg(windows)]
    fn serve(routes: Vec<(&'static str, Vec<u8>)>) -> Source {
        use std::io::{BufRead, BufReader, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://127.0.0.1:{}", l.local_addr().unwrap().port());
        std::thread::spawn(move || {
            for mut c in l.incoming().flatten() {
                let head: Vec<String> = BufReader::new(&c).lines().map_while(Result::ok).take_while(|l| !l.is_empty()).collect();
                let path = head[0].split(' ').nth(1).unwrap();
                let _ = c.write_all(routes.iter().find(|(p, _)| *p == path).map_or(b"HTTP/1.1 404 No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", |(_, a)| a));
            }
        });
        source(Some(&url))
    }

    #[cfg(windows)]
    fn answer(body: &[u8]) -> Vec<u8> {
        [format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes(), body].concat()
    }

    #[cfg(windows)]
    #[test]
    fn a_download_counts_only_when_its_sum_matches() {
        assert_eq!(net::sha256(b"abc").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let body: Vec<u8> = (0..300_000u32).map(|i| (i * 7) as u8).collect();
        let sum = net::sha256(&body).unwrap();
        let mut cut = answer(&body);
        cut.truncate(100_000);
        let src = serve(vec![
            ("/download/v0.2.0/SHA256SUMS.txt", answer(format!("{sum}  good.exe\r\n{sum}  changed.exe\r\n{sum}  cut.exe\r\n{sum}  moved.exe\r\n{sum}  gone.exe\r\n").as_bytes())),
            ("/download/v0.2.0/good.exe", answer(&body)),
            ("/download/v0.2.0/changed.exe", answer(&[&body[1..], b"!"].concat())),
            ("/download/v0.2.0/cut.exe", cut),
            ("/download/v0.2.0/moved.exe", b"HTTP/1.1 302 Found\r\nLocation: /download/v0.2.0/good.exe\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".to_vec()),
        ]);
        let no = AtomicBool::new(false);
        let last = std::cell::Cell::new((0, None));
        let get = |name| fetch(&src, V, name, &no, &|d, t| last.set((d, t)));
        assert_eq!(get("good.exe").unwrap(), body);
        assert_eq!(last.get(), (300_000, Some(300_000)));
        assert_eq!(get("moved.exe").unwrap(), body, "GitHub redirects to its file server");
        for bad in ["changed.exe", "cut.exe", "gone.exe", "unlisted.exe"] {
            assert!(get(bad).is_err(), "{bad}");
        }
        assert!(fetch(&src, V, "good.exe", &AtomicBool::new(true), &|_, _| {}).is_err(), "cancelled");
        let url = format!("{}/v0.2.0/good.exe", src.files);
        assert!(net::get(&url, Limits { bytes: 1000, cancel: &no, progress: &|_, _| {} }).is_err(), "too large");
        // no release yet, and no server
        assert_eq!(check(&src, V), Ok(None));
        assert!(check(&source(Some("http://127.0.0.1:1")), V).is_err());
    }

    #[cfg(windows)]
    #[test]
    fn addresses_are_taken_apart() {
        assert_eq!(net::split("https://a.b/c/d"), Some((true, "a.b", 443, "/c/d")));
        assert_eq!(net::split("http://127.0.0.1:81/x"), Some((false, "127.0.0.1", 81, "/x")));
        for bad in ["ftp://a/b", "https://a", "http://127.0.0.1:80@b/c"] {
            assert_eq!(net::split(bad), None, "{bad}");
        }
    }
}
