use std::fmt;

/// Why a calculation could not produce a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalcError {
    DivideByZero,
    InvalidInput,
    Overflow,
}

impl fmt::Display for CalcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::DivideByZero => "Can't divide by zero.",
            Self::InvalidInput => "Can't calculate that. Check the number and try again.",
            Self::Overflow => "That number is too large to show.",
        })
    }
}

impl std::error::Error for CalcError {}

/// Why clipboard text could not be read as a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasteError {
    NotANumber,
    TooLong,
}

impl fmt::Display for PasteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotANumber => "Can't paste that. Copy a plain number, like 1234.5.",
            Self::TooLong => "Can't paste that. Numbers can have up to 15 digits.",
        })
    }
}

impl std::error::Error for PasteError {}
