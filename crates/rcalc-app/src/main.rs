//! rcalc: a simple calculator.

use std::fs;
use std::path::Path;
use std::time::Instant;

use gpui::{
    App, Application, Bounds, TitlebarOptions, WindowBounds, WindowOptions, prelude::*, px, size,
};
use rcalc_app::store::{Store, ThemePreference};
use rcalc_app::ui::{CalculatorView, Services};
use rcalc_app::{clock, logging, paths};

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

fn main() {
    let started = Instant::now();
    let log_dir = paths::log_dir();
    let _log_guard = log_dir.as_deref().and_then(|dir| {
        if let Err(error) = fs::create_dir_all(dir) {
            eprintln!(
                "rcalc: could not create the logs folder {}: {error}",
                dir.display()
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

    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(720.0), px(560.0)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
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
            cx.quit();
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
}
