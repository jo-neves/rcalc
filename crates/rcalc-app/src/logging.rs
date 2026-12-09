//! File logging with daily rotation, log export, and crash reports.

use std::fs::{self, File};
use std::io::{self, BufWriter};
use std::path::{Path, PathBuf};

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{InitError, RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;

const FILE_PREFIX: &str = "rcalc";
const FILE_SUFFIX: &str = "log";
/// Older daily files are deleted, to bound disk use.
const MAX_LOG_FILES: usize = 7;
/// Older crash reports are deleted, to bound disk use.
const MAX_CRASH_REPORTS: usize = 10;
/// Dependencies (notably the GPU layer) are chatty at `info`; keep only their warnings.
const DEFAULT_FILTER: &str = "warn,rcalc=info,rcalc_app=info,rcalc_core=info";

/// Why a logging operation failed.
#[derive(Debug, thiserror::Error)]
pub enum LogError {
    #[error("log file error: {0}")]
    Io(#[from] io::Error),
    #[error("cannot start logging: {0}")]
    Init(#[from] InitError),
    #[error("cannot set the logger: {0}")]
    Subscriber(String),
    #[error("there are no logs to export")]
    NoLogs,
}

/// Keeps the background log writer alive. Drop it at exit to flush pending lines.
pub struct LogGuard(#[allow(dead_code)] WorkerGuard);

/// Starts logging to daily-rotated files in `dir`.
///
/// # Errors
/// Returns [`LogError`] if the log files cannot be created or a logger is already set.
pub fn init(dir: &Path) -> Result<LogGuard, LogError> {
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(FILE_PREFIX)
        .filename_suffix(FILE_SUFFIX)
        .max_log_files(MAX_LOG_FILES)
        .build(dir)?;
    let (writer, guard) = tracing_appender::non_blocking(appender);
    tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_FILTER)),
        )
        .try_init()
        .map_err(|error| LogError::Subscriber(error.to_string()))?;
    Ok(LogGuard(guard))
}

/// True for names the rolling appender writes: `rcalc.<date>.log`. Anything else, such as a
/// log export saved next to them, is not a log file.
fn is_log_file_name(name: &str) -> bool {
    name.strip_prefix(FILE_PREFIX)
        .and_then(|rest| rest.strip_prefix('.'))
        .and_then(|rest| rest.strip_suffix(FILE_SUFFIX))
        .and_then(|rest| rest.strip_suffix('.'))
        .is_some_and(|date| {
            !date.is_empty() && date.chars().all(|c| c.is_ascii_digit() || c == '-')
        })
}

/// Log files in `dir`, oldest first (names embed the date).
fn log_files(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)?
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            is_log_file_name(name)
        })
        .collect();
    files.sort();
    Ok(files)
}

/// Writes all logs in `dir`, oldest first, into one file at `destination`.
///
/// # Errors
/// Returns [`LogError::NoLogs`] if `dir` holds no logs, or [`LogError::Io`] if reading or
/// writing fails.
pub fn export(dir: &Path, destination: &Path) -> Result<(), LogError> {
    let files = match log_files(dir) {
        Ok(files) => files,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Err(LogError::NoLogs),
        Err(error) => return Err(error.into()),
    };
    if files.is_empty() {
        return Err(LogError::NoLogs);
    }
    let mut out = BufWriter::new(File::create(destination)?);
    for path in files.into_iter().filter(|path| path != destination) {
        io::copy(&mut File::open(path)?, &mut out)?;
    }
    io::Write::flush(&mut out)?;
    Ok(())
}

/// Writes a crash report into `dir` and returns its path.
///
/// # Errors
/// Returns the I/O error if the file cannot be written.
pub fn write_crash_report(dir: &Path, timestamp_ms: i64, report: &str) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = dir.join(format!("{FILE_PREFIX}-crash-{timestamp_ms}.txt"));
    fs::write(&path, report)?;
    prune_crash_reports(dir);
    Ok(path)
}

/// Deletes the oldest crash reports beyond [`MAX_CRASH_REPORTS`]. Failures are logged, not
/// returned: the new report is already saved.
fn prune_crash_reports(dir: &Path) {
    let prefix = format!("{FILE_PREFIX}-crash-");
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) => {
            tracing::warn!("could not list crash reports: {error}");
            return;
        }
    };
    let mut reports: Vec<(i64, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name();
            let stamp = name
                .to_str()?
                .strip_prefix(&prefix)?
                .strip_suffix(".txt")?
                .parse::<i64>()
                .ok()?;
            Some((stamp, entry.path()))
        })
        .collect();
    reports.sort();
    let excess = reports.len().saturating_sub(MAX_CRASH_REPORTS);
    for (_, path) in reports.into_iter().take(excess) {
        if let Err(error) = fs::remove_file(&path) {
            tracing::warn!(
                "could not delete old crash report {}: {error}",
                path.display()
            );
        }
    }
}

/// Logs panics and saves a crash report in `dir`, then runs the previous hook.
pub fn install_panic_hook(dir: PathBuf, now_ms: fn() -> i64) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let report = format!("{info}\n\n{}", std::backtrace::Backtrace::force_capture());
        tracing::error!("panic: {info}");
        match write_crash_report(&dir, now_ms(), &report) {
            Ok(path) => tracing::error!("crash report saved to {}", path.display()),
            Err(error) => tracing::error!("could not save crash report: {error}"),
        }
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::{LogError, export, write_crash_report};

    #[test]
    fn export_joins_logs_oldest_first_and_skips_other_files() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("rcalc.2026-12-09.log"), "newer\n").unwrap();
        fs::write(dir.path().join("rcalc.2026-12-08.log"), "older\n").unwrap();
        fs::write(dir.path().join("rcalc-crash-1.txt"), "crash\n").unwrap();
        fs::write(dir.path().join("notes.log"), "unrelated\n").unwrap();
        let destination = dir.path().join("export.txt");

        export(dir.path(), &destination).unwrap();

        assert_eq!(fs::read_to_string(destination).unwrap(), "older\nnewer\n");
    }

    #[test]
    fn export_ignores_earlier_exports_and_does_not_read_its_destination() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("rcalc.2026-12-09.log"), "line\n").unwrap();
        fs::write(dir.path().join("rcalc-logs.log"), "old export\n").unwrap();

        export(dir.path(), &dir.path().join("rcalc-logs.log")).unwrap();

        assert_eq!(
            fs::read_to_string(dir.path().join("rcalc-logs.log")).unwrap(),
            "line\n"
        );
    }

    #[test]
    fn export_without_logs_reports_no_logs() {
        let dir = tempfile::tempdir().unwrap();
        let result = export(dir.path(), &dir.path().join("export.txt"));
        assert!(matches!(result, Err(LogError::NoLogs)));
    }

    #[test]
    fn export_from_missing_directory_reports_no_logs() {
        let dir = tempfile::tempdir().unwrap();
        let result = export(&dir.path().join("missing"), &dir.path().join("export.txt"));
        assert!(matches!(result, Err(LogError::NoLogs)));
    }

    #[test]
    fn export_to_unwritable_destination_fails_with_io_error() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("rcalc.2026-12-09.log"), "line\n").unwrap();
        let result = export(
            dir.path(),
            &dir.path().join("missing-dir").join("export.txt"),
        );
        assert!(matches!(result, Err(LogError::Io(_))));
    }

    #[test]
    fn only_the_newest_crash_reports_are_kept() {
        let dir = tempfile::tempdir().unwrap();
        for stamp in 1..=12 {
            write_crash_report(dir.path(), stamp, "boom").unwrap();
        }
        let mut names: Vec<String> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names.len(), 10);
        assert!(!names.contains(&"rcalc-crash-2.txt".to_owned()));
        assert!(names.contains(&"rcalc-crash-12.txt".to_owned()));
    }

    #[test]
    fn crash_report_is_written_with_its_timestamp() {
        let dir = tempfile::tempdir().unwrap();
        let logs = dir.path().join("logs");
        let path = write_crash_report(&logs, 42, "boom").unwrap();
        assert_eq!(path.file_name().unwrap(), "rcalc-crash-42.txt");
        assert_eq!(fs::read_to_string(path).unwrap(), "boom");
    }
}
