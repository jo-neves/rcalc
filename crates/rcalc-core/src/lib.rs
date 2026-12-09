//! Calculator logic for rcalc: no UI or storage dependencies.

mod calculator;
mod error;
mod format;
mod paste;

pub use calculator::{Calculation, Calculator, Operator};
pub use error::{CalcError, PasteError};
