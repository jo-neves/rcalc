use crate::calc::error::PasteError;

/// Maximum digits accepted, matching what the keypad allows.
pub(crate) const MAX_DIGITS: usize = 15;

/// Parses clipboard text into a canonical number string (`-1234.56`).
///
/// Accepts `1234.56`, `1,234.56`, `1.234,56` and `3,14`. A lone comma followed by
/// exactly 3 digits (`1,234`) is read as a thousands separator, not a decimal.
pub(crate) fn parse_pasted(text: &str) -> Result<String, PasteError> {
    let trimmed = text.trim();
    let (negative, body) = match trimmed.strip_prefix('-') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, trimmed),
    };
    if !body.chars().any(|c| c.is_ascii_digit())
        || !body
            .chars()
            .all(|c| c.is_ascii_digit() || c == ',' || c == '.')
    {
        return Err(PasteError::NotANumber);
    }

    let (integer, fraction) = split_decimal(body)?;
    // Leading zeros carry no value, so they must not count towards the digit limit.
    let integer = integer.trim_start_matches('0');
    if integer.len() + fraction.len() > MAX_DIGITS {
        return Err(PasteError::TooLong);
    }
    let integer = if integer.is_empty() { "0" } else { integer };
    let is_zero = integer == "0" && fraction.chars().all(|c| c == '0');
    let mut out = String::with_capacity(body.len() + 2);
    if negative && !is_zero {
        out.push('-');
    }
    out.push_str(integer);
    if !fraction.is_empty() {
        out.push('.');
        out.push_str(&fraction);
    }
    Ok(out)
}

/// Splits `body` into digit-only integer and fraction parts, validating grouping.
fn split_decimal(body: &str) -> Result<(String, String), PasteError> {
    let last_dot = body.rfind('.');
    let last_comma = body.rfind(',');
    let dots = body.matches('.').count();
    let commas = body.matches(',').count();

    let (decimal_at, group): (Option<usize>, Option<char>) = match (last_dot, last_comma) {
        (None, None) => (None, None),
        // Both kinds: the one that comes last is the decimal mark, and only appears once.
        (Some(d), Some(c)) if d > c => (
            if dots == 1 {
                Some(d)
            } else {
                return Err(PasteError::NotANumber);
            },
            Some(','),
        ),
        (Some(_), Some(c)) => (
            if commas == 1 {
                Some(c)
            } else {
                return Err(PasteError::NotANumber);
            },
            Some('.'),
        ),
        (Some(d), None) if dots == 1 => (Some(d), None),
        (Some(_), None) => (None, Some('.')),
        (None, Some(c)) if commas == 1 && !is_thousands_group(&body[c + 1..], &body[..c]) => {
            (Some(c), None)
        }
        (None, Some(_)) => (None, Some(',')),
    };

    let (int_part, frac_part) = match decimal_at {
        Some(at) => (&body[..at], &body[at + 1..]),
        None => (body, ""),
    };
    if frac_part.contains(['.', ',']) {
        return Err(PasteError::NotANumber);
    }

    let integer = match group {
        Some(sep) => strip_grouping(int_part, sep)?,
        None => int_part.to_owned(),
    };
    Ok((integer, frac_part.to_owned()))
}

/// True when `after` is exactly 3 digits and `before` is 1-3 digits without a leading
/// zero (e.g. `1,234`). `0,500` is a decimal.
fn is_thousands_group(after: &str, before: &str) -> bool {
    after.len() == 3 && (1..=3).contains(&before.len()) && !before.starts_with('0')
}

/// Removes `sep` from `int_part`, requiring groups of 1-3 digits then 3 digits each.
fn strip_grouping(int_part: &str, sep: char) -> Result<String, PasteError> {
    let mut groups = int_part.split(sep);
    let first = groups.next().unwrap_or_default();
    let mut out = String::with_capacity(int_part.len());
    if first.is_empty() || first.len() > 3 {
        return Err(PasteError::NotANumber);
    }
    out.push_str(first);
    for group in groups {
        if group.len() != 3 {
            return Err(PasteError::NotANumber);
        }
        out.push_str(group);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::parse_pasted;
    use crate::calc::error::PasteError;

    #[test]
    fn accepts_supported_formats() {
        let cases = [
            ("1234.5", "1234.5"),
            ("  42  ", "42"),
            ("-7", "-7"),
            ("- 7", "-7"),
            ("1,234.56", "1234.56"),
            ("1.234,56", "1234.56"),
            ("3,14", "3.14"),
            ("1,234", "1234"),
            ("1,234,567", "1234567"),
            ("1.234.567", "1234567"),
            (".5", "0.5"),
            ("5.", "5"),
            ("007", "7"),
            ("-0", "0"),
            ("-0.0", "0.0"),
            ("0,5", "0.5"),
            ("0,500", "0.500"),
        ];
        for (input, expected) in cases {
            assert_eq!(
                parse_pasted(input).as_deref(),
                Ok(expected),
                "input {input:?}"
            );
        }
    }

    #[test]
    fn rejects_non_numbers() {
        let cases = [
            "",
            "   ",
            "abc",
            "12abc",
            "1e5",
            "+5",
            "--5",
            "-",
            ".",
            ",",
            "1.2.3,4",
            "1,2,3",
            "1,234.567,8",
            "12,34,567",
            "1 234",
            "$5",
            "5%",
        ];
        for input in cases {
            assert_eq!(
                parse_pasted(input),
                Err(PasteError::NotANumber),
                "input {input:?}"
            );
        }
    }

    #[test]
    fn rejects_over_fifteen_digits() {
        assert_eq!(parse_pasted("1234567890123456"), Err(PasteError::TooLong));
        assert_eq!(parse_pasted("12345678901234.56"), Err(PasteError::TooLong));
        assert_eq!(
            parse_pasted("123456789012345").as_deref(),
            Ok("123456789012345")
        );
    }

    #[test]
    fn leading_zeros_do_not_count_towards_the_limit() {
        assert_eq!(parse_pasted("0000000000000001").as_deref(), Ok("1"));
        assert_eq!(parse_pasted("00000000000000.5").as_deref(), Ok("0.5"));
    }
}
