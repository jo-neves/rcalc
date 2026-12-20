//! The app's entry in the Linux app launcher or the Windows Start menu.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{install, remove};
