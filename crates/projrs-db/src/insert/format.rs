// Upstream: PROJ/src/iso19111/factory.cpp

//! SQL formatting helpers for insert statements.

use crate::DatabaseError;
use projrs_core::number_format;

/// Quotes a text as SQL `%q`: single quotes are doubled.
#[must_use]
pub fn quote_q(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if ch == '\'' {
            out.push('\'');
        }
        out.push(ch);
    }
    out
}

/// Quotes a text as SQL `%Q`: `NULL` for none, otherwise quoted text.
#[must_use]
pub fn quote_q_or_null(text: Option<&str>) -> String {
    match text {
        Some(text) => {
            let mut out = String::with_capacity(text.len() + 2);
            out.push('\'');
            out.push_str(&quote_q(text));
            out.push('\'');
            out
        }
        None => "NULL".to_owned(),
    }
}

/// Formats a floating-point value as upstream `toString(double, 15)` does.
#[must_use]
pub fn format_number(value: f64) -> String {
    number_format::format_number(value)
}

/// Formats an SQL statement like upstream `formatStatement`.
///
/// Supported formatters: `%%`, `%q`, `%Q`, `%s`, `%f`, `%d`, as upstream.
///
/// # Errors
/// Returns an error if the format is not supported or arguments do not match.
pub fn format_statement(fmt: &str, args: &[SqlArg<'_>]) -> Result<String, DatabaseError> {
    let mut out = String::new();
    let mut arg_index = 0usize;
    let mut chars = fmt.chars();
    while let Some(ch) = chars.next() {
        if ch != '%' {
            out.push(ch);
            continue;
        }
        let Some(next) = chars.next() else {
            return Err(DatabaseError::Invalid {
                reason: "format: unterminated formatter".to_owned(),
            });
        };
        if next == '%' {
            out.push('%');
            continue;
        }
        let arg = args.get(arg_index).ok_or_else(|| DatabaseError::Invalid {
            reason: "format: missing argument".to_owned(),
        })?;
        arg_index += 1;
        match next {
            'q' => match arg {
                SqlArg::Text(text) => out.push_str(&quote_q(text)),
                _ => {
                    return Err(DatabaseError::Invalid {
                        reason: "format: wrong argument type for %q".to_owned(),
                    });
                }
            },
            'Q' => match arg {
                SqlArg::OptionalText(text) => out.push_str(&quote_q_or_null(*text)),
                SqlArg::Text(text) => out.push_str(&quote_q_or_null(Some(text))),
                SqlArg::Null => out.push_str("NULL"),
                _ => {
                    return Err(DatabaseError::Invalid {
                        reason: "format: wrong argument type for %Q".to_owned(),
                    });
                }
            },
            's' => match arg {
                SqlArg::Text(text) => out.push_str(text),
                _ => {
                    return Err(DatabaseError::Invalid {
                        reason: "format: wrong argument type for %s".to_owned(),
                    });
                }
            },
            'f' => match arg {
                SqlArg::Float(value) => out.push_str(&format_number(*value)),
                SqlArg::Int(value) => out.push_str(&value.to_string()),
                _ => {
                    return Err(DatabaseError::Invalid {
                        reason: "format: wrong argument type for %f".to_owned(),
                    });
                }
            },
            'd' => match arg {
                SqlArg::Int(value) => out.push_str(&value.to_string()),
                _ => {
                    return Err(DatabaseError::Invalid {
                        reason: "format: wrong argument type for %d".to_owned(),
                    });
                }
            },
            _ => {
                return Err(DatabaseError::Invalid {
                    reason: "format: unsupported formatter".to_owned(),
                });
            }
        }
    }
    if arg_index != args.len() {
        return Err(DatabaseError::Invalid {
            reason: "format: too many arguments".to_owned(),
        });
    }
    Ok(out)
}

/// An argument for [`format_statement`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SqlArg<'a> {
    /// A text value.
    Text(&'a str),
    /// An optional text value (`%Q`).
    OptionalText(Option<&'a str>),
    /// A SQL NULL (`%Q`).
    Null,
    /// A floating-point value.
    Float(f64),
    /// An integer value.
    Int(i64),
}
