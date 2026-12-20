//! Command-line handling.

use std::ffi::OsString;
use std::io;

/// True if the arguments (without the program name) ask to remove the menu entry.
#[must_use]
pub fn wants_shortcut_removal(mut args: impl Iterator<Item = OsString>) -> bool {
    args.any(|arg| arg == "--remove-shortcut")
}

/// What to tell the user after trying to remove the menu entry.
#[must_use]
pub fn removal_message(result: &io::Result<bool>) -> String {
    match result {
        Ok(true) => "Shortcut removed. Opening rcalc adds it again.".to_owned(),
        Ok(false) => "There's no shortcut to remove.".to_owned(),
        // Only a missing user folder gets here as `NotFound`: a missing shortcut is `Ok(false)`.
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            "We couldn't find your user folder. Check your account's home folder and try again."
                .to_owned()
        }
        // The kind reads as plain words; the error itself adds an OS error code.
        Err(error) => format!(
            "We couldn't remove the shortcut: {}. Check the folder's permissions and try again.",
            error.kind()
        ),
    }
}

/// Reconnects output to the terminal rcalc was started from. A Windows GUI program has no
/// console of its own.
#[cfg(windows)]
pub fn attach_parent_console() {
    use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};

    // SAFETY: the call takes no pointers. It fails without a parent console, and then there
    // is nowhere to print anyway.
    let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::io;

    use super::{removal_message, wants_shortcut_removal};

    fn args(values: &[&str]) -> impl Iterator<Item = OsString> {
        values.iter().map(OsString::from)
    }

    #[test]
    fn detects_remove_shortcut_flag() {
        assert!(wants_shortcut_removal(args(&["--remove-shortcut"])));
        assert!(!wants_shortcut_removal(args(&[])));
        assert!(!wants_shortcut_removal(args(&["--other"])));
    }

    #[test]
    fn removal_messages() {
        assert_eq!(
            removal_message(&Ok(true)),
            "Shortcut removed. Opening rcalc adds it again."
        );
        assert_eq!(
            removal_message(&Ok(false)),
            "There's no shortcut to remove."
        );
        assert_eq!(
            removal_message(&Err(io::ErrorKind::PermissionDenied.into())),
            "We couldn't remove the shortcut: permission denied. Check the folder's permissions and try again."
        );
        assert_eq!(
            removal_message(&Err(io::ErrorKind::NotFound.into())),
            "We couldn't find your user folder. Check your account's home folder and try again."
        );
    }
}
