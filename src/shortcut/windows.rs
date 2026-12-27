//! A per-user Start menu shortcut.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::os::windows::ffi::OsStringExt;
use std::path::{Path, PathBuf};

use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize, IPersistFile, STGM_READ,
};
use windows::Win32::UI::Shell::{IShellLinkW, SLGP_RAWPATH, ShellLink};
use windows::core::{HSTRING, Interface};

/// COM initialised on this thread for as long as the value lives.
struct Com;

impl Com {
    fn init() -> io::Result<Self> {
        // SAFETY: no reserved pointer is passed, and `Drop` balances every successful call.
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .map_err(io::Error::other)?;
        Ok(Self)
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        // SAFETY: `init` succeeded on this thread, and `Com` never leaves it.
        unsafe { CoUninitialize() };
    }
}

/// Where the Start menu looks for the user's shortcuts.
fn link_path(data_dir: &Path) -> PathBuf {
    data_dir.join(r"Microsoft\Windows\Start Menu\Programs\rcalc.lnk")
}

/// An empty shell link. COM must be initialised on this thread.
fn new_link() -> windows::core::Result<IShellLinkW> {
    // SAFETY: COM is initialised by the caller, and `ShellLink` implements `IShellLinkW`.
    unsafe { CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER) }
}

/// The path the shortcut at `link` points to.
fn target(link: &Path) -> windows::core::Result<PathBuf> {
    let shell_link = new_link()?;
    let mut buffer = [0_u16; 1024];
    let mut found = WIN32_FIND_DATAW::default();
    // SAFETY: every pointer refers to a live local, and the string is nul-terminated.
    unsafe {
        shell_link
            .cast::<IPersistFile>()?
            .Load(&HSTRING::from(link.as_os_str()), STGM_READ)?;
        shell_link.GetPath(&mut buffer, &raw mut found, SLGP_RAWPATH.0.cast_unsigned())?;
    }
    let length = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
    Ok(OsString::from_wide(&buffer[..length]).into())
}

/// Writes a shortcut to `exe` at `link`, replacing any existing one.
fn save(link: &Path, exe: &Path) -> windows::core::Result<()> {
    let shell_link = new_link()?;
    let exe = HSTRING::from(exe.as_os_str());
    // SAFETY: the strings are nul-terminated and outlive each call.
    unsafe {
        shell_link.SetPath(&exe)?;
        shell_link.SetIconLocation(&exe, 0)?;
        shell_link
            .cast::<IPersistFile>()?
            .Save(&HSTRING::from(link.as_os_str()), true)
    }
}

/// Creates the shortcut under `data_dir` (`%APPDATA%`), or updates it if `exe` moved. The
/// icon is the one embedded in `exe`.
///
/// # Errors
/// Returns the I/O error if the shortcut cannot be written.
pub fn install(data_dir: &Path, exe: &Path) -> io::Result<()> {
    let link = link_path(data_dir);
    let _com = Com::init()?;
    if link.exists() && target(&link).is_ok_and(|current| current == exe) {
        return Ok(());
    }
    if let Some(parent) = link.parent() {
        fs::create_dir_all(parent)?;
    }
    save(&link, exe).map_err(io::Error::other)
}

/// Deletes the shortcut. Returns `false` if there was none.
///
/// # Errors
/// Returns the I/O error if an existing shortcut cannot be deleted.
pub fn remove(data_dir: &Path) -> io::Result<bool> {
    match fs::remove_file(link_path(data_dir)) {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::{Com, install, link_path, remove, target};

    fn exe(dir: &Path, folder: &str) -> PathBuf {
        let folder = dir.join(folder);
        fs::create_dir_all(&folder).unwrap();
        let exe = folder.join("rcalc.exe");
        fs::write(&exe, "").unwrap();
        exe
    }

    /// Resolves short (8.3) names, which the runner's temp folder may use.
    fn canonical(path: &Path) -> PathBuf {
        fs::canonicalize(path).unwrap()
    }

    fn installed_target(data_dir: &Path) -> PathBuf {
        let _com = Com::init().unwrap();
        target(&link_path(data_dir)).unwrap()
    }

    #[test]
    fn install_creates_start_menu_shortcut() {
        let dir = tempfile::tempdir().unwrap();
        install(dir.path(), &exe(dir.path(), "bin")).unwrap();
        let link = dir
            .path()
            .join(r"Microsoft\Windows\Start Menu\Programs\rcalc.lnk");
        assert!(link.is_file());
    }

    #[test]
    fn shortcut_keeps_non_ascii_target() {
        let dir = tempfile::tempdir().unwrap();
        let exe = exe(dir.path(), "José Ω x");
        install(dir.path(), &exe).unwrap();
        assert_eq!(canonical(&installed_target(dir.path())), canonical(&exe));
    }

    #[test]
    fn install_updates_a_changed_path() {
        let dir = tempfile::tempdir().unwrap();
        install(dir.path(), &exe(dir.path(), "old")).unwrap();
        let new = exe(dir.path(), "new");
        install(dir.path(), &new).unwrap();
        assert_eq!(canonical(&installed_target(dir.path())), canonical(&new));
    }

    #[test]
    fn remove_deletes_the_shortcut_and_reports_it() {
        let dir = tempfile::tempdir().unwrap();
        install(dir.path(), &exe(dir.path(), "bin")).unwrap();
        assert!(remove(dir.path()).unwrap());
        assert!(!remove(dir.path()).unwrap());
    }
}
