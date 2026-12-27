//! A freedesktop.org desktop entry and icon in the user's data directory.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const ICON: &str = include_str!("../../assets/rcalc.svg");

/// Where launchers look for the user's desktop entries.
fn entry_path(data_dir: &Path) -> PathBuf {
    data_dir.join("applications/rcalc.desktop")
}

/// Where the icon theme looks up `Icon=rcalc`.
fn icon_path(data_dir: &Path) -> PathBuf {
    data_dir.join("icons/hicolor/scalable/apps/rcalc.svg")
}

/// Escapes a value of type `string`, as the Desktop Entry Specification defines it.
fn escape_value(value: &str) -> String {
    value
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\t', "\\t")
        .replace('\r', "\\r")
}

/// Quotes a program path for `Exec`: argument quoting first, then the value escaping.
fn quote_exec(path: &str) -> String {
    let mut quoted = String::from("\"");
    for c in path.chars() {
        match c {
            '"' | '`' | '$' | '\\' => quoted.push('\\'),
            // A lone `%` would start a field code.
            '%' => quoted.push('%'),
            _ => {}
        }
        quoted.push(c);
    }
    quoted.push('"');
    escape_value(&quoted)
}

/// The entry for `exe`. `TryExec` makes launchers hide it once the binary is uninstalled.
fn desktop_entry(exe: &Path) -> io::Result<String> {
    let path = exe
        .to_str()
        .filter(|path| !path.contains('='))
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("a desktop entry can't point to {}", exe.display()),
            )
        })?;
    // GLib checks that the `Exec` program exists before it unescapes `%%`, so a bare path with
    // `%` is rejected. `env` exists, and it receives the unescaped path.
    let exec = if path.contains('%') {
        format!("env {}", quote_exec(path))
    } else {
        quote_exec(path)
    };
    Ok(format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=rcalc\n\
         Comment=Calculator with history and themes\n\
         Exec={}\n\
         TryExec={}\n\
         Icon=rcalc\n\
         Terminal=false\n\
         Categories=Utility;Calculator;\n\
         StartupWMClass=rcalc\n",
        exec,
        escape_value(path),
    ))
}

/// `current` with the program path lines of `entry`, keeping every other line. `None` if
/// `current` has no such lines to update, for example because there is no entry yet.
fn with_program_path(current: &str, entry: &str) -> Option<String> {
    let exec = entry.lines().find(|line| line.starts_with("Exec="))?;
    let try_exec = entry.lines().find(|line| line.starts_with("TryExec="))?;
    let mut in_main_group = false;
    let mut has_exec = false;
    let mut has_try_exec = false;
    let mut updated = String::with_capacity(current.len() + entry.len());
    for line in current.lines() {
        // Actions the user added are groups of their own, with their own `Exec`.
        if line.starts_with('[') {
            in_main_group = line.trim_end() == "[Desktop Entry]";
        }
        let line = if in_main_group && line.starts_with("Exec=") {
            has_exec = true;
            exec
        } else if in_main_group && line.starts_with("TryExec=") {
            has_try_exec = true;
            try_exec
        } else {
            line
        };
        updated.push_str(line);
        updated.push('\n');
    }
    (has_exec && has_try_exec).then_some(updated)
}

/// Writes `contents` to `path`, unless it already holds exactly that.
fn write_if_changed(path: &Path, contents: &str) -> io::Result<()> {
    if fs::read_to_string(path).is_ok_and(|current| current == contents) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, contents)
}

/// Creates the entry and icon under `data_dir`, or updates them if `exe` moved.
///
/// # Errors
/// Returns the I/O error if a file cannot be written, or `InvalidInput` for a path a desktop
/// entry cannot hold.
pub fn install(data_dir: &Path, exe: &Path) -> io::Result<()> {
    let entry = desktop_entry(exe)?;
    write_if_changed(&icon_path(data_dir), ICON)?;
    // Only the program path is managed, so edits the user made (such as `NoDisplay=true`)
    // survive both the next start and a move of the binary.
    let current = fs::read_to_string(entry_path(data_dir)).unwrap_or_default();
    let updated = with_program_path(&current, &entry).unwrap_or(entry);
    write_if_changed(&entry_path(data_dir), &updated)
}

/// Deletes the entry and icon. Returns `false` if there was nothing to delete.
///
/// # Errors
/// Returns the I/O error if an existing file cannot be deleted.
pub fn remove(data_dir: &Path) -> io::Result<bool> {
    let mut removed = false;
    for path in [entry_path(data_dir), icon_path(data_dir)] {
        match fs::remove_file(path) {
            Ok(()) => removed = true,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::process::Command;

    use super::{install, remove};

    const ENTRY: &str = "applications/rcalc.desktop";
    const ICON: &str = "icons/hicolor/scalable/apps/rcalc.svg";

    fn entry(data_dir: &Path) -> String {
        fs::read_to_string(data_dir.join(ENTRY)).unwrap()
    }

    #[test]
    fn install_writes_entry_and_icon() {
        let dir = tempfile::tempdir().unwrap();
        install(dir.path(), Path::new("/opt/rcalc")).unwrap();

        let entry = entry(dir.path());
        for line in [
            "Type=Application",
            "Name=rcalc",
            "Icon=rcalc",
            "Terminal=false",
            "Categories=Utility;Calculator;",
            "StartupWMClass=rcalc",
            "Exec=\"/opt/rcalc\"",
            "TryExec=/opt/rcalc",
        ] {
            assert!(entry.lines().any(|l| l == line), "missing {line}");
        }
        assert!(dir.path().join(ICON).is_file());
    }

    #[test]
    fn exec_escapes_reserved_characters() {
        let dir = tempfile::tempdir().unwrap();
        install(dir.path(), Path::new(r#"/a b/100%/$x/"q"/rcalc"#)).unwrap();

        let entry = entry(dir.path());
        let expected = r#"Exec=env "/a b/100%%/\\$x/\\"q\\"/rcalc""#;
        assert!(entry.lines().any(|l| l == expected), "{entry}");
        if let Ok(output) = Command::new("desktop-file-validate")
            .arg(dir.path().join(ENTRY))
            .output()
        {
            assert!(output.status.success(), "{output:?}");
        }
    }

    #[test]
    fn exec_wraps_a_path_with_percent_in_env() {
        let dir = tempfile::tempdir().unwrap();
        install(dir.path(), Path::new("/a%b/rcalc")).unwrap();

        let entry = entry(dir.path());
        assert!(
            entry.lines().any(|l| l == r#"Exec=env "/a%%b/rcalc""#),
            "{entry}"
        );
    }

    #[test]
    fn install_keeps_user_edits_when_the_path_is_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        install(dir.path(), Path::new("/opt/rcalc")).unwrap();
        let edited = format!("{}NoDisplay=true\n", entry(dir.path()));
        fs::write(dir.path().join(ENTRY), &edited).unwrap();

        install(dir.path(), Path::new("/opt/rcalc")).unwrap();

        assert_eq!(entry(dir.path()), edited);
    }

    #[test]
    fn install_updates_a_changed_path() {
        let dir = tempfile::tempdir().unwrap();
        install(dir.path(), Path::new("/old/rcalc")).unwrap();
        install(dir.path(), Path::new("/new/rcalc")).unwrap();

        let entry = entry(dir.path());
        assert!(entry.contains("/new/rcalc"));
        assert!(!entry.contains("/old/"));
    }

    #[test]
    fn install_keeps_user_edits_when_the_path_changes() {
        let dir = tempfile::tempdir().unwrap();
        install(dir.path(), Path::new("/old/rcalc")).unwrap();
        let edits = "NoDisplay=true\n\n[Desktop Action other]\nName=Other\nExec=other\n";
        let edited = format!("{}{edits}", entry(dir.path()));
        fs::write(dir.path().join(ENTRY), &edited).unwrap();

        install(dir.path(), Path::new("/new/rcalc")).unwrap();

        assert_eq!(entry(dir.path()), edited.replace("/old/", "/new/"));
    }

    #[test]
    fn install_replaces_an_entry_without_a_program_path() {
        let dir = tempfile::tempdir().unwrap();
        install(dir.path(), Path::new("/opt/rcalc")).unwrap();
        let complete = entry(dir.path());
        fs::write(dir.path().join(ENTRY), "[Desktop Entry]\nName=rcalc\n").unwrap();

        install(dir.path(), Path::new("/opt/rcalc")).unwrap();

        assert_eq!(entry(dir.path()), complete);
    }

    #[test]
    fn remove_deletes_both_files_and_reports_it() {
        let dir = tempfile::tempdir().unwrap();
        install(dir.path(), Path::new("/opt/rcalc")).unwrap();

        assert!(remove(dir.path()).unwrap());
        assert!(!dir.path().join(ENTRY).exists());
        assert!(!dir.path().join(ICON).exists());
        assert!(!remove(dir.path()).unwrap());
    }

    #[test]
    fn install_fails_when_data_dir_is_a_file() {
        let file = tempfile::NamedTempFile::new().unwrap();
        assert!(install(file.path(), Path::new("/opt/rcalc")).is_err());
    }
}
