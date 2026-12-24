//! The "Rename with BS Rename Studio" entry in the Explorer menu.
//!
//! Registered for the current user only, for files and folders. The installer, the
//! Settings screen and the uninstaller all go through the functions here.

use std::path::{Path, PathBuf};

pub const LABELS: (&str, &str) = ("Đổi tên bằng BS Rename Studio", "Rename with BS Rename Studio");

/// What the program file was called up to v0.1.0, when the app was "Smart Rename Studio".
#[cfg_attr(not(windows), allow(dead_code))]
const OLD_EXE: &str = "SmartRenameStudio.exe";

/// Tells an Explorer launch from any other.
pub const MENU_ARG: &str = "--menu";

#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(not(windows), allow(dead_code))]
pub enum State {
    Off,
    On,
    /// Points at another copy of the app.
    Elsewhere(PathBuf),
}

#[cfg_attr(not(windows), allow(dead_code))]
fn command(exe: &Path) -> String {
    format!("\"{}\" {MENU_ARG} \"%1\"", exe.display())
}

/// The program in a registered command.
#[cfg_attr(not(windows), allow(dead_code))]
fn program(command: &str) -> Option<PathBuf> {
    command.strip_prefix('"')?.split_once('"').map(|(p, _)| PathBuf::from(p))
}

#[cfg(not(windows))]
mod reg {
    use super::*;
    pub fn state() -> State {
        State::Off
    }
    pub fn read(_key: &str, _name: &str) -> Option<String> {
        None
    }
    pub fn register(_english: bool) -> Result<(), String> {
        Err("Windows only".into())
    }
    pub fn refresh() -> Result<(), String> {
        Ok(())
    }
    pub fn unregister(_only_mine: bool) -> Result<(), String> {
        Err("Windows only".into())
    }
}

pub use reg::{read, refresh, register, state, unregister};

#[cfg(windows)]
mod reg {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegGetValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ};
    use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

    const CLASSES: &str = r"Software\Classes";
    /// All files, and folders.
    const KINDS: [&str; 2] = ["*", "Directory"];
    /// Never shown. It keeps its first name, so that an update replaces the entry
    /// of an older version instead of adding a second one.
    const VERB: &str = r"shell\SmartRenameStudio";

    fn wide(s: impl AsRef<OsStr>) -> Vec<u16> {
        s.as_ref().encode_wide().chain([0]).collect()
    }

    fn check(code: u32) -> Result<(), String> {
        if code == ERROR_SUCCESS { Ok(()) } else { Err(std::io::Error::from_raw_os_error(code as i32).to_string()) }
    }

    fn set(key: &str, values: &[(&str, &str)]) -> Result<(), String> {
        unsafe {
            let mut h: HKEY = std::ptr::null_mut();
            check(RegCreateKeyExW(HKEY_CURRENT_USER, wide(key).as_ptr(), 0, std::ptr::null(), REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, std::ptr::null(), &mut h, std::ptr::null_mut()))?;
            let r = values.iter().try_for_each(|(name, v)| {
                let v = wide(v);
                check(RegSetValueExW(h, wide(name).as_ptr(), 0, REG_SZ, v.as_ptr() as _, v.len() as u32 * 2))
            });
            RegCloseKey(h);
            r
        }
    }

    fn get(key: &str) -> Option<String> {
        read(key, "")
    }

    /// A text value of the current user's registry.
    pub fn read(key: &str, name: &str) -> Option<String> {
        let mut buf = vec![0u16; 4096];
        let mut len = buf.len() as u32 * 2;
        let r = unsafe { RegGetValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), buf.as_mut_ptr() as _, &mut len) };
        (r == ERROR_SUCCESS).then(|| String::from_utf16_lossy(&buf[..buf.iter().position(|c| *c == 0).unwrap_or(0)]))
    }

    fn delete(key: &str) -> Result<(), String> {
        match unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(key).as_ptr()) } {
            ERROR_FILE_NOT_FOUND => Ok(()),
            code => check(code),
        }
    }

    fn state_in(classes: &str, exe: &Path) -> State {
        let found: Vec<Option<String>> = KINDS.iter().map(|k| get(&format!(r"{classes}\{k}\{VERB}\command"))).collect();
        let want = command(exe);
        if found.iter().all(|c| c.as_deref().is_some_and(|c| srs_core::names::fold(c) == srs_core::names::fold(&want))) {
            return State::On;
        }
        // Half of an entry counts as one to repair.
        match found.into_iter().flatten().next() {
            Some(c) => State::Elsewhere(program(&c).unwrap_or_default()),
            None => State::Off,
        }
    }

    fn register_in(classes: &str, exe: &Path, english: bool) -> Result<(), String> {
        let label = if english { LABELS.1 } else { LABELS.0 };
        for k in KINDS {
            let key = format!(r"{classes}\{k}\{VERB}");
            // Without "Player", Explorer hides the entry above 15 selected items.
            set(&key, &[("", label), ("Icon", &format!("\"{}\",0", exe.display())), ("MultiSelectModel", "Player")])?;
            set(&format!(r"{key}\command"), &[("", &command(exe))])?;
        }
        Ok(())
    }

    /// The language of an entry of this copy that still has the old name of the app
    /// or of its program file; `None` when there is nothing to renew.
    fn outdated_in(classes: &str, exe: &Path) -> Option<bool> {
        let key = format!(r"{classes}\{}\{VERB}", KINDS[0]);
        let label = get(&key)?;
        let found = program(&get(&format!(r"{key}\command"))?)?;
        let is = |p: &Path| srs_core::names::fold_path(&found) == srs_core::names::fold_path(p);
        let old = if is(exe) { label != LABELS.0 && label != LABELS.1 } else { is(&exe.with_file_name(OLD_EXE)) && !found.exists() };
        old.then(|| label.starts_with("Rename"))
    }

    fn unregister_in(classes: &str) -> Result<(), String> {
        KINDS.iter().try_for_each(|k| delete(&format!(r"{classes}\{k}\{VERB}")))
    }

    fn exe() -> Result<PathBuf, String> {
        std::env::current_exe().map_err(|e| e.to_string())
    }

    fn tell_explorer() {
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null()) };
    }

    pub fn state() -> State {
        exe().map(|e| state_in(CLASSES, &e)).unwrap_or(State::Off)
    }

    pub fn register(english: bool) -> Result<(), String> {
        register_in(CLASSES, &exe()?, english)?;
        tell_explorer();
        Ok(())
    }

    /// Renew an entry that an older version of this copy made.
    pub fn refresh() -> Result<(), String> {
        match outdated_in(CLASSES, &exe()?) {
            Some(english) => register(english),
            None => Ok(()),
        }
    }

    /// Remove the entry; with `only_mine`, keep one that starts another copy that still exists.
    pub fn unregister(only_mine: bool) -> Result<(), String> {
        if only_mine && matches!(state(), State::Elsewhere(p) if p.is_file()) {
            return Ok(());
        }
        unregister_in(CLASSES)?;
        tell_explorer();
        Ok(())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn registers_repairs_and_removes_itself() {
            let root = format!(r"Software\SrsTest-{}", std::process::id());
            let (a, b) = (Path::new(r"C:\Ứng dụng\BSRenameStudio.exe"), Path::new(r"D:\srs.exe"));
            assert_eq!(state_in(&root, a), State::Off);
            unregister_in(&root).unwrap();
            register_in(&root, a, false).unwrap();
            assert_eq!(state_in(&root, a), State::On);
            assert_eq!(get(&format!(r"{root}\*\{VERB}")).as_deref(), Some(LABELS.0));
            assert_eq!(get(&format!(r"{root}\Directory\{VERB}\command")).as_deref(), Some(r#""C:\Ứng dụng\BSRenameStudio.exe" --menu "%1""#));
            assert_eq!(state_in(&root, b), State::Elsewhere(a.into()));
            register_in(&root, b, true).unwrap();
            assert_eq!(state_in(&root, b), State::On);
            delete(&format!(r"{root}\*\{VERB}")).unwrap();
            assert!(matches!(state_in(&root, b), State::Elsewhere(_)), "half an entry needs a repair");
            unregister_in(&root).unwrap();
            assert_eq!(state_in(&root, b), State::Off);
            delete(&root).unwrap();
        }

        #[test]
        fn an_entry_of_the_old_name_is_renewed_in_its_language() {
            let root = format!(r"Software\SrsTest-old-{}", std::process::id());
            let d = std::env::temp_dir().join(format!("srs-old-{}", std::process::id()));
            std::fs::create_dir_all(&d).unwrap();
            let (new, old) = (d.join("BSRenameStudio.exe"), d.join(OLD_EXE));
            let label = |l| set(&format!(r"{root}\*\{VERB}"), &[("", l)]).unwrap();
            assert_eq!(outdated_in(&root, &new), None, "no entry");
            // installed: the program file has a new name
            register_in(&root, &old, true).unwrap();
            label("Rename with Smart Rename Studio");
            assert_eq!(outdated_in(&root, &new), Some(true));
            // portable: the file keeps its name, only the text is old
            label("Đổi tên bằng Smart Rename Studio");
            assert_eq!(outdated_in(&root, &old), Some(false));
            // an old copy that is still there keeps its entry
            std::fs::write(&old, "").unwrap();
            assert_eq!(outdated_in(&root, &new), None);
            std::fs::remove_dir_all(&d).unwrap();
            register_in(&root, &new, false).unwrap();
            assert_eq!(outdated_in(&root, &new), None, "up to date");
            assert_eq!(outdated_in(&root, Path::new(r"D:\other\BSRenameStudio.exe")), None, "another copy");
            delete(&root).unwrap();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_command_holds_the_program_and_one_path() {
        let c = command(Path::new(r"C:\Program Files\S R S\BSRenameStudio.exe"));
        assert_eq!(c, r#""C:\Program Files\S R S\BSRenameStudio.exe" --menu "%1""#);
        assert_eq!(program(&c), Some(PathBuf::from(r"C:\Program Files\S R S\BSRenameStudio.exe")));
        assert_eq!(program("nonsense"), None);
    }
}
