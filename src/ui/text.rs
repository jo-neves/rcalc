//! Small text helpers for the display. Free of GPUI types.

use std::borrow::Cow;

/// Keeps the last `max_chars` characters of `text`, starting with `…` when something was cut.
/// The newest input is at the end of a formula, so that is the part to keep.
#[must_use]
pub fn tail(text: &str, max_chars: usize) -> Cow<'_, str> {
    let count = text.chars().count();
    if count <= max_chars {
        return Cow::Borrowed(text);
    }
    if max_chars == 0 {
        return Cow::Borrowed("");
    }
    let skipped = count - (max_chars - 1);
    let start = text
        .char_indices()
        .nth(skipped)
        .map_or(text.len(), |(index, _)| index);
    Cow::Owned(format!("…{}", &text[start..]))
}

#[cfg(test)]
mod tests {
    use super::tail;

    #[test]
    fn short_text_is_unchanged() {
        assert_eq!(tail("2 + 3", 48), "2 + 3");
        assert_eq!(tail("12345", 5), "12345", "exactly at the limit");
        assert_eq!(tail("", 5), "");
    }

    #[test]
    fn long_text_keeps_the_end_with_a_leading_ellipsis() {
        assert_eq!(tail("123456", 5), "…3456");
        assert_eq!(tail("1 + 2 + 3 + 4", 6), "…3 + 4");
    }

    #[test]
    fn result_never_exceeds_the_limit_in_characters() {
        let formula = "√(16) × ÷ − ".repeat(10);
        for max in [1, 2, 7, 48] {
            assert_eq!(tail(&formula, max).chars().count(), max, "max {max}");
        }
    }

    #[test]
    fn zero_limit_gives_an_empty_string() {
        assert_eq!(tail("abc", 0), "");
    }
}
