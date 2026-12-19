//! The calculator window: display, keypad, history panel and hamburger menu.

use std::path::PathBuf;

use crate::calc::{CalcError, Calculator, Operator};
use gpui::{
    App, ClipboardItem, Context, FocusHandle, IntoElement, KeyDownEvent, PromptLevel, Render,
    SharedString, Subscription, Window, WindowAppearance, div, prelude::*, px, rgb, uniform_list,
};

use super::keys::{self, Key};
use super::menu::{self, MENU, MenuItem};
use super::text::tail;
use super::theme::{self, Appearance, Palette};
use crate::store::{Entry, MAX_ENTRIES, Store, ThemePreference};
use crate::{logging, paths};

const EMPTY_HISTORY: &str = "No calculations yet. Results will appear here.";
const HISTORY_UNAVAILABLE: &str = "History is unavailable. Calculations still work.";
const HISTORY_ROW_HEIGHT: f32 = 58.0;
/// Padding around the menu button.
const MENU_BUTTON_PADDING: f32 = 8.0;
/// Height of the menu button.
const MENU_BUTTON_HEIGHT: f32 = 28.0;
/// Where the dropdown starts: just below the menu button.
const MENU_TOP: f32 = MENU_BUTTON_HEIGHT + 2.0 * MENU_BUTTON_PADDING;
/// Space kept free below the dropdown so a short window scrolls it instead of clipping it.
const MENU_BOTTOM_MARGIN: f32 = 8.0;
/// The formula line keeps this many characters of the newest input.
const FORMULA_MAX_CHARS: usize = 48;

#[derive(Clone, Copy)]
enum KeyStyle {
    Plain,
    Operator,
    Accent,
}

const KEYPAD: [[(&str, Key, KeyStyle); 4]; 6] = [
    [
        ("C", Key::Clear, KeyStyle::Plain),
        ("AC", Key::AllClear, KeyStyle::Plain),
        ("⌫", Key::Backspace, KeyStyle::Plain),
        ("÷", Key::Operator(Operator::Divide), KeyStyle::Operator),
    ],
    [
        ("1/x", Key::Reciprocal, KeyStyle::Plain),
        ("x²", Key::Square, KeyStyle::Plain),
        ("√x", Key::SquareRoot, KeyStyle::Plain),
        ("×", Key::Operator(Operator::Multiply), KeyStyle::Operator),
    ],
    [
        ("7", Key::Digit(7), KeyStyle::Plain),
        ("8", Key::Digit(8), KeyStyle::Plain),
        ("9", Key::Digit(9), KeyStyle::Plain),
        ("−", Key::Operator(Operator::Subtract), KeyStyle::Operator),
    ],
    [
        ("4", Key::Digit(4), KeyStyle::Plain),
        ("5", Key::Digit(5), KeyStyle::Plain),
        ("6", Key::Digit(6), KeyStyle::Plain),
        ("+", Key::Operator(Operator::Add), KeyStyle::Operator),
    ],
    [
        ("1", Key::Digit(1), KeyStyle::Plain),
        ("2", Key::Digit(2), KeyStyle::Plain),
        ("3", Key::Digit(3), KeyStyle::Plain),
        ("%", Key::Percent, KeyStyle::Plain),
    ],
    [
        ("±", Key::Negate, KeyStyle::Plain),
        ("0", Key::Digit(0), KeyStyle::Plain),
        (".", Key::Decimal, KeyStyle::Plain),
        ("=", Key::Equals, KeyStyle::Accent),
    ],
];

/// A history entry with its text prepared once, so rendering does not allocate.
struct HistoryRow {
    id: u64,
    expression: SharedString,
    result: SharedString,
}

impl From<Entry> for HistoryRow {
    fn from(entry: Entry) -> Self {
        Self {
            id: entry.id,
            expression: entry.expression.into(),
            result: entry.result.into(),
        }
    }
}

/// What the view needs from the outside world.
pub struct Services {
    /// `None` when the database could not be opened.
    pub store: Option<Store>,
    pub log_dir: Option<PathBuf>,
    pub theme: ThemePreference,
    pub now_ms: fn() -> i64,
}

pub struct CalculatorView {
    calculator: Calculator,
    display: SharedString,
    formula: SharedString,
    error: Option<CalcError>,
    menu_open: bool,
    /// Index of the keyboard-highlighted item, as counted by [`menu::item_at`].
    menu_selected: usize,
    history: Vec<HistoryRow>,
    services: Services,
    system_appearance: Appearance,
    /// One-line message for the last action; cleared on the next key press.
    status: Option<SharedString>,
    focus: FocusHandle,
    _appearance_subscription: Subscription,
}

/// Logs that a background task finished after its view was gone, instead of dropping it.
fn log_window_closed<T, E: std::fmt::Display>(result: Result<T, E>) {
    if let Err(error) = result {
        tracing::debug!("view closed before a background task finished: {error}");
    }
}

fn appearance_of(window: &Window) -> Appearance {
    match window.appearance() {
        WindowAppearance::Dark | WindowAppearance::VibrantDark => Appearance::Dark,
        WindowAppearance::Light | WindowAppearance::VibrantLight => Appearance::Light,
    }
}

impl CalculatorView {
    pub fn new(services: Services, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus);
        let subscription = cx.observe_window_appearance(window, |this, window, cx| {
            this.system_appearance = appearance_of(window);
            cx.notify();
        });
        let mut view = Self {
            calculator: Calculator::new(),
            display: "0".into(),
            formula: SharedString::default(),
            error: None,
            menu_open: false,
            menu_selected: 0,
            history: Vec::new(),
            system_appearance: appearance_of(window),
            status: None,
            focus,
            services,
            _appearance_subscription: subscription,
        };
        view.load_history(cx);
        view
    }

    fn load_history(&mut self, cx: &mut Context<Self>) {
        let Some(store) = self.services.store.clone() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let loaded = cx
                .background_executor()
                .spawn(
                    async move { store.recent(usize::try_from(MAX_ENTRIES).unwrap_or(usize::MAX)) },
                )
                .await;
            log_window_closed(this.update(cx, |this, cx| {
                match loaded {
                    Ok(entries) => {
                        // Calculations saved while loading are already in `history`; merging
                        // keeps them instead of overwriting the list.
                        for entry in entries {
                            this.insert_row(entry.into());
                        }
                    }
                    Err(error) => {
                        tracing::error!("could not load history: {error}");
                        this.status = Some(HISTORY_UNAVAILABLE.into());
                    }
                }
                cx.notify();
            }));
        })
        .detach();
    }

    /// Applies a key press, saving the calculation if it finished one.
    pub fn press(&mut self, key: Key, cx: &mut Context<Self>) {
        self.status = None;
        if let Some(done) = keys::apply(&mut self.calculator, key) {
            self.save(done.expression, done.result, cx);
        }
        self.sync_display(cx);
    }

    fn sync_display(&mut self, cx: &mut Context<Self>) {
        self.display = self.calculator.display().into();
        self.formula = tail(&self.calculator.formula(), FORMULA_MAX_CHARS)
            .into_owned()
            .into();
        self.error = self.calculator.error();
        if let (Err(reason), None) = (self.calculator.result(), self.error) {
            // Expected while typing (e.g. `5÷0` on the way to `5÷0.5`), so not an error.
            tracing::debug!(
                "showing the typed number, the formula can't be evaluated yet: {reason}"
            );
        }
        cx.notify();
    }

    fn save(&mut self, expression: String, result: String, cx: &mut Context<Self>) {
        let Some(store) = self.services.store.clone() else {
            return;
        };
        let timestamp = (self.services.now_ms)();
        cx.spawn(async move |this, cx| {
            let saved = cx
                .background_executor()
                .spawn(async move { store.append(timestamp, &expression, &result) })
                .await;
            log_window_closed(this.update(cx, |this, cx| {
                match saved {
                    Ok(entry) => this.insert_row(entry.into()),
                    Err(error) => {
                        tracing::error!("could not save calculation: {error}");
                        this.status =
                            Some("We couldn't save that calculation to the history.".into());
                    }
                }
                cx.notify();
            }));
        })
        .detach();
    }

    /// Inserts `row` keeping newest-first order, so out-of-order saves still sort correctly.
    fn insert_row(&mut self, row: HistoryRow) {
        let position = self
            .history
            .partition_point(|existing| existing.id > row.id);
        if self
            .history
            .get(position)
            .is_some_and(|existing| existing.id == row.id)
        {
            return;
        }
        self.history.insert(position, row);
        self.history
            .truncate(usize::try_from(MAX_ENTRIES).unwrap_or(usize::MAX));
    }

    /// Copies the result to the clipboard. Refuses when the formula has no result yet,
    /// so a placeholder such as the typed `0` of `5÷0` is never copied.
    pub fn copy(&mut self, cx: &mut Context<Self>) {
        match self.calculator.result() {
            Ok(result) => {
                self.status = Some(format!("Copied {result}").into());
                cx.write_to_clipboard(ClipboardItem::new_string(result));
            }
            Err(reason) => {
                tracing::debug!("nothing to copy: {reason}");
                self.status = Some("There's no result to copy yet.".into());
            }
        }
        cx.notify();
    }

    /// Pastes a number from the clipboard into the calculator.
    pub fn paste(&mut self, cx: &mut Context<Self>) {
        let text = cx
            .read_from_clipboard()
            .and_then(|item| item.text())
            .unwrap_or_default();
        self.status = match self.calculator.paste(&text) {
            Ok(()) => None,
            Err(error) => Some(error.to_string().into()),
        };
        self.sync_display(cx);
    }

    fn recall(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(row) = self.history.get(ix) else {
            return;
        };
        self.status = match self.calculator.recall(&row.result) {
            Ok(()) => None,
            Err(error) => {
                tracing::error!("could not reload history result {:?}: {error}", row.result);
                Some("We couldn't reload that result.".into())
            }
        };
        self.sync_display(cx);
    }

    /// Opens the menu, or closes it when it is open.
    fn toggle_menu(&mut self, cx: &mut Context<Self>) {
        self.menu_open = !self.menu_open;
        if self.menu_open {
            self.menu_selected = menu::index_of(MenuItem::Theme(self.services.theme)).unwrap_or(0);
        }
        cx.notify();
    }

    /// Handles a key while the menu is open: arrows move the highlight, Enter or Space
    /// runs the highlighted item, Escape closes.
    fn on_menu_key(&mut self, key: &str, cx: &mut Context<Self>) {
        match key {
            "down" => self.menu_selected = menu::step(self.menu_selected, true),
            "up" => self.menu_selected = menu::step(self.menu_selected, false),
            "home" => self.menu_selected = 0,
            "end" => self.menu_selected = menu::item_count() - 1,
            "enter" | "space" => {
                if let Some(item) = menu::item_at(self.menu_selected) {
                    self.choose_menu_item(item, cx);
                    return;
                }
            }
            "escape" => self.menu_open = false,
            _ => return,
        }
        cx.notify();
    }

    /// Runs a menu action and closes the menu.
    fn choose_menu_item(&mut self, item: MenuItem, cx: &mut Context<Self>) {
        self.menu_open = false;
        match item {
            MenuItem::Theme(theme) => self.set_theme(theme, cx),
            MenuItem::CopyResult => self.copy(cx),
            MenuItem::PasteNumber => self.paste(cx),
            MenuItem::OpenLogs => self.open_logs(cx),
            MenuItem::ExportLogs => self.export_logs(cx),
        }
        // Needed even though most actions notify: the log export only notifies after its
        // dialog closes, and the menu must disappear now.
        cx.notify();
    }

    /// Applies a theme and saves it in the background. Choosing the current theme saves
    /// again, so a failed save can be retried.
    fn set_theme(&mut self, theme: ThemePreference, cx: &mut Context<Self>) {
        self.services.theme = theme;
        cx.notify();
        let Some(store) = self.services.store.clone() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let saved = cx
                .background_executor()
                .spawn(async move { store.set_theme(theme) })
                .await;
            if let Err(error) = saved {
                tracing::error!("could not save theme: {error}");
                log_window_closed(this.update(cx, |this, cx| {
                    this.status = Some("We couldn't save your theme choice.".into());
                    cx.notify();
                }));
            }
        })
        .detach();
    }

    /// Asks for confirmation, then deletes all history.
    fn confirm_clear_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.history.len();
        if count == 0 {
            return;
        }
        let title = if count == 1 {
            "Delete 1 entry?".to_owned()
        } else {
            format!("Delete {count} entries?")
        };
        let answer = window.prompt(
            PromptLevel::Warning,
            &title,
            Some("This can't be undone."),
            &["Delete history", "Cancel"],
            cx,
        );
        cx.spawn(async move |this, cx| {
            if answer.await == Ok(0) {
                log_window_closed(this.update(cx, Self::clear_history));
            }
        })
        .detach();
    }

    fn clear_history(&mut self, cx: &mut Context<Self>) {
        let Some(store) = self.services.store.clone() else {
            return;
        };
        cx.spawn(async move |this, cx| {
            let cleared = cx
                .background_executor()
                .spawn(async move { store.clear_history() })
                .await;
            log_window_closed(this.update(cx, |this, cx| {
                match cleared {
                    Ok(_) => {
                        this.history.clear();
                        this.status = Some("History cleared.".into());
                    }
                    Err(error) => {
                        tracing::error!("could not clear history: {error}");
                        this.status =
                            Some("We couldn't clear the history. Try again in a moment.".into());
                    }
                }
                cx.notify();
            }));
        })
        .detach();
    }

    fn open_logs(&mut self, cx: &mut Context<Self>) {
        match &self.services.log_dir {
            Some(dir) => cx.open_with_system(dir),
            None => self.status = Some("We couldn't find the logs folder.".into()),
        }
        cx.notify();
    }

    fn export_logs(&mut self, cx: &mut Context<Self>) {
        let Some(dir) = self.services.log_dir.clone() else {
            self.status = Some("We couldn't find the logs folder.".into());
            cx.notify();
            return;
        };
        let start = paths::export_dir().unwrap_or_else(|| dir.clone());
        let chosen = cx.prompt_for_new_path(&start, Some("rcalc-logs.log"));
        cx.spawn(async move |this, cx| {
            let destination = match chosen.await {
                Ok(Ok(Some(path))) => path,
                Ok(Ok(None)) => return,
                Err(error) => {
                    tracing::warn!("the save dialog closed without an answer: {error}");
                    return;
                }
                Ok(Err(error)) => {
                    tracing::error!("could not open the save dialog: {error}");
                    log_window_closed(this.update(cx, |this, cx| {
                        this.status = Some("We couldn't open the save dialog. Try again.".into());
                        cx.notify();
                    }));
                    return;
                }
            };
            let exported = cx
                .background_executor()
                .spawn(async move { logging::export(&dir, &destination) })
                .await;
            log_window_closed(this.update(cx, |this, cx| {
                this.status = Some(match exported {
                    Ok(()) => "Logs exported.".into(),
                    Err(logging::LogError::NoLogs) => "There are no logs to export yet.".into(),
                    Err(error) => {
                        tracing::error!("could not export logs: {error}");
                        "We couldn't export the logs. Check that you can write to that folder and try again.".into()
                    }
                });
                cx.notify();
            }));
        })
        .detach();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        if keystroke.modifiers.secondary() {
            match keystroke.key.as_str() {
                "c" => self.copy(cx),
                "v" => self.paste(cx),
                "m" => self.toggle_menu(cx),
                _ => {}
            }
            return;
        }
        // While the menu is open it owns the rest of the keyboard, so a stray key can't
        // change the calculation behind it.
        if self.menu_open {
            self.on_menu_key(&keystroke.key, cx);
            return;
        }
        if keystroke.modifiers.alt || keystroke.modifiers.platform {
            return;
        }
        if let Some(key) = keys::from_keyboard(&keystroke.key, keystroke.key_char.as_deref()) {
            self.press(key, cx);
        }
    }

    fn render_key(
        index: usize,
        (label, key, style): (&'static str, Key, KeyStyle),
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (background, text) = match style {
            KeyStyle::Plain => (palette.key_background, palette.key_text),
            KeyStyle::Operator => (palette.operator_background, palette.key_text),
            KeyStyle::Accent => (palette.accent_background, palette.accent_text),
        };
        div()
            .id(("key", index))
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .h(px(52.0))
            .rounded_md()
            .bg(rgb(background))
            .text_color(rgb(text))
            .text_size(px(20.0))
            .cursor_pointer()
            .hover(|style| style.opacity(0.85))
            .active(|style| style.opacity(0.7))
            .on_click(cx.listener(move |this, _event, _window, cx| this.press(key, cx)))
            .child(label)
    }

    fn render_toolbar_button(
        id: &'static str,
        label: impl Into<SharedString>,
        palette: Palette,
        on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
    ) -> impl IntoElement {
        div()
            .id(id)
            .flex()
            .items_center()
            .h(px(MENU_BUTTON_HEIGHT))
            .px_3()
            .rounded_md()
            .bg(rgb(palette.key_background))
            .text_color(rgb(palette.key_text))
            .text_sm()
            .cursor_pointer()
            .hover(|style| style.opacity(0.85))
            .on_click(on_click)
            .child(label.into())
    }

    fn render_history(
        &mut self,
        palette: Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let count = self.history.len();
        let header = div()
            .flex()
            .items_center()
            .justify_between()
            .p_2()
            .child(div().text_color(rgb(palette.display_text)).child("History"))
            .when(count > 0, |header| {
                header.child(Self::render_toolbar_button(
                    "delete-history",
                    "Delete history",
                    palette,
                    cx.listener(|this, _event, window, cx| this.confirm_clear_history(window, cx)),
                ))
            });
        let body = if count == 0 {
            div()
                .p_3()
                .text_sm()
                .text_color(rgb(palette.secondary_text))
                .child(EMPTY_HISTORY)
                .into_any_element()
        } else {
            uniform_list(
                "history",
                count,
                cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                    range
                        .filter_map(|ix| {
                            let row = this.history.get(ix)?;
                            Some(
                                div()
                                    .id(("history-row", ix))
                                    .flex()
                                    .flex_col()
                                    .justify_center()
                                    .h(px(HISTORY_ROW_HEIGHT))
                                    .px_3()
                                    .cursor_pointer()
                                    .hover(|style| style.bg(rgb(palette.key_background)))
                                    .on_click(cx.listener(move |this, _event, _window, cx| {
                                        this.recall(ix, cx);
                                    }))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(rgb(palette.secondary_text))
                                            .truncate()
                                            .child(row.expression.clone()),
                                    )
                                    .child(
                                        div()
                                            .text_lg()
                                            .text_color(rgb(palette.display_text))
                                            .truncate()
                                            .child(row.result.clone()),
                                    ),
                            )
                        })
                        .collect()
                }),
            )
            .size_full()
            .into_any_element()
        };
        div()
            .flex()
            .flex_col()
            .w(px(260.0))
            .h_full()
            .bg(rgb(palette.panel))
            .border_l_1()
            .border_color(rgb(palette.border))
            .child(header)
            .child(div().flex_1().min_h_0().child(body))
    }
}

impl CalculatorView {
    /// The button that opens the menu, top left.
    fn render_menu_button(palette: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex()
            .p(px(MENU_BUTTON_PADDING))
            .child(Self::render_toolbar_button(
                "menu",
                "☰",
                palette,
                cx.listener(|this, _event, _window, cx| this.toggle_menu(cx)),
            ))
    }

    /// The dropdown and the backdrop behind it. Both occlude what is underneath, so clicks
    /// on the keypad don't fall through, and a click on the backdrop closes the menu.
    fn render_menu(
        &self,
        palette: Palette,
        window_height: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut panel = div()
            .id("menu")
            .occlude()
            .absolute()
            .top(px(MENU_TOP))
            .left(px(8.0))
            .w(px(220.0))
            .max_h((window_height - px(MENU_TOP + MENU_BOTTOM_MARGIN)).max(px(0.0)))
            .overflow_y_scroll()
            .py_1()
            .rounded_md()
            .border_1()
            .border_color(rgb(palette.border))
            .bg(rgb(palette.panel))
            .shadow_lg();
        let mut index: usize = 0;
        for (group_ix, group) in MENU.iter().enumerate() {
            if group_ix > 0 {
                panel = panel.child(div().h(px(1.0)).my_1().bg(rgb(palette.border)));
            }
            if let Some(heading) = group.heading {
                panel = panel.child(
                    div()
                        .px_3()
                        .py_1()
                        .text_xs()
                        .text_color(rgb(palette.secondary_text))
                        .child(heading),
                );
            }
            for &item in group.items {
                let selected = item == MenuItem::Theme(self.services.theme);
                let highlighted = index == self.menu_selected;
                panel = panel.child(
                    div()
                        .id(("menu-item", index))
                        .flex()
                        .justify_between()
                        .px_3()
                        .py_1()
                        .text_color(rgb(palette.display_text))
                        .cursor_pointer()
                        .when(highlighted, |row| row.bg(rgb(palette.key_background)))
                        .hover(|style| style.bg(rgb(palette.key_background)))
                        .on_click(cx.listener(move |this, _event, _window, cx| {
                            this.choose_menu_item(item, cx);
                        }))
                        .child(item.label())
                        .when(selected, |row| row.child("✓")),
                );
                index += 1;
            }
        }
        div()
            .id("menu-layer")
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(
                div()
                    .id("menu-backdrop")
                    .occlude()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .on_click(cx.listener(|this, _event, _window, cx| this.toggle_menu(cx))),
            )
            .child(panel)
    }

    fn render_display(&self, palette: Palette) -> impl IntoElement + use<> {
        let expression_line = match self.error {
            Some(error) => div()
                .text_color(rgb(palette.error_text))
                .child(error.to_string()),
            None => div()
                .text_color(rgb(palette.secondary_text))
                .child(self.formula.clone()),
        };
        div()
            .flex()
            .flex_col()
            .items_end()
            .gap_1()
            .p_3()
            .rounded_md()
            .bg(rgb(palette.display_background))
            .overflow_hidden()
            .child(div().h(px(20.0)).text_sm().child(expression_line))
            .child(
                div()
                    .text_size(px(34.0))
                    .text_color(rgb(palette.display_text))
                    .child(self.display.clone()),
            )
    }

    fn render_keypad(palette: Palette, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let mut keypad = div().flex().flex_col().gap_2();
        for (row_ix, row) in KEYPAD.into_iter().enumerate() {
            let mut keys_row = div().flex().gap_2();
            for (col_ix, spec) in row.into_iter().enumerate() {
                keys_row = keys_row.child(Self::render_key(row_ix * 4 + col_ix, spec, palette, cx));
            }
            keypad = keypad.child(keys_row);
        }
        keypad
    }

    fn render_status_bar(&self, palette: Palette) -> impl IntoElement + use<> {
        let notice = self.status.clone().or_else(|| {
            self.services
                .store
                .is_none()
                .then(|| SharedString::from(HISTORY_UNAVAILABLE))
        });
        div()
            .h(px(28.0))
            .px_3()
            .flex()
            .items_center()
            .text_sm()
            .text_color(rgb(palette.secondary_text))
            .children(notice)
    }
}

impl Render for CalculatorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let appearance = theme::resolve(self.services.theme, self.system_appearance);
        let palette = theme::palette(appearance);

        let menu_button = Self::render_menu_button(palette, cx);
        let display = self.render_display(palette);
        let keypad = Self::render_keypad(palette, cx);
        let status_bar = self.render_status_bar(palette);
        let history = self.render_history(palette, cx);
        let menu = self
            .menu_open
            .then(|| self.render_menu(palette, window.viewport_size().height, cx));

        div()
            .id("calculator")
            .relative()
            .key_context("Calculator")
            .track_focus(&self.focus)
            .on_key_down(
                cx.listener(|this, event: &KeyDownEvent, _window, cx| this.on_key_down(event, cx)),
            )
            .flex()
            .flex_col()
            .size_full()
            .bg(rgb(palette.window))
            .text_color(rgb(palette.display_text))
            .child(menu_button)
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .gap_3()
                            .p_3()
                            .child(display)
                            .child(keypad),
                    )
                    .child(history),
            )
            .child(status_bar)
            .children(menu)
    }
}

#[cfg(test)]
mod tests {
    use gpui::{TestAppContext, WindowHandle};

    use super::*;
    use crate::store::Store;

    fn services(store: Option<Store>) -> Services {
        Services {
            store,
            log_dir: None,
            theme: ThemePreference::System,
            now_ms: || 42,
        }
    }

    fn open_store(dir: &tempfile::TempDir) -> Store {
        Store::open(&dir.path().join("rcalc.redb")).unwrap()
    }

    fn open_view(cx: &mut TestAppContext, store: Option<Store>) -> WindowHandle<CalculatorView> {
        let window = cx.add_window(|window, cx| CalculatorView::new(services(store), window, cx));
        cx.run_until_parked();
        window
    }

    fn press_all(cx: &mut TestAppContext, window: WindowHandle<CalculatorView>, keys: &[Key]) {
        for key in keys {
            window
                .update(cx, |view, _window, cx| view.press(*key, cx))
                .unwrap();
        }
        cx.run_until_parked();
    }

    fn read<R>(
        cx: &mut TestAppContext,
        window: WindowHandle<CalculatorView>,
        f: impl FnOnce(&CalculatorView) -> R,
    ) -> R {
        window.read_with(cx, |view, _| f(view)).unwrap()
    }

    const TWELVE_TIMES_THREE: [Key; 5] = [
        Key::Digit(1),
        Key::Digit(2),
        Key::Operator(Operator::Multiply),
        Key::Digit(3),
        Key::Equals,
    ];

    #[gpui::test]
    fn keyboard_input_drives_the_calculator(cx: &mut TestAppContext) {
        let window = open_view(cx, None);
        cx.simulate_input(window.into(), "12*3");
        cx.simulate_keystrokes(window.into(), "enter");
        assert_eq!(read(cx, window, |view| view.display.to_string()), "36");
    }

    #[gpui::test]
    fn finished_calculations_are_saved_and_reloaded(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(&dir);
        let window = open_view(cx, Some(store.clone()));
        press_all(cx, window, &TWELVE_TIMES_THREE);
        assert_eq!(read(cx, window, |view| view.history.len()), 1);

        // redb locks its file, so the second window shares the open store.
        let reopened = open_view(cx, Some(store));
        let rows = read(cx, reopened, |view| {
            view.history
                .iter()
                .map(|row| (row.expression.to_string(), row.result.to_string()))
                .collect::<Vec<_>>()
        });
        assert_eq!(rows, vec![("12 × 3".to_owned(), "36".to_owned())]);
    }

    #[gpui::test]
    fn clicking_a_history_entry_reloads_its_result(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let window = open_view(cx, Some(open_store(&dir)));
        press_all(cx, window, &TWELVE_TIMES_THREE);
        press_all(cx, window, &[Key::AllClear]);
        assert_eq!(read(cx, window, |view| view.display.to_string()), "0");

        window
            .update(cx, |view, _window, cx| view.recall(0, cx))
            .unwrap();
        assert_eq!(read(cx, window, |view| view.display.to_string()), "36");
    }

    #[gpui::test]
    fn deleting_history_asks_first_and_can_be_cancelled(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(&dir);
        let window = open_view(cx, Some(store.clone()));
        press_all(cx, window, &TWELVE_TIMES_THREE);

        window
            .update(cx, |view, window, cx| {
                view.confirm_clear_history(window, cx);
            })
            .unwrap();
        assert!(cx.has_pending_prompt());
        assert_eq!(
            read(cx, window, |view| view.history.len()),
            1,
            "nothing is deleted before the answer"
        );
        cx.simulate_prompt_answer("Cancel");
        cx.run_until_parked();

        assert_eq!(read(cx, window, |view| view.history.len()), 1);
        assert_eq!(store.recent(10).unwrap().len(), 1);
    }

    #[gpui::test]
    fn confirming_deletes_the_history_everywhere(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(&dir);
        let window = open_view(cx, Some(store.clone()));
        press_all(cx, window, &TWELVE_TIMES_THREE);

        window
            .update(cx, |view, window, cx| {
                view.confirm_clear_history(window, cx);
            })
            .unwrap();
        cx.simulate_prompt_answer("Delete history");
        cx.run_until_parked();

        assert_eq!(read(cx, window, |view| view.history.len()), 0);
        assert_eq!(store.recent(10).unwrap().len(), 0);
        assert_eq!(
            read(cx, window, |view| view.status.clone()),
            Some("History cleared.".into())
        );
    }

    #[gpui::test]
    fn deleting_an_empty_history_asks_nothing(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let window = open_view(cx, Some(open_store(&dir)));
        window
            .update(cx, |view, window, cx| {
                view.confirm_clear_history(window, cx);
            })
            .unwrap();
        assert!(!cx.has_pending_prompt());
    }

    #[gpui::test]
    fn copy_puts_the_display_on_the_clipboard(cx: &mut TestAppContext) {
        let window = open_view(cx, None);
        press_all(cx, window, &TWELVE_TIMES_THREE);
        window
            .update(cx, |view, _window, cx| view.copy(cx))
            .unwrap();
        assert_eq!(
            cx.read_from_clipboard().and_then(|item| item.text()),
            Some("36".to_owned())
        );
    }

    #[gpui::test]
    fn paste_reads_numbers_from_the_clipboard(cx: &mut TestAppContext) {
        let window = open_view(cx, None);
        cx.write_to_clipboard(ClipboardItem::new_string("1,234.5".to_owned()));
        window
            .update(cx, |view, _window, cx| view.paste(cx))
            .unwrap();
        assert_eq!(read(cx, window, |view| view.display.to_string()), "1234.5");
    }

    #[gpui::test]
    fn pasting_text_shows_a_message_and_keeps_the_display(cx: &mut TestAppContext) {
        let window = open_view(cx, None);
        press_all(cx, window, &[Key::Digit(7)]);
        cx.write_to_clipboard(ClipboardItem::new_string("seven".to_owned()));
        window
            .update(cx, |view, _window, cx| view.paste(cx))
            .unwrap();
        assert_eq!(read(cx, window, |view| view.display.to_string()), "7");
        assert_eq!(
            read(cx, window, |view| view.status.clone()),
            Some("Can't paste that. Copy a plain number, like 1234.5.".into())
        );
    }

    fn choose(cx: &mut TestAppContext, window: WindowHandle<CalculatorView>, item: MenuItem) {
        window
            .update(cx, |view, _window, cx| view.choose_menu_item(item, cx))
            .unwrap();
        cx.run_until_parked();
    }

    fn toggle_menu(cx: &mut TestAppContext, window: WindowHandle<CalculatorView>) {
        window
            .update(cx, |view, _window, cx| view.toggle_menu(cx))
            .unwrap();
    }

    #[gpui::test]
    fn choosing_a_theme_saves_it_and_closes_the_menu(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(&dir);
        let window = open_view(cx, Some(store.clone()));
        toggle_menu(cx, window);
        assert!(read(cx, window, |view| view.menu_open));

        for theme in [
            ThemePreference::Dark,
            ThemePreference::Light,
            ThemePreference::System,
        ] {
            if !read(cx, window, |view| view.menu_open) {
                toggle_menu(cx, window);
            }
            assert!(read(cx, window, |view| view.menu_open));
            choose(cx, window, MenuItem::Theme(theme));
            assert_eq!(read(cx, window, |view| view.services.theme), theme);
            assert_eq!(store.theme().unwrap(), theme);
            assert!(!read(cx, window, |view| view.menu_open), "{theme:?}");
        }
    }

    #[gpui::test]
    fn the_menu_button_opens_and_closes_the_menu(cx: &mut TestAppContext) {
        let window = open_view(cx, None);
        assert!(!read(cx, window, |view| view.menu_open));
        toggle_menu(cx, window);
        assert!(read(cx, window, |view| view.menu_open));
        toggle_menu(cx, window);
        assert!(!read(cx, window, |view| view.menu_open));
    }

    #[gpui::test]
    fn escape_closes_the_menu_and_other_keys_are_ignored_while_it_is_open(cx: &mut TestAppContext) {
        let window = open_view(cx, None);
        toggle_menu(cx, window);

        cx.simulate_input(window.into(), "7");
        assert_eq!(read(cx, window, |view| view.display.to_string()), "0");
        assert!(read(cx, window, |view| view.menu_open));

        cx.simulate_keystrokes(window.into(), "escape");
        assert!(!read(cx, window, |view| view.menu_open));

        cx.simulate_input(window.into(), "7");
        assert_eq!(read(cx, window, |view| view.display.to_string()), "7");
    }

    #[gpui::test]
    fn copy_refuses_while_the_formula_has_no_result(cx: &mut TestAppContext) {
        let window = open_view(cx, None);
        cx.write_to_clipboard(ClipboardItem::new_string("keep".to_owned()));
        press_all(
            cx,
            window,
            &[
                Key::Digit(5),
                Key::Operator(Operator::Divide),
                Key::Digit(0),
            ],
        );
        window
            .update(cx, |view, _window, cx| view.copy(cx))
            .unwrap();
        assert_eq!(
            cx.read_from_clipboard().and_then(|item| item.text()),
            Some("keep".to_owned()),
            "the placeholder 0 is not copied"
        );
        assert_eq!(
            read(cx, window, |view| view.status.clone()),
            Some("There's no result to copy yet.".into())
        );
    }

    #[gpui::test]
    fn arrows_and_enter_drive_the_menu(cx: &mut TestAppContext) {
        let window = open_view(cx, None);
        toggle_menu(cx, window);
        assert_eq!(read(cx, window, |view| view.menu_selected), 0, "System");

        cx.simulate_keystrokes(window.into(), "down down");
        assert_eq!(read(cx, window, |view| view.menu_selected), 2);
        cx.simulate_keystrokes(window.into(), "up up up");
        assert_eq!(read(cx, window, |view| view.menu_selected), 6, "wraps");
        cx.simulate_keystrokes(window.into(), "home down");
        assert_eq!(read(cx, window, |view| view.menu_selected), 1);

        cx.simulate_keystrokes(window.into(), "enter");
        cx.run_until_parked();
        assert_eq!(
            read(cx, window, |view| view.services.theme),
            ThemePreference::Light
        );
        assert!(!read(cx, window, |view| view.menu_open));

        toggle_menu(cx, window);
        assert_eq!(
            read(cx, window, |view| view.menu_selected),
            1,
            "opens on the current theme"
        );
    }

    #[gpui::test]
    fn copy_and_paste_work_from_the_menu(cx: &mut TestAppContext) {
        let window = open_view(cx, None);
        press_all(
            cx,
            window,
            &[Key::Digit(2), Key::Operator(Operator::Add), Key::Digit(3)],
        );
        choose(cx, window, MenuItem::CopyResult);
        assert_eq!(
            cx.read_from_clipboard().and_then(|item| item.text()),
            Some("5".to_owned()),
            "copies the live result"
        );

        cx.write_to_clipboard(ClipboardItem::new_string("10".to_owned()));
        choose(cx, window, MenuItem::PasteNumber);
        assert_eq!(read(cx, window, |view| view.display.to_string()), "12");
    }

    #[gpui::test]
    fn the_display_shows_the_live_result_and_the_formula_shows_everything_typed(
        cx: &mut TestAppContext,
    ) {
        let window = open_view(cx, None);
        press_all(
            cx,
            window,
            &[Key::Digit(2), Key::Operator(Operator::Add), Key::Digit(3)],
        );
        assert_eq!(read(cx, window, |view| view.display.to_string()), "5");
        assert_eq!(read(cx, window, |view| view.formula.to_string()), "2 + 3");

        press_all(
            cx,
            window,
            &[Key::Operator(Operator::Multiply), Key::Digit(4)],
        );
        assert_eq!(read(cx, window, |view| view.display.to_string()), "14");
        assert_eq!(
            read(cx, window, |view| view.formula.to_string()),
            "2 + 3 × 4"
        );

        press_all(cx, window, &[Key::Equals]);
        assert_eq!(read(cx, window, |view| view.display.to_string()), "14");
        assert_eq!(
            read(cx, window, |view| view.formula.to_string()),
            "2 + 3 × 4 ="
        );
    }

    #[gpui::test]
    fn a_long_formula_keeps_its_newest_characters(cx: &mut TestAppContext) {
        let window = open_view(cx, None);
        let mut keys = vec![Key::Digit(1)];
        for _ in 0..30 {
            keys.push(Key::Operator(Operator::Add));
            keys.push(Key::Digit(1));
        }
        press_all(cx, window, &keys);
        let formula = read(cx, window, |view| view.formula.to_string());
        assert_eq!(formula.chars().count(), FORMULA_MAX_CHARS);
        assert!(
            formula.starts_with('…') && formula.ends_with("+ 1"),
            "{formula}"
        );
        assert_eq!(read(cx, window, |view| view.display.to_string()), "31");
    }

    #[gpui::test]
    fn works_without_a_database(cx: &mut TestAppContext) {
        let window = open_view(cx, None);
        press_all(cx, window, &TWELVE_TIMES_THREE);
        assert_eq!(read(cx, window, |view| view.display.to_string()), "36");
        assert_eq!(read(cx, window, |view| view.history.len()), 0);
    }

    #[gpui::test]
    fn history_stays_newest_first_when_saves_finish_out_of_order(cx: &mut TestAppContext) {
        let window = open_view(cx, None);
        window
            .update(cx, |view, _window, cx| {
                for id in [1, 3, 2, 3] {
                    view.insert_row(HistoryRow {
                        id,
                        expression: "".into(),
                        result: "".into(),
                    });
                }
                cx.notify();
            })
            .unwrap();
        assert_eq!(
            read(cx, window, |view| view
                .history
                .iter()
                .map(|row| row.id)
                .collect::<Vec<_>>()),
            [3, 2, 1]
        );
    }

    #[gpui::test]
    fn loading_history_keeps_rows_saved_in_the_meantime(cx: &mut TestAppContext) {
        let dir = tempfile::tempdir().unwrap();
        let store = open_store(&dir);
        store.append(1, "1 + 1", "2").unwrap();
        let window = open_view(cx, Some(store));
        window
            .update(cx, |view, _window, cx| {
                view.insert_row(HistoryRow {
                    id: 50,
                    expression: "".into(),
                    result: "newer".into(),
                });
                view.load_history(cx);
            })
            .unwrap();
        cx.run_until_parked();
        let ids = read(cx, window, |view| {
            view.history.iter().map(|row| row.id).collect::<Vec<_>>()
        });
        assert_eq!(ids, [50, 0]);
    }
}
