//! rcalc: a simple calculator.

// Without this, opening rcalc from the Start menu also opens a console window.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::cell::Cell;
use std::fs;
use std::io;
use std::path::Path;
use std::process::ExitCode;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    App, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size,
};
use rcalc_gui::store::{Store, ThemePreference};
use rcalc_gui::ui::{CalculatorView, Services};
use rcalc_gui::{cli, clock, logging, paths, shortcut};

/// Opens the store, creating its folder first. Failures are logged; the app runs without history.
fn open_store(path: &Path) -> Option<Store> {
    if let Some(parent) = path.parent()
        && let Err(error) = fs::create_dir_all(parent)
    {
        tracing::error!("could not create {}: {error}", parent.display());
        return None;
    }
    match Store::open(path) {
        Ok(store) => Some(store),
        Err(error) => {
            tracing::error!("could not open {}: {error}", path.display());
            None
        }
    }
}

/// Removes the menu entry and reports the result in the terminal.
fn remove_shortcut() -> ExitCode {
    #[cfg(windows)]
    cli::attach_parent_console();
    let result = paths::user_data_dir()
        .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))
        .and_then(|dir| shortcut::remove(&dir));
    let message = cli::removal_message(&result);
    if result.is_err() {
        eprintln!("{message}");
        return ExitCode::FAILURE;
    }
    println!("{message}");
    ExitCode::SUCCESS
}

/// Adds rcalc to the app menu, off the UI thread. Debug builds are skipped, so a build in
/// `target/` doesn't take over the entry.
fn register_shortcut() {
    if cfg!(debug_assertions) {
        return;
    }
    std::thread::spawn(|| {
        let Some(data_dir) = paths::user_data_dir() else {
            tracing::warn!("no user data folder; rcalc was not added to the app menu");
            return;
        };
        let installed = std::env::current_exe().and_then(|exe| shortcut::install(&data_dir, &exe));
        if let Err(error) = installed {
            tracing::warn!("could not add rcalc to the app menu: {error}");
        }
    });
}

fn main() -> ExitCode {
    if cli::wants_shortcut_removal(std::env::args_os().skip(1)) {
        return remove_shortcut();
    }
    let started = Instant::now();
    let log_dir = paths::log_dir();
    let _log_guard = log_dir.as_deref().and_then(|dir| {
        if let Err(error) = fs::create_dir_all(dir) {
            eprintln!(
                "We couldn't create the logs folder {}: {}. Check the folder's permissions. rcalc runs without logs until then.",
                dir.display(),
                error.kind()
            );
            return None;
        }
        match logging::init(dir) {
            Ok(guard) => Some(guard),
            Err(error) => {
                eprintln!("rcalc: logging is off: {error}");
                None
            }
        }
    });
    if let Some(dir) = log_dir.clone() {
        logging::install_panic_hook(dir, clock::now_ms);
    }
    tracing::info!("starting rcalc {}", env!("CARGO_PKG_VERSION"));
    register_shortcut();

    let store = paths::database_path().and_then(|path| open_store(&path));
    let theme = store.as_ref().map_or(ThemePreference::System, |store| {
        store.theme().unwrap_or_else(|error| {
            tracing::error!("could not read theme: {error}");
            ThemePreference::System
        })
    });
    let services = Services {
        store,
        log_dir,
        theme,
        now_ms: clock::now_ms,
    };

    let window_failed = Rc::new(Cell::new(false));
    let failed = Rc::clone(&window_failed);
    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(720.0), px(560.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            // Matches the desktop entry's name, so launchers group the window with it.
            app_id: Some("rcalc".into()),
            titlebar: Some(TitlebarOptions {
                title: Some("rcalc".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        let opened = cx.open_window(options, |window, cx| {
            cx.new(|cx| CalculatorView::new(services, window, cx))
        });
        if let Err(error) = opened {
            tracing::error!("could not open the window: {error}");
            eprintln!(
                "We couldn't open the rcalc window. Check that you're in a desktop session and your graphics drivers are up to date."
            );
            failed.set(true);
            // Starting the event loop clears an earlier quit on Linux, so quit from inside it.
            cx.spawn(async |cx| cx.update(|cx| cx.quit())).detach();
            return;
        }
        tracing::info!(
            "window opened {} ms after start",
            started.elapsed().as_millis()
        );
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.activate(true);
    });
    tracing::info!("rcalc stopped");
    if window_failed.get() {
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
