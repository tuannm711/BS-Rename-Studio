//! One window for a selection in Explorer.
//!
//! Explorer starts one process per selected file. The first one owns a named pipe
//! and opens the window; the others send it their path and exit. The pipe is both
//! the channel and the lock: only one process can create it.
//!
//! The pipe accepts local connections of the same Windows user only, and what it
//! receives is only ever treated as a list of paths.

use std::path::PathBuf;

/// Upper limit of one message (UTF-16 units), far above any real path list.
#[cfg_attr(not(windows), allow(dead_code))]
const MAX_UNITS: usize = 1 << 20;

/// What came of handing over the paths of this process.
#[cfg_attr(not(windows), allow(dead_code))]
pub enum Outcome {
    /// This process is the owner: open a window, and listen here for more paths.
    Owner(Listener),
    /// Another window took the paths.
    Sent,
    /// No contact with the other window: open one of our own.
    Alone,
}

#[cfg_attr(not(windows), allow(dead_code))]
fn encode(paths: &[Vec<u16>]) -> Vec<u8> {
    let units: Vec<u16> = paths.iter().flat_map(|p| p.iter().copied().chain([0])).collect();
    (units.len() as u32).to_le_bytes().into_iter().chain(units.iter().flat_map(|u| u.to_le_bytes())).collect()
}

/// Read one message: only complete ones count.
#[cfg_attr(not(windows), allow(dead_code))]
fn decode(r: &mut impl std::io::Read) -> std::io::Result<Vec<Vec<u16>>> {
    let bad = || std::io::Error::from(std::io::ErrorKind::InvalidData);
    let mut n = [0u8; 4];
    r.read_exact(&mut n)?;
    let n = u32::from_le_bytes(n) as usize;
    if n > MAX_UNITS {
        return Err(bad());
    }
    let mut b = vec![0u8; n * 2];
    r.read_exact(&mut b)?;
    let units: Vec<u16> = b.as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).collect();
    match units.split_last() {
        None => Ok(vec![]),
        Some((0, rest)) => Ok(rest.split(|u| *u == 0).filter(|p| !p.is_empty()).map(|p| p.to_vec()).collect()),
        Some(_) => Err(bad()),
    }
}

#[cfg(not(windows))]
pub struct Listener;

#[cfg(not(windows))]
impl Listener {
    pub fn listen(self, _on_paths: impl Fn(Vec<PathBuf>) + Send + 'static) {}
}

#[cfg(not(windows))]
pub fn own() -> Option<Listener> {
    None
}

#[cfg(not(windows))]
pub fn hand_over(_paths: &[PathBuf]) -> Outcome {
    Outcome::Alone
}

#[cfg(windows)]
pub use win::{hand_over, own, Listener};

#[cfg(windows)]
mod win {
    use super::*;
    use std::ffi::OsString;
    use std::fs::{File, OpenOptions};
    use std::io::{Read, Write};
    use std::os::windows::ffi::{OsStrExt, OsStringExt};
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::{GetLastError, LocalFree, ERROR_PIPE_BUSY, ERROR_PIPE_CONNECTED, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Security::Authorization::{ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
    use windows_sys::Win32::Security::{GetTokenInformation, TokenUser, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER};
    use windows_sys::Win32::Storage::FileSystem::{FlushFileBuffers, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX, SECURITY_IDENTIFICATION};
    use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeServerProcessId, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT};
    use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentProcessId, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;

    /// How long to keep trying to reach a window that is starting up or busy.
    const PATIENCE: Duration = Duration::from_secs(15);
    const ACK: u8 = 0x06;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    /// Text form of the SID of the user running a process.
    fn user_sid(process: HANDLE) -> Option<String> {
        unsafe {
            let mut token: HANDLE = std::ptr::null_mut();
            if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
                return None;
            }
            let _token = OwnedHandle::from_raw_handle(token as _);
            // u64 for the alignment TOKEN_USER needs
            let mut buf = [0u64; 64];
            let mut len = 0;
            if GetTokenInformation(token, TokenUser, buf.as_mut_ptr() as _, std::mem::size_of_val(&buf) as u32, &mut len) == 0 {
                return None;
            }
            let user = &*(buf.as_ptr() as *const TOKEN_USER);
            let mut s: *mut u16 = std::ptr::null_mut();
            if ConvertSidToStringSidW(user.User.Sid, &mut s) == 0 {
                return None;
            }
            let n = (0..).take_while(|i| *s.add(*i) != 0).count();
            let text = String::from_utf16_lossy(std::slice::from_raw_parts(s, n));
            LocalFree(s as _);
            Some(text)
        }
    }

    fn my_sid() -> Option<String> {
        user_sid(unsafe { GetCurrentProcess() })
    }

    /// One pipe per user and sign-in session: a window in another session is out of reach.
    fn pipe_name(sid: &str) -> String {
        let mut session = 0;
        unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut session) };
        // Tests and trial runs with their own data folder get their own pipe.
        let own = std::env::var("SRS_DATA_DIR").map(|d| format!("-{:016x}", d.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3)))).unwrap_or_default();
        // The name is shared with v0.1.0, from before the app was renamed.
        format!(r"\\.\pipe\SmartRenameStudio-{sid}-{session}{own}")
    }

    pub struct Listener(File);

    fn create(name: &str, sid: &str) -> Option<Listener> {
        let sddl = wide(&format!("D:P(A;;GA;;;{sid})"));
        unsafe {
            let mut sd = std::ptr::null_mut();
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(sddl.as_ptr(), SDDL_REVISION_1, &mut sd, std::ptr::null_mut()) == 0 {
                return None;
            }
            let sa = SECURITY_ATTRIBUTES { nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: sd, bInheritHandle: 0 };
            let h = CreateNamedPipeW(
                wide(name).as_ptr(),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                4096,
                65536,
                0,
                &sa,
            );
            LocalFree(sd as _);
            (h != INVALID_HANDLE_VALUE).then(|| Listener(File::from_raw_handle(h as _)))
        }
    }

    /// Become the window that receives paths, unless there is one already.
    pub fn own() -> Option<Listener> {
        let sid = my_sid()?;
        create(&pipe_name(&sid), &sid)
    }

    impl Listener {
        /// Receive paths on a thread of its own for as long as the process lives.
        pub fn listen(mut self, on_paths: impl Fn(Vec<PathBuf>) + Send + 'static) {
            std::thread::spawn(move || loop {
                let h = self.0.as_raw_handle() as HANDLE;
                if unsafe { ConnectNamedPipe(h, std::ptr::null_mut()) } == 0 && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED {
                    std::thread::sleep(Duration::from_millis(100));
                    unsafe { DisconnectNamedPipe(h) };
                    continue;
                }
                if let Ok(paths) = decode(&mut self.0) {
                    let paths: Vec<PathBuf> = paths.iter().map(|p| PathBuf::from(OsString::from_wide(p))).filter(|p| p.is_absolute()).collect();
                    // Pass them on before saying so: the sender exits on the reply.
                    if !paths.is_empty() {
                        on_paths(paths);
                    }
                    let _ = self.0.write_all(&[ACK]);
                    unsafe { FlushFileBuffers(h) };
                }
                unsafe { DisconnectNamedPipe(h) };
            });
        }
    }

    enum Sent {
        Yes,
        /// The window is starting or talking to another process.
        Later,
        /// Not ours to talk to.
        No,
    }

    fn send(name: &str, sid: &str, paths: &[PathBuf]) -> Sent {
        // The other side may learn who we are, never act as us.
        let mut pipe = match OpenOptions::new().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION).open(name) {
            Ok(p) => p,
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) || e.kind() == std::io::ErrorKind::NotFound => return Sent::Later,
            Err(_) => return Sent::No,
        };
        unsafe {
            let mut pid = 0;
            if GetNamedPipeServerProcessId(pipe.as_raw_handle() as _, &mut pid) == 0 {
                return Sent::No;
            }
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if p.is_null() {
                return Sent::No;
            }
            let p = OwnedHandle::from_raw_handle(p as _);
            if user_sid(p.as_raw_handle() as _).as_deref() != Some(sid) {
                return Sent::No;
            }
            // The user clicked on us, so we may bring the window to the front.
            AllowSetForegroundWindow(pid);
        }
        let msg = encode(&paths.iter().map(|p| p.as_os_str().encode_wide().collect()).collect::<Vec<_>>());
        let mut ack = [0u8];
        match pipe.write_all(&msg).and_then(|_| pipe.read_exact(&mut ack)) {
            Ok(()) if ack[0] == ACK => Sent::Yes,
            // The window closed before it took them: start over.
            _ => Sent::Later,
        }
    }

    fn hand_over_to(name: &str, sid: &str, paths: &[PathBuf]) -> Outcome {
        let start = Instant::now();
        while start.elapsed() < PATIENCE {
            match send(name, sid, paths) {
                Sent::Yes => return Outcome::Sent,
                Sent::No => return Outcome::Alone,
                Sent::Later => {}
            }
            if let Some(l) = create(name, sid) {
                return Outcome::Owner(l);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Outcome::Alone
    }

    pub fn hand_over(paths: &[PathBuf]) -> Outcome {
        match my_sid() {
            Some(sid) => hand_over_to(&pipe_name(&sid), &sid, paths),
            None => Outcome::Alone,
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::sync::mpsc::channel;

        #[test]
        fn of_a_hundred_one_becomes_the_owner_and_gets_every_path() {
            let sid = my_sid().unwrap();
            let name = format!(r"\\.\pipe\srs-test-{}", std::process::id());
            let (tx, rx) = channel();
            let threads: Vec<_> = (0..100)
                .map(|i| {
                    let (tx, name, sid) = (tx.clone(), name.clone(), sid.clone());
                    std::thread::spawn(move || {
                        let mine = vec![PathBuf::from(format!(r"C:\Ảnh Huế\{i}.jpg"))];
                        match hand_over_to(&name, &sid, &mine) {
                            Outcome::Owner(l) => {
                                tx.send(mine).unwrap();
                                l.listen(move |p| tx.send(p).unwrap());
                                1
                            }
                            Outcome::Sent => 0,
                            Outcome::Alone => panic!("{i} was left alone"),
                        }
                    })
                })
                .collect();
            let owners: usize = threads.into_iter().map(|t| t.join().unwrap()).sum();
            assert_eq!(owners, 1);
            let mut got: Vec<PathBuf> = rx.try_iter().flatten().collect();
            got.sort();
            got.dedup();
            assert_eq!(got.len(), 100);
        }

        #[test]
        fn relative_paths_and_broken_messages_are_ignored() {
            let sid = my_sid().unwrap();
            let name = format!(r"\\.\pipe\srs-test-bad-{}", std::process::id());
            let (tx, rx) = channel();
            create(&name, &sid).unwrap().listen(move |p| tx.send(p).unwrap());
            assert!(create(&name, &sid).is_none(), "only one owner");
            for junk in [&[255u8, 255, 255, 255, 1][..], &[2, 0, 0, 0, 65], &[]] {
                let mut p = loop {
                    match OpenOptions::new().read(true).write(true).open(&name) {
                        Ok(p) => break p,
                        Err(_) => std::thread::sleep(Duration::from_millis(5)),
                    }
                };
                let _ = p.write_all(junk);
            }
            assert!(matches!(hand_over_to(&name, &sid, &[PathBuf::from("a.exe")]), Outcome::Sent));
            assert!(matches!(hand_over_to(&name, &sid, &[PathBuf::from(r"C:\a.txt")]), Outcome::Sent));
            assert_eq!(rx.recv().unwrap(), [PathBuf::from(r"C:\a.txt")]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_survive_and_broken_ones_are_refused() {
        // a lone surrogate is legal in a Windows file name
        let paths = vec!["C:\\Ảnh\\a.jpg".encode_utf16().collect::<Vec<_>>(), vec![b'C' as u16, 0xD800]];
        let m = encode(&paths);
        assert_eq!(decode(&mut &m[..]).unwrap(), paths);
        assert!(decode(&mut &m[..m.len() - 1]).is_err());
        assert!(decode(&mut &[255u8, 255, 255, 255][..]).is_err());
        assert!(decode(&mut &[1u8, 0, 0, 0, 65, 0][..]).is_err(), "not terminated");
        assert_eq!(decode(&mut &encode(&[])[..]).unwrap(), Vec::<Vec<u16>>::new());
    }
}
