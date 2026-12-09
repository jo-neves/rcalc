//! Calculator keys and their mapping from keyboard input. Free of GPUI types.

use crate::calc::{Calculation, Calculator, Operator};

/// Everything the keypad and keyboard can do to the calculator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Digit(u8),
    Decimal,
    Operator(Operator),
    Equals,
    Percent,
    Negate,
    Reciprocal,
    Square,
    SquareRoot,
    Clear,
    AllClear,
    Backspace,
}

/// Applies `key` to `calculator`. Returns the finished calculation for `Equals`.
pub fn apply(calculator: &mut Calculator, key: Key) -> Option<Calculation> {
    match key {
        Key::Digit(digit) => calculator.digit(digit),
        Key::Decimal => calculator.decimal(),
        Key::Operator(operator) => calculator.operator(operator),
        Key::Equals => return calculator.equals(),
        Key::Percent => calculator.percent(),
        Key::Negate => calculator.negate(),
        Key::Reciprocal => calculator.reciprocal(),
        Key::Square => calculator.square(),
        Key::SquareRoot => calculator.square_root(),
        Key::Clear => calculator.clear(),
        Key::AllClear => calculator.all_clear(),
        Key::Backspace => calculator.backspace(),
    }
    None
}

/// Maps a key press to a calculator key. `key` is the GPUI key name (`"enter"`,
/// `"backspace"`, ...) and `typed` is the character it produces, if any.
#[must_use]
pub fn from_keyboard(key: &str, typed: Option<&str>) -> Option<Key> {
    match key {
        "enter" => return Some(Key::Equals),
        "backspace" => return Some(Key::Backspace),
        "delete" => return Some(Key::Clear),
        "escape" => return Some(Key::AllClear),
        _ => {}
    }
    let mut chars = typed?.chars();
    let character = chars.next()?;
    if chars.next().is_some() {
        return None;
    }
    match character {
        '0'..='9' => Some(Key::Digit(u8::try_from(character.to_digit(10)?).ok()?)),
        '.' | ',' => Some(Key::Decimal),
        '+' => Some(Key::Operator(Operator::Add)),
        '-' | '−' => Some(Key::Operator(Operator::Subtract)),
        '*' | 'x' | '×' => Some(Key::Operator(Operator::Multiply)),
        '/' | '÷' => Some(Key::Operator(Operator::Divide)),
        '=' => Some(Key::Equals),
        '%' => Some(Key::Percent),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use crate::calc::{Calculator, Operator};

    use super::{Key, apply, from_keyboard};

    #[test]
    fn maps_typed_characters() {
        let cases = [
            ("7", Key::Digit(7)),
            (".", Key::Decimal),
            (",", Key::Decimal),
            ("+", Key::Operator(Operator::Add)),
            ("-", Key::Operator(Operator::Subtract)),
            ("*", Key::Operator(Operator::Multiply)),
            ("x", Key::Operator(Operator::Multiply)),
            ("/", Key::Operator(Operator::Divide)),
            ("=", Key::Equals),
            ("%", Key::Percent),
        ];
        for (typed, expected) in cases {
            assert_eq!(
                from_keyboard(typed, Some(typed)),
                Some(expected),
                "typed {typed:?}"
            );
        }
    }

    #[test]
    fn maps_named_keys() {
        let cases = [
            ("enter", Key::Equals),
            ("backspace", Key::Backspace),
            ("delete", Key::Clear),
            ("escape", Key::AllClear),
        ];
        for (name, expected) in cases {
            assert_eq!(from_keyboard(name, None), Some(expected), "key {name:?}");
        }
    }

    #[test]
    fn ignores_other_keys() {
        assert_eq!(from_keyboard("a", Some("a")), None);
        assert_eq!(from_keyboard("shift", None), None);
        assert_eq!(from_keyboard("tab", Some("\t")), None);
        assert_eq!(from_keyboard("1", Some("12")), None);
    }

    #[test]
    fn apply_runs_a_calculation_and_returns_it_on_equals() {
        let mut calculator = Calculator::new();
        let keys = [
            Key::Digit(1),
            Key::Digit(2),
            Key::Operator(Operator::Multiply),
            Key::Digit(3),
        ];
        for key in keys {
            assert_eq!(apply(&mut calculator, key), None);
        }
        let done = apply(&mut calculator, Key::Equals).unwrap();
        assert_eq!(
            (done.expression.as_str(), done.result.as_str()),
            ("12 × 3", "36")
        );
    }
}
