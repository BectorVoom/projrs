// Upstream: PROJ/src/dmstor.cpp

//! Reading angles such as `2d20'14.025"E`.

use crate::DEG_TO_RAD;

/// Radians per degree, minute, and second, with the digits of upstream.
const FACTORS: [f64; 3] = [
    DEG_TO_RAD,
    0.000_290_888_208_665_721_6,
    0.000_004_848_136_811_095_36,
];

/// Upstream copies at most this many bytes before reading them.
const MAX_LENGTH: usize = 63;

/// Reads an angle from the start of a text. Returns the angle in radians, and
/// the number of bytes that belong to it.
///
/// A number without a unit is in degrees. `r` marks radians. A letter out of
/// `NESW` gives the sign, and replaces a sign in front. A text without an angle
/// gives 0.
///
/// Unlike upstream, this does not read hexadecimal numbers.
///
/// Returns `None` if a number is too large, or if the units are not in the order
/// degrees, minutes, seconds.
#[must_use]
pub fn parse_angle(text: &str) -> Option<(f64, usize)> {
    let trimmed = text.trim_start_matches([' ', '\t', '\n', '\u{b}', '\u{c}', '\r']);
    let leading = text.len() - trimmed.len();
    let work: &[u8] = {
        let bytes = trimmed.as_bytes();
        let end = bytes
            .iter()
            .position(|byte| !(byte.is_ascii_graphic() || matches!(byte, 0xc2 | 0xb0)))
            .unwrap_or(bytes.len());
        bytes.get(..end.min(MAX_LENGTH)).unwrap_or_default()
    };
    let at = |index: usize| work.get(index).copied().unwrap_or(0);

    let mut position = usize::from(matches!(at(0), b'+' | b'-'));
    let mut is_negative = at(0) == b'-';
    let mut angle = 0.0;
    // The lowest unit that may follow: 0 degrees, 1 minutes, 2 seconds.
    let mut lowest = 0;
    while let Some(factor) = FACTORS.get(lowest) {
        if !(at(position).is_ascii_digit() || at(position) == b'.') {
            break;
        }
        let (value, length) = read_number(work.get(position..).unwrap_or_default());
        if value.is_infinite() {
            return None;
        }
        position += length;
        let (unit, symbol_length) = match (at(position), at(position + 1)) {
            (b'D' | b'd' | 0xb0, _) => (0, 1),
            (b'\'', _) => (1, 1),
            (b'"', _) => (2, 1),
            (0xc2, 0xb0) => (0, 2),
            (b'r' | b'R', _) => {
                if lowest > 0 {
                    return None;
                }
                position += 1;
                angle = value;
                break;
            }
            _ => {
                angle += value * factor;
                break;
            }
        };
        if unit < lowest {
            return None;
        }
        angle += value * FACTORS.get(unit).copied().unwrap_or_default();
        position += symbol_length;
        lowest = unit + 1;
    }
    match at(position) {
        b'N' | b'n' | b'E' | b'e' => {
            is_negative = false;
            position += 1;
        }
        b'S' | b's' | b'W' | b'w' => {
            is_negative = true;
            position += 1;
        }
        _ => {}
    }
    Some((if is_negative { -angle } else { angle }, leading + position))
}

/// Reads the decimal number at the start of a text. Returns the number, or 0 if
/// there is none, and its length in bytes.
pub(crate) fn leading_number(text: &str) -> (f64, usize) {
    let trimmed = text.trim_ascii_start();
    let (is_negative, digits) = match trimmed.as_bytes() {
        [b'-', digits @ ..] => (true, digits),
        [b'+', digits @ ..] => (false, digits),
        digits => (false, digits),
    };
    match read_number(digits) {
        (_, 0) => (0.0, 0),
        (value, length) => (
            if is_negative { -value } else { value },
            text.len() - digits.len() + length,
        ),
    }
}

/// Reads a decimal number without a sign. Returns 0 and no length if there is
/// none.
fn read_number(bytes: &[u8]) -> (f64, usize) {
    let digits = |start: usize| {
        let rest = bytes.get(start..).unwrap_or_default();
        rest.iter().take_while(|byte| byte.is_ascii_digit()).count()
    };
    let integer = digits(0);
    let mut end = integer;
    if bytes.get(end) == Some(&b'.') {
        end += 1 + digits(end + 1);
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(bytes.get(end + 1), Some(b'+' | b'-')));
        let exponent = digits(end + 1 + sign);
        if exponent > 0 {
            end += 1 + sign + exponent;
        }
    }
    let value = bytes
        .get(..end)
        .and_then(|number| std::str::from_utf8(number).ok())
        .and_then(|number| number.parse().ok());
    value.map_or((0.0, 0), |value| (value, end))
}
