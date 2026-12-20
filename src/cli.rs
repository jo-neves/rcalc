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
        Err(error) => format!(
            "We couldn't remove the shortcut: {error}. Check the folder's permissions and try again."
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
        let failed = removal_message(&Err(io::Error::other("denied")));
        assert!(failed.starts_with("We couldn't remove the shortcut:"));
        assert!(failed.ends_with("Check the folder's permissions and try again."));
    }
}
