/// Significant digits shown on the display.
const SIGNIFICANT_DIGITS: usize = 12;
/// Magnitudes outside `[SCI_MIN, SCI_MAX)` use scientific notation.
const SCI_MIN: f64 = 1e-6;
const SCI_MAX: f64 = 1e15;

/// Formats `value` for display: rounded to 12 significant digits, no trailing zeros.
///
/// Rounding hides binary noise such as `0.1 + 0.2` while keeping the stored `f64` intact.
pub(crate) fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    // Round-trip through scientific notation to get exactly 12 significant digits.
    let sci = format!("{value:.prec$e}", prec = SIGNIFICANT_DIGITS - 1);
    let Ok(rounded) = sci.parse::<f64>() else {
        return sci;
    };
    if rounded.abs() >= SCI_MIN && rounded.abs() < SCI_MAX {
        // `Display` for f64 never emits an exponent and prints the shortest round-trip form.
        return format!("{rounded}");
    }
    let Some((mantissa, exponent)) = sci.split_once('e') else {
        return sci;
    };
    let mantissa = if mantissa.contains('.') {
        mantissa.trim_end_matches('0').trim_end_matches('.')
    } else {
        mantissa
    };
    format!("{mantissa}e{exponent}")
}

#[cfg(test)]
mod tests {
    use super::format_number;

    #[test]
    fn formats_values() {
        let cases = [
            (0.0, "0"),
            (-0.0, "0"),
            (31.0, "31"),
            (-2.5, "-2.5"),
            (0.1 + 0.2, "0.3"),
            (1.0 / 3.0, "0.333333333333"),
            (2.0 / 3.0, "0.666666666667"),
            (123_456_789_012_345.0, "123456789012000"),
            (1e15, "1e15"),
            (1.5e-7, "1.5e-7"),
            (-1.5e20, "-1.5e20"),
        ];
        for (value, expected) in cases {
            assert_eq!(format_number(value), expected, "value {value:e}");
        }
    }
}
