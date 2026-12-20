//! The app's entry in the Linux app launcher or the Windows Start menu.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{install, remove};
#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::{install, remove};

/// No menu to register with on this platform.
#[cfg(not(any(target_os = "linux", windows)))]
pub fn install(_data_dir: &std::path::Path, _exe: &std::path::Path) -> std::io::Result<()> {
    Ok(())
}

/// No menu to register with on this platform.
#[cfg(not(any(target_os = "linux", windows)))]
pub fn remove(_data_dir: &std::path::Path) -> std::io::Result<bool> {
    Ok(false)
}
