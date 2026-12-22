//! Plain Rust values from row values.

use projrs_core::number_format::format_number_with;

use crate::row::Value;

/// A code as a row key: numbers are integers, the rest is text.
pub(crate) fn code_value(code: &str) -> Value {
    code.parse::<i64>()
        .map_or_else(|_| Value::text(code), Value::Integer)
}

/// The text of a value, or empty for null.
pub(crate) fn text(value: &Value) -> &str {
    match value {
        Value::Text(text) => text,
        Value::Integer(_) | Value::Real(_) | Value::Null => "",
    }
}

/// The text of a value, or `None` when null or empty.
pub(crate) fn opt_text(value: &Value) -> Option<String> {
    match value {
        Value::Text(text) if !text.is_empty() => Some(text.to_string()),
        _ => None,
    }
}

/// Any value as text, or `None` when null or empty.
///
/// Some columns, such as accuracies and epochs, hold numbers.
pub(crate) fn opt_string(value: &Value) -> Option<String> {
    match value {
        Value::Null => None,
        Value::Text(text) if text.is_empty() => None,
        Value::Text(text) => Some(text.to_string()),
        Value::Integer(number) => Some(number.to_string()),
        Value::Real(number) => Some(row_text(&Value::Real(*number))),
    }
}

/// A number from a value that may be text, an integer, or a real.
pub(crate) fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Real(number) => Some(*number),
        Value::Integer(number) => Some(*number as f64),
        Value::Text(text) if !text.is_empty() => text.parse::<f64>().ok(),
        _ => None,
    }
}

/// Whether a value holds a set flag.
pub(crate) fn is_set(value: &Value) -> bool {
    match value {
        Value::Integer(number) => *number != 0,
        Value::Real(number) => *number != 0.0,
        Value::Text(text) => text.as_ref() == "1",
        Value::Null => false,
    }
}

/// A real as upstream reads it: `SQLite` gives it as text with 15 digits, such
/// as `2624666.66666667` for `2624666.666666666`.
///
/// Only the factors of units are read with all digits.
pub(crate) fn as_sqlite_text(number: f64) -> f64 {
    format_number_with(number, 15).parse().unwrap_or(number)
}

/// Any value as text. Null is empty.
pub(crate) fn row_text(value: &Value) -> String {
    match value {
        Value::Text(text) => text.to_string(),
        Value::Integer(number) => number.to_string(),
        Value::Real(number) => {
            // SQLite renders an integral real with one decimal, such as
            // `2.0`. Texts like accuracies repeat that form.
            if number.fract() == 0.0 && number.abs() < 1e15 {
                format!("{number:.1}")
            } else {
                as_sqlite_text(*number).to_string()
            }
        }
        Value::Null => String::new(),
    }
}
