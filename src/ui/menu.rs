//! Contents of the hamburger menu. Free of GPUI types so it can be unit-tested.

use crate::store::ThemePreference;

/// An action in the hamburger menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuItem {
    /// Switches the theme preference.
    Theme(ThemePreference),
    /// Copies the displayed result.
    CopyResult,
    /// Pastes a number from the clipboard.
    PasteNumber,
    /// Opens the log folder.
    OpenLogs,
    /// Exports the logs to a file.
    ExportLogs,
}

impl MenuItem {
    /// Text shown for the item in the menu.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Theme(ThemePreference::System) => "System",
            Self::Theme(ThemePreference::Light) => "Light",
            Self::Theme(ThemePreference::Dark) => "Dark",
            Self::CopyResult => "Copy result",
            Self::PasteNumber => "Paste number",
            Self::OpenLogs => "Open logs",
            Self::ExportLogs => "Export logs",
        }
    }
}

/// Items shown together, with an optional heading. Groups are separated by a line.
pub struct MenuGroup {
    /// Small caption above the group.
    pub heading: Option<&'static str>,
    /// The group's items, top to bottom.
    pub items: &'static [MenuItem],
}

/// The menu, top to bottom.
pub const MENU: [MenuGroup; 3] = [
    MenuGroup {
        heading: Some("Theme"),
        items: &[
            MenuItem::Theme(ThemePreference::System),
            MenuItem::Theme(ThemePreference::Light),
            MenuItem::Theme(ThemePreference::Dark),
        ],
    },
    MenuGroup {
        heading: None,
        items: &[MenuItem::CopyResult, MenuItem::PasteNumber],
    },
    MenuGroup {
        heading: None,
        items: &[MenuItem::OpenLogs, MenuItem::ExportLogs],
    },
];

/// Number of items in the menu.
#[must_use]
pub fn item_count() -> usize {
    MENU.iter().map(|group| group.items.len()).sum()
}

/// The item at `index`, counting top to bottom across groups.
#[must_use]
pub fn item_at(index: usize) -> Option<MenuItem> {
    MENU.iter()
        .flat_map(|group| group.items)
        .nth(index)
        .copied()
}

/// Position of `item` in the menu, counting top to bottom across groups.
#[must_use]
pub fn index_of(item: MenuItem) -> Option<usize> {
    MENU.iter()
        .flat_map(|group| group.items)
        .position(|&candidate| candidate == item)
}

/// The item after (`forward`) or before `current`, wrapping around at the ends.
#[must_use]
pub fn step(current: usize, forward: bool) -> usize {
    let count = item_count();
    if forward {
        (current + 1) % count
    } else {
        (current + count - 1) % count
    }
}

#[cfg(test)]
mod tests {
    use super::{MENU, MenuItem, index_of, item_at, item_count, step};
    use crate::store::ThemePreference;

    fn labels() -> Vec<&'static str> {
        MENU.iter()
            .flat_map(|group| group.items)
            .map(|item| item.label())
            .collect()
    }

    #[test]
    fn menu_lists_every_action_in_order() {
        assert_eq!(
            labels(),
            [
                "System",
                "Light",
                "Dark",
                "Copy result",
                "Paste number",
                "Open logs",
                "Export logs"
            ]
        );
    }

    #[test]
    fn themes_come_first_under_a_heading_and_cover_every_preference() {
        assert_eq!(MENU[0].heading, Some("Theme"));
        assert_eq!(
            MENU[0].items,
            [
                MenuItem::Theme(ThemePreference::System),
                MenuItem::Theme(ThemePreference::Light),
                MenuItem::Theme(ThemePreference::Dark),
            ]
        );
    }

    #[test]
    fn action_labels_start_with_a_verb_in_sentence_case() {
        for item in [
            MenuItem::CopyResult,
            MenuItem::PasteNumber,
            MenuItem::OpenLogs,
            MenuItem::ExportLogs,
        ] {
            let label = item.label();
            let first = label.split(' ').next().unwrap();
            assert!(
                ["Copy", "Paste", "Open", "Export"].contains(&first),
                "{label}"
            );
            assert_eq!(label, {
                let mut lowered = label.to_lowercase();
                lowered[..1].make_ascii_uppercase();
                lowered
            });
        }
    }

    #[test]
    fn items_are_addressed_top_to_bottom_across_groups() {
        assert_eq!(item_count(), 7);
        assert_eq!(item_at(0), Some(MenuItem::Theme(ThemePreference::System)));
        assert_eq!(item_at(3), Some(MenuItem::CopyResult));
        assert_eq!(item_at(6), Some(MenuItem::ExportLogs));
        assert_eq!(item_at(7), None);
        for index in 0..item_count() {
            assert_eq!(index_of(item_at(index).unwrap()), Some(index));
        }
    }

    #[test]
    fn stepping_wraps_around_at_both_ends() {
        assert_eq!(step(0, true), 1);
        assert_eq!(step(6, true), 0);
        assert_eq!(step(1, false), 0);
        assert_eq!(step(0, false), 6);
    }
}
