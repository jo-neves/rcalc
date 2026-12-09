//! Theme resolution and colour palettes. Free of GPUI types so it can be unit-tested.

use crate::store::ThemePreference;

/// A concrete look. `System` resolves to one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

/// Picks the look to draw, given the user's preference and the OS appearance.
#[must_use]
pub fn resolve(preference: ThemePreference, system: Appearance) -> Appearance {
    match preference {
        ThemePreference::System => system,
        ThemePreference::Light => Appearance::Light,
        ThemePreference::Dark => Appearance::Dark,
    }
}

/// The next preference when the theme button is pressed.
#[must_use]
pub fn next_preference(preference: ThemePreference) -> ThemePreference {
    match preference {
        ThemePreference::System => ThemePreference::Light,
        ThemePreference::Light => ThemePreference::Dark,
        ThemePreference::Dark => ThemePreference::System,
    }
}

/// Label for the theme button.
#[must_use]
pub fn preference_label(preference: ThemePreference) -> &'static str {
    match preference {
        ThemePreference::System => "Theme: system",
        ThemePreference::Light => "Theme: light",
        ThemePreference::Dark => "Theme: dark",
    }
}

/// Colours as `0xRRGGBB`.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub window: u32,
    pub panel: u32,
    pub border: u32,
    pub display_background: u32,
    pub display_text: u32,
    pub secondary_text: u32,
    pub error_text: u32,
    pub key_background: u32,
    pub key_text: u32,
    pub operator_background: u32,
    pub accent_background: u32,
    pub accent_text: u32,
}

const LIGHT: Palette = Palette {
    window: 0x00F2_F2F2,
    panel: 0x00FA_FAFA,
    border: 0x00C8_C8C8,
    display_background: 0x00FF_FFFF,
    display_text: 0x001A_1A1A,
    secondary_text: 0x005C_5C5C,
    error_text: 0x00B3_261E,
    key_background: 0x00E4_E4E4,
    key_text: 0x001A_1A1A,
    operator_background: 0x00D0_DCF5,
    accent_background: 0x001F_6FEB,
    accent_text: 0x00FF_FFFF,
};

const DARK: Palette = Palette {
    window: 0x001E_1E1E,
    panel: 0x0026_2626,
    border: 0x0044_4444,
    display_background: 0x0015_1515,
    display_text: 0x00F2_F2F2,
    secondary_text: 0x00A6_A6A6,
    error_text: 0x00F2_B8B5,
    key_background: 0x0033_3333,
    key_text: 0x00F2_F2F2,
    operator_background: 0x003F_4F73,
    accent_background: 0x004C_8DF6,
    accent_text: 0x000B_0B0B,
};

#[must_use]
pub fn palette(appearance: Appearance) -> Palette {
    match appearance {
        Appearance::Light => LIGHT,
        Appearance::Dark => DARK,
    }
}

#[cfg(test)]
mod tests {
    use super::{Appearance, Palette, next_preference, palette, resolve};
    use crate::store::ThemePreference;

    #[test]
    fn explicit_preferences_ignore_the_system() {
        for system in [Appearance::Light, Appearance::Dark] {
            assert_eq!(resolve(ThemePreference::Light, system), Appearance::Light);
            assert_eq!(resolve(ThemePreference::Dark, system), Appearance::Dark);
        }
    }

    #[test]
    fn system_preference_follows_the_system() {
        assert_eq!(
            resolve(ThemePreference::System, Appearance::Dark),
            Appearance::Dark
        );
        assert_eq!(
            resolve(ThemePreference::System, Appearance::Light),
            Appearance::Light
        );
    }

    #[test]
    fn preference_cycles_through_all_three() {
        let mut preference = ThemePreference::System;
        let mut seen = Vec::new();
        for _ in 0..3 {
            preference = next_preference(preference);
            seen.push(preference);
        }
        assert_eq!(
            seen,
            [
                ThemePreference::Light,
                ThemePreference::Dark,
                ThemePreference::System
            ]
        );
    }

    fn luminance(rgb: u32) -> f64 {
        let channel = |shift: u32| {
            let c = f64::from((rgb >> shift) & 0xFF) / 255.0;
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }

    fn contrast(a: u32, b: u32) -> f64 {
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    fn text_pairs(p: &Palette) -> [(&'static str, u32, u32); 8] {
        [
            ("display", p.display_text, p.display_background),
            (
                "secondary on display",
                p.secondary_text,
                p.display_background,
            ),
            ("secondary on panel", p.secondary_text, p.panel),
            ("error on display", p.error_text, p.display_background),
            ("key", p.key_text, p.key_background),
            ("operator key", p.key_text, p.operator_background),
            ("accent key", p.accent_text, p.accent_background),
            ("window text on window", p.display_text, p.window),
        ]
    }

    #[test]
    fn text_meets_wcag_aa_contrast_in_both_themes() {
        for appearance in [Appearance::Light, Appearance::Dark] {
            for (name, foreground, background) in text_pairs(&palette(appearance)) {
                let ratio = contrast(foreground, background);
                assert!(
                    ratio >= 4.5,
                    "{appearance:?} {name}: contrast {ratio:.2} is below 4.5"
                );
            }
        }
    }
}
