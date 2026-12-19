use crate::calc::error::{CalcError, PasteError};
use crate::calc::format::format_number;
use crate::calc::paste::{MAX_DIGITS, parse_pasted};

/// A binary operator. `×` and `÷` bind tighter than `+` and `−`; equal precedence
/// evaluates left to right.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl Operator {
    fn precedence(self) -> u8 {
        match self {
            Self::Add | Self::Subtract => 1,
            Self::Multiply | Self::Divide => 2,
        }
    }

    fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Subtract => "−",
            Self::Multiply => "×",
            Self::Divide => "÷",
        }
    }

    fn apply(self, lhs: f64, rhs: f64) -> Result<f64, CalcError> {
        let value = match self {
            Self::Add => lhs + rhs,
            Self::Subtract => lhs - rhs,
            Self::Multiply => lhs * rhs,
            Self::Divide if rhs == 0.0 => return Err(CalcError::DivideByZero),
            Self::Divide => lhs / rhs,
        };
        ensure_finite(value)
    }
}

/// One-operand functions applied to the current number.
#[derive(Debug, Clone, Copy)]
enum Unary {
    Reciprocal,
    Square,
    SquareRoot,
}

impl Unary {
    fn apply(self, x: f64) -> Result<f64, CalcError> {
        match self {
            Self::Reciprocal if x == 0.0 => Err(CalcError::DivideByZero),
            Self::Reciprocal => ensure_finite(1.0 / x),
            Self::Square => ensure_finite(x * x),
            Self::SquareRoot if x < 0.0 => Err(CalcError::InvalidInput),
            Self::SquareRoot => ensure_finite(x.sqrt()),
        }
    }

    fn wrap(self, operand: &str) -> String {
        match self {
            Self::Reciprocal => format!("1/({operand})"),
            Self::Square => format!("({operand})²"),
            Self::SquareRoot => format!("√({operand})"),
        }
    }
}

fn ensure_finite(value: f64) -> Result<f64, CalcError> {
    if value.is_nan() {
        return Err(CalcError::InvalidInput);
    }
    if value.is_infinite() {
        return Err(CalcError::Overflow);
    }
    Ok(value)
}

/// A finished calculation, ready to store in the history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Calculation {
    pub expression: String,
    pub result: String,
}

/// Operands and operators waiting for a right-hand side. While an operator is pending,
/// `values` and `operators` have the same length: each operator follows its value.
/// Precedence keeps the operators in `operators` ordered from loosest to tightest.
#[derive(Debug, Clone, Default)]
struct Pending {
    values: Vec<f64>,
    operators: Vec<Operator>,
}

impl Pending {
    /// Adds `operand` and `operator`, first finishing every waiting operator that binds at
    /// least as tightly as `operator`.
    fn push(&mut self, operand: f64, operator: Operator) -> Result<(), CalcError> {
        self.values.push(operand);
        while let Some(&top) = self.operators.last()
            && top.precedence() >= operator.precedence()
        {
            self.reduce_top()?;
        }
        self.operators.push(operator);
        Ok(())
    }

    /// Adds the final `operand` and evaluates everything left.
    fn finish(&mut self, operand: f64) -> Result<f64, CalcError> {
        self.values.push(operand);
        while !self.operators.is_empty() {
            self.reduce_top()?;
        }
        self.values.pop().ok_or(CalcError::InvalidInput)
    }

    fn reduce_top(&mut self) -> Result<(), CalcError> {
        let (Some(operator), Some(rhs), Some(lhs)) =
            (self.operators.pop(), self.values.pop(), self.values.pop())
        else {
            return Err(CalcError::InvalidInput);
        };
        self.values.push(operator.apply(lhs, rhs)?);
        Ok(())
    }
}

/// Simple-mode calculator state machine.
#[derive(Debug, Clone)]
pub struct Calculator {
    /// The number being typed, or the result last shown.
    entry: String,
    /// True while `entry` holds digits the user is typing.
    entering: bool,
    /// Full-precision value of `entry` when it is not being typed.
    result_value: f64,
    pending: Pending,
    /// `pending` as it was before the last operator press, so that operator can be replaced.
    pending_before_operator: Pending,
    /// The operand that was entered before the last operator press.
    operand_before_operator: f64,
    /// True right after an operator press, until a new operand is entered.
    awaiting_operand: bool,
    /// Formula of the last finished calculation, shown as `… =` until the next input.
    finished: Option<String>,
    /// Expression text up to and including the pending operator.
    expression: String,
    /// Length of `expression` before the pending operator, so it can be replaced.
    expression_before_operator: usize,
    /// Expression text for a current operand changed by a function, e.g. `√(16)`.
    wrapped_operand: Option<String>,
    error: Option<CalcError>,
}

impl Default for Calculator {
    fn default() -> Self {
        Self::new()
    }
}

impl Calculator {
    #[must_use]
    pub fn new() -> Self {
        Self {
            entry: "0".to_owned(),
            entering: true,
            result_value: 0.0,
            pending: Pending::default(),
            pending_before_operator: Pending::default(),
            operand_before_operator: 0.0,
            awaiting_operand: false,
            finished: None,
            expression: String::new(),
            expression_before_operator: 0,
            wrapped_operand: None,
            error: None,
        }
    }

    /// The live result of the whole formula, so `2+3` shows 5 while the 3 is still being
    /// typed. A trailing operator is ignored. With no operator pending it is the number
    /// as typed.
    ///
    /// # Errors
    ///
    /// The stored error after a failed calculation, or the error the formula would give
    /// now (e.g. typing `5÷0` on the way to `5÷0.5`). Only the first is shown to the user.
    pub fn result(&self) -> Result<String, CalcError> {
        if let Some(error) = self.error {
            return Err(error);
        }
        if self.pending.operators.is_empty() {
            return Ok(self.entry.clone());
        }
        self.live_value().map(format_number)
    }

    /// Text for the main display: [`Calculator::result`], or the typed number when the
    /// formula cannot be evaluated yet, so the preview never flashes an error.
    #[must_use]
    pub fn display(&self) -> String {
        self.result().unwrap_or_else(|_| self.entry.clone())
    }

    /// Everything typed so far, including the number being typed, e.g. `12 + 3.5 ×`.
    /// After `=` it is the finished formula, e.g. `2 + 3 =`. Empty otherwise.
    #[must_use]
    pub fn formula(&self) -> String {
        if self.pending.operators.is_empty() {
            return self
                .finished
                .as_ref()
                .map_or_else(String::new, |formula| format!("{formula} ="));
        }
        let mut formula = self.expression.clone();
        if !self.awaiting_operand {
            formula.push_str(&self.operand_text());
        }
        formula.trim_end().to_owned()
    }

    /// The error to show, if the last action failed. Cleared by `clear` or `all_clear`.
    #[must_use]
    pub fn error(&self) -> Option<CalcError> {
        self.error
    }

    /// Types a digit (0-9). Ignored past 15 digits or for values above 9.
    pub fn digit(&mut self, digit: u8) {
        if self.error.is_some() || digit > 9 {
            return;
        }
        self.begin_entry("");
        if self.entry == "0" {
            self.entry.clear();
        }
        if self.digit_count() >= MAX_DIGITS {
            return;
        }
        self.entry.push(char::from(b'0' + digit));
    }

    /// Types a decimal point. Ignored if the number already has one.
    pub fn decimal(&mut self) {
        if self.error.is_some() {
            return;
        }
        self.begin_entry("0");
        if !self.entry.contains('.') {
            self.entry.push('.');
        }
    }

    /// Removes the last typed character. Ignored on results.
    pub fn backspace(&mut self) {
        if self.error.is_some() || !self.entering {
            return;
        }
        self.entry.pop();
        if self.entry.is_empty() || self.entry == "-" {
            "0".clone_into(&mut self.entry);
        }
    }

    /// Flips the sign of the current number.
    pub fn negate(&mut self) {
        if self.error.is_some() {
            return;
        }
        if self.entering {
            if self.entry_value() == 0.0 {
                return;
            }
            if self.entry.starts_with('-') {
                self.entry.remove(0);
            } else {
                self.entry.insert(0, '-');
            }
            return;
        }
        let operand = self.operand_text();
        self.set_result(-self.result_value);
        if self.wrapped_operand.is_some() {
            self.wrapped_operand = Some(format!("-({operand})"));
        }
    }

    /// Replaces the current number with its reciprocal.
    pub fn reciprocal(&mut self) {
        self.apply_unary(Unary::Reciprocal);
    }

    /// Replaces the current number with its square.
    pub fn square(&mut self) {
        self.apply_unary(Unary::Square);
    }

    /// Replaces the current number with its square root.
    pub fn square_root(&mut self) {
        self.apply_unary(Unary::SquareRoot);
    }

    /// Turns the current number into a percentage.
    ///
    /// After `+` or `−` it is a percentage of the number before that operator
    /// (`200 + 10 %` → 20). Otherwise it divides by 100.
    pub fn percent(&mut self) {
        if self.error.is_some() {
            return;
        }
        let operand = self.operand_text();
        let current = self.current_value();
        let value = match (self.pending.operators.last(), self.pending.values.last()) {
            (Some(Operator::Add | Operator::Subtract), Some(&base)) => base * current / 100.0,
            _ => current / 100.0,
        };
        match ensure_finite(value) {
            Ok(value) => {
                self.set_result(value);
                self.wrapped_operand = Some(format!("{operand}%"));
            }
            Err(error) => self.fail(error),
        }
    }

    /// Adds `operator` to the calculation. Anything that binds at least as tightly is
    /// finished first, so `2 + 3 ×` waits and `2 × 3 +` shows 6. Pressed twice in a row,
    /// the second operator replaces the first.
    pub fn operator(&mut self, operator: Operator) {
        if self.error.is_some() {
            return;
        }
        let operand = if self.awaiting_operand {
            self.pending = self.pending_before_operator.clone();
            self.expression.truncate(self.expression_before_operator);
            self.operand_before_operator
        } else {
            let text = self.operand_text();
            self.expression.push_str(&text);
            self.current_value()
        };
        self.pending_before_operator = self.pending.clone();
        self.operand_before_operator = operand;
        if let Err(error) = self.pending.push(operand, operator) {
            self.fail(error);
            return;
        }
        // The newest value is the operand just added, or the result of finishing tighter
        // operators with it.
        let shown = self.pending.values.last().copied().unwrap_or(operand);
        self.set_result(shown);
        self.push_operator_text(operator);
    }

    /// Finishes the calculation. Returns it for the history, or `None` if
    /// nothing was pending or it failed (see [`Calculator::error`]).
    pub fn equals(&mut self) -> Option<Calculation> {
        if self.error.is_some() || self.pending.operators.is_empty() {
            return None;
        }
        let operand = self.operand_text();
        let result = match self.pending.finish(self.current_value()) {
            Ok(value) => value,
            Err(error) => {
                self.fail(error);
                return None;
            }
        };
        let mut expression = std::mem::take(&mut self.expression);
        expression.push_str(&operand);
        self.pending = Pending::default();
        self.set_result(result);
        self.finished = Some(expression.clone());
        Some(Calculation {
            expression,
            result: self.entry.clone(),
        })
    }

    /// Clears the current entry and any error, keeping the pending operation.
    pub fn clear(&mut self) {
        self.error = None;
        self.finished = None;
        "0".clone_into(&mut self.entry);
        self.entering = true;
        self.awaiting_operand = false;
        self.wrapped_operand = None;
    }

    /// Clears everything.
    pub fn all_clear(&mut self) {
        *self = Self::new();
    }

    /// Replaces the current number with a number from the clipboard.
    ///
    /// # Errors
    /// Returns [`PasteError`] if `text` is not a number of at most 15 digits.
    /// The calculator is left unchanged.
    ///
    /// A valid paste also dismisses a shown error: the calculator was already reset
    /// when the error happened, so the pasted number starts a fresh entry.
    pub fn paste(&mut self, text: &str) -> Result<(), PasteError> {
        let number = parse_pasted(text)?;
        self.error = None;
        self.finished = None;
        self.entry = number;
        self.entering = true;
        self.awaiting_operand = false;
        self.wrapped_operand = None;
        Ok(())
    }

    /// Loads a result shown on the display (e.g. from the history) as the
    /// current value. Unlike [`Calculator::paste`] it accepts scientific notation.
    ///
    /// # Errors
    /// Returns [`CalcError::InvalidInput`] if `text` is not a finite number.
    /// The calculator is left unchanged. A valid recall also dismisses a shown error.
    pub fn recall(&mut self, text: &str) -> Result<(), CalcError> {
        let value = text
            .trim()
            .parse::<f64>()
            .map_err(|_| CalcError::InvalidInput)?;
        let value = ensure_finite(value)?;
        self.error = None;
        self.set_result(value);
        self.wrapped_operand = None;
        Ok(())
    }

    /// Starts a fresh number if the display holds a result or operator was just pressed.
    fn begin_entry(&mut self, initial: &str) {
        if self.entering {
            return;
        }
        initial.clone_into(&mut self.entry);
        self.entering = true;
        self.awaiting_operand = false;
        self.finished = None;
        self.wrapped_operand = None;
    }

    fn digit_count(&self) -> usize {
        self.entry.chars().filter(char::is_ascii_digit).count()
    }

    fn entry_value(&self) -> f64 {
        self.entry.parse().unwrap_or(0.0)
    }

    /// Full-precision value of the current number.
    fn current_value(&self) -> f64 {
        if self.entering {
            self.entry_value()
        } else {
            self.result_value
        }
    }

    /// Expression text for the current number.
    fn operand_text(&self) -> String {
        self.wrapped_operand
            .clone()
            .unwrap_or_else(|| self.entry.clone())
    }

    fn push_operator_text(&mut self, operator: Operator) {
        self.expression_before_operator = self.expression.len();
        self.expression.push(' ');
        self.expression.push_str(operator.symbol());
        self.expression.push(' ');
        self.wrapped_operand = None;
        self.entering = false;
        self.awaiting_operand = true;
    }

    /// Shows `value` as a result. Any operand it replaces counts as entered.
    fn set_result(&mut self, value: f64) {
        self.result_value = value;
        self.entry = format_number(value);
        self.entering = false;
        self.awaiting_operand = false;
        self.finished = None;
    }

    /// Value of the formula so far, ignoring a trailing operator.
    fn live_value(&self) -> Result<f64, CalcError> {
        if self.awaiting_operand {
            return self
                .pending_before_operator
                .clone()
                .finish(self.operand_before_operator);
        }
        self.pending.clone().finish(self.current_value())
    }

    fn apply_unary(&mut self, function: Unary) {
        if self.error.is_some() {
            return;
        }
        let operand = self.operand_text();
        match function.apply(self.current_value()) {
            Ok(value) => {
                self.set_result(value);
                self.wrapped_operand = Some(function.wrap(&operand));
            }
            Err(error) => self.fail(error),
        }
    }

    fn fail(&mut self, error: CalcError) {
        self.all_clear();
        self.error = Some(error);
    }
}

#[cfg(test)]
mod tests {
    use super::{Calculation, Calculator, Operator};
    use crate::calc::error::{CalcError, PasteError};

    type UnaryKey = fn(&mut Calculator);

    /// Types a number using digit and decimal presses.
    fn type_number(calc: &mut Calculator, text: &str) {
        for c in text.chars() {
            match c {
                '.' => calc.decimal(),
                '-' => calc.negate(),
                _ => calc.digit(u8::try_from(c.to_digit(10).unwrap()).unwrap()),
            }
        }
    }

    fn binary(calc: &mut Calculator, lhs: &str, op: Operator, rhs: &str) -> Option<Calculation> {
        type_number(calc, lhs);
        calc.operator(op);
        type_number(calc, rhs);
        calc.equals()
    }

    fn calculation(expression: &str, result: &str) -> Calculation {
        Calculation {
            expression: expression.to_owned(),
            result: result.to_owned(),
        }
    }

    #[test]
    fn starts_at_zero() {
        let calc = Calculator::new();
        assert_eq!(calc.display(), "0");
        assert_eq!(calc.formula(), "");
        assert_eq!(calc.error(), None);
    }

    #[test]
    fn typing_builds_numbers() {
        let mut calc = Calculator::new();
        type_number(&mut calc, "007.50");
        assert_eq!(calc.display(), "7.50");
        calc.decimal();
        assert_eq!(calc.display(), "7.50", "second decimal point is ignored");
    }

    #[test]
    fn leading_decimal_gets_a_zero() {
        let mut calc = Calculator::new();
        calc.decimal();
        calc.digit(5);
        assert_eq!(calc.display(), "0.5");
    }

    #[test]
    fn typing_stops_at_fifteen_digits() {
        let mut calc = Calculator::new();
        type_number(&mut calc, "12345678901234567890");
        assert_eq!(calc.display(), "123456789012345");
    }

    #[test]
    fn binary_operations() {
        let cases = [
            ("12", Operator::Add, "3.5", "15.5"),
            ("12", Operator::Subtract, "20", "-8"),
            ("6", Operator::Multiply, "7", "42"),
            ("1", Operator::Divide, "4", "0.25"),
            ("0.1", Operator::Add, "0.2", "0.3"),
        ];
        for (lhs, op, rhs, expected) in cases {
            let mut calc = Calculator::new();
            let done = binary(&mut calc, lhs, op, rhs);
            assert_eq!(
                done.map(|c| c.result),
                Some(expected.to_owned()),
                "{lhs} {op:?} {rhs}"
            );
            assert_eq!(calc.display(), expected);
        }
    }

    #[test]
    fn equals_reports_the_expression() {
        let mut calc = Calculator::new();
        assert_eq!(
            binary(&mut calc, "12", Operator::Multiply, "3.5"),
            Some(calculation("12 × 3.5", "42"))
        );
        assert_eq!(calc.formula(), "12 × 3.5 =");
    }

    /// Types a calculation such as `2+3*4` (`+ - * /`), without pressing `=`.
    fn type_expression(calc: &mut Calculator, text: &str) {
        let mut number = String::new();
        for c in text.chars() {
            let operator = match c {
                '+' => Operator::Add,
                '-' => Operator::Subtract,
                '*' => Operator::Multiply,
                '/' => Operator::Divide,
                _ => {
                    number.push(c);
                    continue;
                }
            };
            type_number(calc, &number);
            number.clear();
            calc.operator(operator);
        }
        type_number(calc, &number);
    }

    fn evaluate(text: &str) -> Option<Calculation> {
        let mut calc = Calculator::new();
        type_expression(&mut calc, text);
        calc.equals()
    }

    #[test]
    fn multiplication_and_division_come_before_addition_and_subtraction() {
        let cases = [
            ("2+3*4", "14"),
            ("2*3+4", "10"),
            ("2+3*4+5", "19"),
            ("10-6/2", "7"),
            ("10-2*3-1", "3"),
            ("2*3*4", "24"),
            ("8/4/2", "1"),
            ("8-4-2", "2"),
            ("8-4+2", "6"),
            ("1+2*3+4*5", "27"),
            ("2*3+4*5", "26"),
            ("100/10*5", "50"),
            ("6+3/3-1", "6"),
        ];
        for (input, expected) in cases {
            assert_eq!(
                evaluate(input).map(|c| c.result),
                Some(expected.to_owned()),
                "{input}"
            );
        }
    }

    #[test]
    fn the_history_expression_keeps_what_was_typed() {
        assert_eq!(evaluate("2+3*4"), Some(calculation("2 + 3 × 4", "14")));
    }

    #[test]
    fn display_shows_the_live_result_while_typing() {
        let cases = [
            ("12", "12"),
            ("2+3", "5"),
            ("2+3.", "5"),
            ("2+34", "36"),
            ("2+3*4", "14"),
            ("2*3+4", "10"),
            ("10-6/2", "7"),
            // A trailing operator is ignored.
            ("2+", "2"),
            ("2+3+", "5"),
            ("2+3*", "5"),
            ("2*3+", "6"),
            ("2+3*4+", "14"),
        ];
        for (input, expected) in cases {
            let mut calc = Calculator::new();
            type_expression(&mut calc, input);
            assert_eq!(calc.display(), expected, "{input}");
        }
    }

    #[test]
    fn live_result_follows_edits_and_paste() {
        let mut calc = Calculator::new();
        type_expression(&mut calc, "2+34");
        assert_eq!(calc.display(), "36");
        calc.backspace();
        assert_eq!(calc.display(), "5");
        calc.paste("1,000").unwrap();
        assert_eq!(calc.display(), "1002");
        calc.negate();
        assert_eq!(calc.display(), "-998");
        calc.clear();
        assert_eq!(calc.display(), "2");
    }

    #[test]
    fn live_result_includes_functions_and_percent() {
        let mut calc = Calculator::new();
        type_expression(&mut calc, "9+16");
        calc.square_root();
        assert_eq!(calc.display(), "13");

        let mut calc = Calculator::new();
        type_expression(&mut calc, "200+10");
        calc.percent();
        assert_eq!(calc.display(), "220");
    }

    #[test]
    fn the_preview_never_shows_an_error() {
        let mut calc = Calculator::new();
        type_expression(&mut calc, "5/0");
        assert_eq!(calc.error(), None);
        assert_eq!(calc.display(), "0", "falls back to the typed number");
        type_expression(&mut calc, ".5");
        assert_eq!(calc.display(), "10", "5 ÷ 0.5 once the typing catches up");
        assert_eq!(calc.error(), None);
    }

    #[test]
    fn result_reports_why_the_preview_fell_back() {
        let mut calc = Calculator::new();
        type_expression(&mut calc, "2+3");
        assert_eq!(calc.result(), Ok("5".to_owned()));

        let mut calc = Calculator::new();
        type_expression(&mut calc, "5/0");
        assert_eq!(calc.result(), Err(CalcError::DivideByZero));
        assert_eq!(calc.error(), None, "the preview is not a stored error");
        assert_eq!(calc.display(), "0");

        assert_eq!(calc.equals(), None);
        assert_eq!(calc.result(), Err(CalcError::DivideByZero));
    }

    #[test]
    fn formula_includes_the_number_being_typed() {
        let cases = [
            ("2+3", "2 + 3"),
            ("2+3.", "2 + 3."),
            ("2+3+", "2 + 3 +"),
            ("2+3*4", "2 + 3 × 4"),
            ("12+", "12 +"),
            ("12", ""),
        ];
        for (input, expected) in cases {
            let mut calc = Calculator::new();
            type_expression(&mut calc, input);
            assert_eq!(calc.formula(), expected, "{input}");
        }
    }

    #[test]
    fn formula_shows_functions_and_follows_replaced_operators() {
        let mut calc = Calculator::new();
        type_expression(&mut calc, "9+16");
        calc.square_root();
        assert_eq!(calc.formula(), "9 + √(16)");

        let mut calc = Calculator::new();
        type_expression(&mut calc, "8+");
        calc.operator(Operator::Divide);
        assert_eq!(calc.formula(), "8 ÷");
    }

    #[test]
    fn the_finished_formula_stays_until_the_next_input() {
        let mut calc = Calculator::new();
        type_expression(&mut calc, "2+3");
        calc.equals();
        assert_eq!(calc.formula(), "2 + 3 =");
        assert_eq!(calc.display(), "5");

        // An operator continues from the result.
        let mut continued = calc.clone();
        continued.operator(Operator::Multiply);
        assert_eq!(continued.formula(), "5 ×");

        // A digit starts a new calculation.
        let mut fresh = calc.clone();
        fresh.digit(7);
        assert_eq!(fresh.formula(), "");
        assert_eq!(fresh.display(), "7");

        // Clearing, pasting and recalling drop it too.
        let mut cleared = calc.clone();
        cleared.clear();
        assert_eq!(cleared.formula(), "");
        let mut pasted = calc.clone();
        pasted.paste("9").unwrap();
        assert_eq!(pasted.formula(), "");
        let mut recalled = calc.clone();
        recalled.recall("4").unwrap();
        assert_eq!(recalled.formula(), "");
        calc.all_clear();
        assert_eq!(calc.formula(), "");
    }

    #[test]
    fn a_failed_calculation_leaves_no_formula() {
        let mut calc = Calculator::new();
        type_expression(&mut calc, "5/0");
        assert_eq!(calc.equals(), None);
        assert_eq!(calc.error(), Some(CalcError::DivideByZero));
        assert_eq!(calc.formula(), "");
    }

    #[test]
    fn replacing_an_operator_respects_precedence() {
        // 2 + 3 × → 2 + 3 − 4: the replaced × never took part.
        let mut calc = Calculator::new();
        type_expression(&mut calc, "2+3*");
        calc.operator(Operator::Subtract);
        type_number(&mut calc, "4");
        assert_eq!(calc.equals(), Some(calculation("2 + 3 − 4", "1")));

        // 2 + 3 × 4 + → 2 + 3 × 4 × 5 = 62: the earlier finish of 3 × 4 must not be baked in.
        let mut calc = Calculator::new();
        type_expression(&mut calc, "2+3*4+");
        calc.operator(Operator::Multiply);
        type_number(&mut calc, "5");
        assert_eq!(calc.equals(), Some(calculation("2 + 3 × 4 × 5", "62")));

        // 2 × 3 + → 2 × 3 × 4.
        let mut calc = Calculator::new();
        type_expression(&mut calc, "2*3+");
        calc.operator(Operator::Multiply);
        type_number(&mut calc, "4");
        assert_eq!(calc.equals(), Some(calculation("2 × 3 × 4", "24")));
    }

    #[test]
    fn an_operator_after_a_function_keeps_the_function_result() {
        let mut calc = Calculator::new();
        type_expression(&mut calc, "9+16");
        calc.square_root();
        calc.operator(Operator::Multiply);
        type_number(&mut calc, "2");
        assert_eq!(calc.equals(), Some(calculation("9 + √(16) × 2", "17")));
    }

    #[test]
    fn an_operator_after_percent_keeps_the_percentage() {
        let mut calc = Calculator::new();
        type_expression(&mut calc, "200+10");
        calc.percent();
        calc.operator(Operator::Add);
        type_number(&mut calc, "1");
        assert_eq!(calc.equals(), Some(calculation("200 + 10% + 1", "221")));
    }

    #[test]
    fn percent_after_a_tighter_operator_divides_by_hundred() {
        let mut calc = Calculator::new();
        type_expression(&mut calc, "100+200*10");
        calc.percent();
        assert_eq!(calc.equals().map(|c| c.result), Some("120".to_owned()));
    }

    #[test]
    fn errors_surface_as_soon_as_the_operator_that_triggers_them_is_pressed() {
        let mut calc = Calculator::new();
        type_expression(&mut calc, "5+6/0+");
        assert_eq!(calc.error(), Some(CalcError::DivideByZero));
    }

    #[test]
    fn pressing_another_operator_replaces_the_pending_one() {
        let mut calc = Calculator::new();
        type_number(&mut calc, "8");
        calc.operator(Operator::Add);
        calc.operator(Operator::Divide);
        assert_eq!(calc.formula(), "8 ÷");
        type_number(&mut calc, "2");
        assert_eq!(calc.equals(), Some(calculation("8 ÷ 2", "4")));
    }

    #[test]
    fn equals_without_second_operand_reuses_the_display() {
        let mut calc = Calculator::new();
        type_number(&mut calc, "5");
        calc.operator(Operator::Add);
        assert_eq!(calc.equals(), Some(calculation("5 + 5", "10")));
    }

    #[test]
    fn equals_with_nothing_pending_does_nothing() {
        let mut calc = Calculator::new();
        type_number(&mut calc, "5");
        assert_eq!(calc.equals(), None);
        assert_eq!(calc.display(), "5");
    }

    #[test]
    fn result_can_start_the_next_calculation() {
        let mut calc = Calculator::new();
        binary(&mut calc, "2", Operator::Add, "3");
        calc.operator(Operator::Multiply);
        type_number(&mut calc, "4");
        assert_eq!(calc.equals(), Some(calculation("5 × 4", "20")));
    }

    #[test]
    fn typing_after_a_result_starts_a_new_number() {
        let mut calc = Calculator::new();
        binary(&mut calc, "2", Operator::Add, "3");
        type_number(&mut calc, "9");
        assert_eq!(calc.display(), "9");
    }

    #[test]
    fn full_precision_is_kept_between_operations() {
        let mut calc = Calculator::new();
        binary(&mut calc, "1", Operator::Divide, "3");
        calc.operator(Operator::Multiply);
        type_number(&mut calc, "3");
        assert_eq!(calc.equals().map(|c| c.result), Some("1".to_owned()));
    }

    #[test]
    fn divide_by_zero_is_an_error_until_cleared() {
        let mut calc = Calculator::new();
        assert_eq!(binary(&mut calc, "5", Operator::Divide, "0"), None);
        assert_eq!(calc.error(), Some(CalcError::DivideByZero));
        calc.digit(7);
        assert_eq!(
            calc.display(),
            "0",
            "input is ignored while an error is shown"
        );
        calc.clear();
        assert_eq!(calc.error(), None);
        type_number(&mut calc, "7");
        assert_eq!(calc.display(), "7");
    }

    #[test]
    fn paste_and_recall_dismiss_an_error() {
        let mut calc = Calculator::new();
        binary(&mut calc, "1", Operator::Divide, "0");
        assert_eq!(calc.error(), Some(CalcError::DivideByZero));
        assert_eq!(calc.paste("12"), Ok(()));
        assert_eq!(calc.display(), "12");
        assert_eq!(calc.error(), None);

        calc.all_clear();
        binary(&mut calc, "1", Operator::Divide, "0");
        assert_eq!(calc.recall("3.5"), Ok(()));
        assert_eq!(calc.display(), "3.5");
        assert_eq!(calc.error(), None);
    }

    #[test]
    fn overflow_is_an_error() {
        let mut calc = Calculator::new();
        type_number(&mut calc, "999999999999999");
        for _ in 0..30 {
            calc.square();
            if calc.error().is_some() {
                break;
            }
        }
        assert_eq!(calc.error(), Some(CalcError::Overflow));
    }

    #[test]
    fn unary_functions() {
        let cases: [(&str, UnaryKey, &str); 5] = [
            ("4", Calculator::reciprocal, "0.25"),
            ("1.5", Calculator::square, "2.25"),
            ("16", Calculator::square_root, "4"),
            ("2", Calculator::square_root, "1.41421356237"),
            ("5", Calculator::negate, "-5"),
        ];
        for (input, function, expected) in cases {
            let mut calc = Calculator::new();
            type_number(&mut calc, input);
            function(&mut calc);
            assert_eq!(calc.display(), expected, "input {input}");
        }
    }

    #[test]
    fn unary_domain_errors() {
        let mut calc = Calculator::new();
        calc.reciprocal();
        assert_eq!(calc.error(), Some(CalcError::DivideByZero));

        let mut calc = Calculator::new();
        type_number(&mut calc, "4");
        calc.negate();
        calc.square_root();
        assert_eq!(calc.error(), Some(CalcError::InvalidInput));
    }

    #[test]
    fn unary_functions_appear_in_the_expression() {
        let mut calc = Calculator::new();
        type_number(&mut calc, "9");
        calc.operator(Operator::Add);
        type_number(&mut calc, "16");
        calc.square_root();
        assert_eq!(calc.equals(), Some(calculation("9 + √(16)", "13")));
    }

    #[test]
    fn negate_toggles_while_typing_and_ignores_zero() {
        let mut calc = Calculator::new();
        calc.negate();
        assert_eq!(calc.display(), "0");
        type_number(&mut calc, "5");
        calc.negate();
        assert_eq!(calc.display(), "-5");
        calc.digit(2);
        assert_eq!(calc.display(), "-52");
        calc.negate();
        assert_eq!(calc.display(), "52");
    }

    #[test]
    fn percent_depends_on_the_pending_operator() {
        let cases = [
            ("200", Operator::Add, "10", "220"),
            ("200", Operator::Subtract, "10", "180"),
            ("200", Operator::Multiply, "10", "20"),
            ("200", Operator::Divide, "50", "400"),
        ];
        for (lhs, op, rhs, expected) in cases {
            let mut calc = Calculator::new();
            type_number(&mut calc, lhs);
            calc.operator(op);
            type_number(&mut calc, rhs);
            calc.percent();
            assert_eq!(
                calc.equals().map(|c| c.result),
                Some(expected.to_owned()),
                "{lhs} {op:?} {rhs}%"
            );
        }
    }

    #[test]
    fn percent_without_operator_divides_by_hundred() {
        let mut calc = Calculator::new();
        type_number(&mut calc, "50");
        calc.percent();
        assert_eq!(calc.display(), "0.5");
    }

    #[test]
    fn backspace_removes_typed_characters() {
        let mut calc = Calculator::new();
        type_number(&mut calc, "123");
        calc.backspace();
        assert_eq!(calc.display(), "12");
        calc.backspace();
        calc.backspace();
        assert_eq!(calc.display(), "0");
        calc.backspace();
        assert_eq!(calc.display(), "0");
    }

    #[test]
    fn backspace_on_a_lone_negative_digit_resets_to_zero() {
        let mut calc = Calculator::new();
        type_number(&mut calc, "5");
        calc.negate();
        calc.backspace();
        assert_eq!(calc.display(), "0");
    }

    #[test]
    fn backspace_ignores_results() {
        let mut calc = Calculator::new();
        binary(&mut calc, "12", Operator::Add, "30");
        calc.backspace();
        assert_eq!(calc.display(), "42");
    }

    #[test]
    fn clear_keeps_the_pending_operation() {
        let mut calc = Calculator::new();
        type_number(&mut calc, "8");
        calc.operator(Operator::Add);
        type_number(&mut calc, "99");
        calc.clear();
        assert_eq!(calc.display(), "8", "8 + 0 while the entry is cleared");
        type_number(&mut calc, "2");
        assert_eq!(calc.equals(), Some(calculation("8 + 2", "10")));
    }

    #[test]
    fn all_clear_resets_everything() {
        let mut calc = Calculator::new();
        type_number(&mut calc, "8");
        calc.operator(Operator::Add);
        calc.all_clear();
        assert_eq!(calc.display(), "0");
        assert_eq!(calc.formula(), "");
        assert_eq!(calc.equals(), None);
    }

    #[test]
    fn paste_sets_the_current_number() {
        let mut calc = Calculator::new();
        calc.paste(" 1,234.5 ").unwrap();
        assert_eq!(calc.display(), "1234.5");
        calc.operator(Operator::Add);
        calc.paste("0,5").unwrap();
        assert_eq!(calc.equals(), Some(calculation("1234.5 + 0.5", "1235")));
    }

    #[test]
    fn rejected_paste_leaves_the_calculator_unchanged() {
        let mut calc = Calculator::new();
        type_number(&mut calc, "42");
        assert_eq!(calc.paste("hello"), Err(PasteError::NotANumber));
        assert_eq!(calc.display(), "42");
    }

    #[test]
    fn recall_loads_a_result_including_scientific_notation() {
        let mut calc = Calculator::new();
        calc.recall("1.5e20").unwrap();
        assert_eq!(calc.display(), "1.5e20");
        calc.operator(Operator::Divide);
        type_number(&mut calc, "3");
        assert_eq!(calc.equals().map(|c| c.result), Some("5e19".to_owned()));
    }

    #[test]
    fn recall_rejects_text_and_leaves_the_calculator_unchanged() {
        let mut calc = Calculator::new();
        type_number(&mut calc, "42");
        assert_eq!(calc.recall("abc"), Err(CalcError::InvalidInput));
        assert_eq!(calc.recall("inf"), Err(CalcError::Overflow));
        assert_eq!(calc.display(), "42");
    }
}
