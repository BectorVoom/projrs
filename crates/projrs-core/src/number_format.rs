// Upstream: PROJ/src/iso19111/internal.cpp

//! The text form of numbers in WKT, PROJJSON, and PROJ strings.

/// Writes a number with 15 significant digits.
///
/// If that gives a long run of nines, such as `0.29999999999999`, 14 digits are
/// used instead.
#[must_use]
pub fn format_number(value: f64) -> String {
    let text = format_number_with(value, 15);
    if text.contains("9999999999") {
        format_number_with(value, 14)
    } else {
        text
    }
}

/// Writes a number with at most `digits` significant digits, as `%.{digits}g`
/// does in `SQLite`.
///
/// This differs from C in two cases: an exact half is rounded up, and negative
/// zero has no sign. `SQLite` calculates very large and very small numbers less
/// exactly, so that the 15th digit can differ there, such as above 1e50.
#[must_use]
pub fn format_number_with(value: f64, digits: usize) -> String {
    if value.is_nan() {
        return "NaN".to_owned();
    }
    let sign = if value < 0.0 { "-" } else { "" };
    if value.is_infinite() {
        return format!("{sign}Inf");
    }
    if value == 0.0 {
        return "0".to_owned();
    }
    let digits = digits.max(1);
    let (figures, exponent) = round_half_up(value.abs(), digits);
    let figures = figures.trim_end_matches('0');
    // `digits` is small, so this conversion never fails.
    let is_short = i32::try_from(digits).is_ok_and(|digits| (-4..digits).contains(&exponent));
    let Ok(position) = usize::try_from(exponent + 1) else {
        if is_short {
            let zeros = "0".repeat(exponent.unsigned_abs() as usize - 1);
            return format!("{sign}0.{zeros}{figures}");
        }
        return with_exponent(sign, figures, exponent);
    };
    if !is_short {
        return with_exponent(sign, figures, exponent);
    }
    if figures.len() <= position {
        format!("{sign}{figures:0<position$}")
    } else {
        let (integer, fraction) = figures.split_at(position);
        let integer = if integer.is_empty() { "0" } else { integer };
        format!("{sign}{integer}.{fraction}")
    }
}

fn with_exponent(sign: &str, figures: &str, exponent: i32) -> String {
    let (first, rest) = figures.split_at(1);
    let point = if rest.is_empty() { "" } else { "." };
    let exponent_sign = if exponent < 0 { '-' } else { '+' };
    let exponent = exponent.unsigned_abs();
    format!("{sign}{first}{point}{rest}e{exponent_sign}{exponent:02}")
}

/// The first `digits` figures of a positive number, and its decimal exponent.
fn round_half_up(value: f64, digits: usize) -> (String, i32) {
    // The exact decimal value of an `f64` never has more digits than this.
    const ALL_DIGITS: usize = 767;
    // Rust rounds an exact half to even. An exact half has one more digit than
    // requested, and this digit is 5, so other numbers need no special care.
    let one_more = format!("{value:.digits$e}");
    let last = one_more.split('e').next().unwrap_or_default();
    if last.ends_with('5') {
        let (exact, exponent) = split_scientific(&format!("{value:.ALL_DIGITS$e}"));
        let (kept, rest) = exact.split_at(digits);
        if rest.trim_end_matches('0') == "5" {
            return round_up(kept, exponent);
        }
    }
    split_scientific(&format!("{value:.*e}", digits - 1))
}

/// Splits `1.25e3` into `125` and 3.
fn split_scientific(text: &str) -> (String, i32) {
    let (figures, exponent) = text.split_once('e').unwrap_or((text, "0"));
    (figures.replace('.', ""), exponent.parse().unwrap_or(0))
}

fn round_up(figures: &str, exponent: i32) -> (String, i32) {
    let kept = figures.trim_end_matches('9');
    let nines = "0".repeat(figures.len() - kept.len());
    match kept.as_bytes().split_last() {
        // All figures were 9, so the number becomes the next power of ten.
        None => (format!("1{}", nines.get(1..).unwrap_or("")), exponent + 1),
        Some((&last, _)) => {
            let start = kept.get(..kept.len() - 1).unwrap_or("");
            let next = char::from(last + 1);
            (format!("{start}{next}{nines}"), exponent)
        }
    }
}

/// Reads a whole text as a number, as upstream does. Spaces may only come first.
#[must_use]
pub fn parse_number(text: &str) -> Option<f64> {
    let text = text.trim_ascii_start();
    let number = text.strip_prefix('+').unwrap_or(text);
    let is_number = number.bytes().any(|byte| byte.is_ascii_digit())
        && number
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'+' | b'-' | b'.' | b'e' | b'E'));
    if is_number && !number.starts_with('+') {
        number.parse().ok().filter(|value: &f64| value.is_finite())
    } else {
        None
    }
}

/// Removes rounding noise from a year with up to three decimals.
pub(crate) fn round_epoch(year: f64) -> f64 {
    let thousandths = 1000.0 * year;
    if (thousandths - thousandths.round()).abs() <= 1e-3 {
        thousandths.round() / 1000.0
    } else {
        year
    }
}

/// Reads the integer at the start of a text, as `std::stoi` in C++ does.
#[must_use]
pub fn leading_integer(text: &str) -> Option<i32> {
    let text = text.trim_ascii_start();
    let sign = usize::from(text.starts_with(['+', '-']));
    let digits = text.bytes().skip(sign);
    let count = digits.take_while(u8::is_ascii_digit).count();
    text.get(..sign + count)?.parse().ok()
}
