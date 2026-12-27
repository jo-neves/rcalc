//! Platform-specific locations for the database and logs.

use std::path::PathBuf;

use directories::{BaseDirs, ProjectDirs, UserDirs};

/// rcalc's own folders, or `None` if the user has no home folder.
fn project_dirs() -> Option<ProjectDirs> {
    ProjectDirs::from("", "", "rcalc")
}

/// Where the redb file lives: the user data directory (XDG on Linux, `%APPDATA%` on Windows).
#[must_use]
pub fn database_path() -> Option<PathBuf> {
    Some(project_dirs()?.data_dir().join("rcalc.redb"))
}

/// Where logs live: the XDG state directory on Linux. Windows has none, so it uses
/// the local data directory (`%LOCALAPPDATA%`).
#[must_use]
pub fn log_dir() -> Option<PathBuf> {
    let dirs = project_dirs()?;
    let base = dirs.state_dir().unwrap_or_else(|| dirs.data_local_dir());
    Some(base.join("logs"))
}

/// The user's data directory, shared by all apps: where menu entries are registered.
#[must_use]
pub fn user_data_dir() -> Option<PathBuf> {
    Some(BaseDirs::new()?.data_dir().to_path_buf())
}

/// Where the export dialog opens: the user's documents folder, else their home. Never the
/// log folder, where log rotation could delete the exported file.
#[must_use]
pub fn export_dir() -> Option<PathBuf> {
    let dirs = UserDirs::new()?;
    Some(
        dirs.document_dir()
            .unwrap_or_else(|| dirs.home_dir())
            .to_path_buf(),
    )
}

#[cfg(test)]
mod tests {
    use super::{database_path, export_dir, log_dir, user_data_dir};

    #[test]
    fn database_path_is_inside_an_rcalc_directory() {
        let path = database_path().unwrap();
        assert_eq!(path.file_name().unwrap(), "rcalc.redb");
        assert!(
            path.parent()
                .unwrap()
                .to_string_lossy()
                .to_lowercase()
                .contains("rcalc")
        );
    }

    #[test]
    fn log_dir_is_inside_an_rcalc_directory() {
        let path = log_dir().unwrap();
        assert_eq!(path.file_name().unwrap(), "logs");
        assert!(path.to_string_lossy().to_lowercase().contains("rcalc"));
    }

    #[test]
    fn export_dir_is_not_the_log_dir() {
        if let Some(dir) = export_dir() {
            assert_ne!(Some(dir), log_dir());
        }
    }

    #[test]
    fn user_data_dir_contains_the_app_data() {
        let database = database_path().unwrap();
        assert!(database.starts_with(user_data_dir().unwrap()));
    }
}
