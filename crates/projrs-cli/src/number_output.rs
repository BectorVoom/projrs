// Upstream: PROJ/src/apps/utils.cpp

//! Numbers as C's `printf` writes them, with the formats that `-f` accepts.

use std::io::{self, Write};

/// One conversion of `printf`.
#[derive(Clone, Copy, Debug)]
struct Conversion {
    has_plus: bool,
    has_zeros: bool,
    width: usize,
    precision: Option<usize>,
    letter: char,
}

/// More digits than this say nothing about an `f64`.
const MAX_PRECISION: usize = 1100;

/// `value` as `%.{precision}f`. A negative precision counts as none.
pub(crate) fn fixed(value: f64, precision: i32) -> String {
    let precision = usize::try_from(precision).unwrap_or(6);
    if value.is_finite() {
        format!("{value:.*}", precision.min(MAX_PRECISION))
    } else {
        not_finite(value)
    }
}

fn not_finite(value: f64) -> String {
    let sign = if value.is_sign_negative() { "-" } else { "" };
    let name = if value.is_nan() { "nan" } else { "inf" };
    format!("{sign}{name}")
}

/// `value` as `%.{precision}e`.
fn scientific(value: f64, precision: usize) -> String {
    let text = format!("{value:.precision$e}");
    let (figures, exponent) = text.split_once('e').unwrap_or((&text, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{figures}e{sign}{:02}", exponent.unsigned_abs())
}

/// `value` as `%.{precision}g`.
pub(crate) fn general(value: f64, precision: usize) -> String {
    if !value.is_finite() {
        return not_finite(value);
    }
    let precision = precision.clamp(1, MAX_PRECISION);
    let rounded = scientific(value, precision - 1);
    let (figures, exponent) = rounded.split_once('e').unwrap_or((&rounded, "0"));
    let exponent: i64 = exponent.parse().unwrap_or(0);
    let is_small = i64::try_from(precision).is_ok_and(|p| (-4..p).contains(&exponent));
    let trim = |text: &str| {
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            text.to_owned()
        }
    };
    if is_small {
        let decimals = i64::try_from(precision).unwrap_or(1) - 1 - exponent;
        trim(&format!(
            "{value:.*}",
            usize::try_from(decimals).unwrap_or(0)
        ))
    } else {
        let at = rounded.find('e').unwrap_or(rounded.len());
        format!("{}{}", trim(figures), rounded.get(at..).unwrap_or_default())
    }
}

fn convert(conversion: Conversion, value: f64) -> String {
    let mut text = if value.is_finite() {
        match conversion.letter.to_ascii_lowercase() {
            'e' => scientific(value, conversion.precision.unwrap_or(6).min(MAX_PRECISION)),
            'g' => general(value, conversion.precision.unwrap_or(6)),
            _ => format!(
                "{value:.*}",
                conversion.precision.unwrap_or(6).min(MAX_PRECISION)
            ),
        }
    } else {
        not_finite(value)
    };
    if conversion.letter.is_ascii_uppercase() {
        text.make_ascii_uppercase();
    }
    if conversion.has_plus && !text.starts_with('-') {
        text.insert(0, '+');
    }
    let missing = conversion.width.saturating_sub(text.len());
    if missing > 0 {
        if conversion.has_zeros && value.is_finite() {
            let at = usize::from(text.starts_with(['+', '-']));
            text.insert_str(at, &"0".repeat(missing));
        } else {
            text.insert_str(0, &" ".repeat(missing));
        }
    }
    text
}

/// Whether `-f` of `proj`, `cs2cs` accepts the format:
/// `%[+]?[number]?[.]?[number]?[e|E|f|F|g|G]`.
pub(crate) fn is_valid_format(format: &str) -> bool {
    let Some(rest) = format.strip_prefix('%') else {
        return false;
    };
    let mut middle = rest.chars();
    let last = middle.next_back();
    middle.all(|c| c == '.' || c == '+' || c.is_ascii_digit())
        && matches!(last, Some('e' | 'E' | 'f' | 'F' | 'g' | 'G'))
}

/// Reads digits. `None` if the number is larger than 1000.
fn integer(text: &mut &str) -> Option<usize> {
    let mut value = 0;
    while let Some(digit) = text.chars().next().and_then(|c| c.to_digit(10)) {
        value = value * 10 + digit as usize;
        if value > 1000 {
            return None;
        }
        *text = text.get(1..).unwrap_or_default();
    }
    Some(value)
}

/// The conversion at the start of a format, and what follows it.
fn parse(format: &str) -> Option<(Conversion, &str)> {
    let mut rest = format.strip_prefix('%')?;
    let has_plus = rest.starts_with('+');
    if has_plus {
        rest = rest.get(1..)?;
    }
    let has_zeros = rest.starts_with('0');
    let width = integer(&mut rest)?;
    let precision = match rest.strip_prefix('.') {
        Some(after) => {
            rest = after;
            Some(integer(&mut rest)?)
        }
        None => None,
    };
    let letter = rest.chars().next()?;
    if !"eEfFgG".contains(letter) {
        return None;
    }
    let conversion = Conversion {
        has_plus,
        has_zeros,
        width,
        precision,
        letter,
    };
    Some((conversion, rest.get(1..)?))
}

/// Writes a number with a format of the command line
/// (`limited_fprintf_for_number`). A format that it does not know is reported.
pub(crate) fn write_formatted(
    output: &mut dyn Write,
    errors: &mut dyn Write,
    format: &str,
    value: f64,
) -> io::Result<()> {
    let parsed = parse(format);
    if let Some((conversion, _)) = parsed {
        output.write_all(convert(conversion, value).as_bytes())?;
    }
    if parsed.is_none_or(|(_, rest)| !rest.is_empty()) {
        writeln!(errors, "Wrong formatString '{format}'")?;
    }
    Ok(())
}
