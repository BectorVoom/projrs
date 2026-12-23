// Upstream: PROJ/src/dmstor.cpp
// Upstream: PROJ/src/rtodms.cpp

//! Reading and writing angles such as `2d20'14.025"E`.

use std::fmt::Write;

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
#[must_use]
pub fn leading_number(text: &str) -> (f64, usize) {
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

/// How angles are written: the digits of the seconds, and whether all angles have
/// the same width.
///
/// Upstream: `set_rtodms`. There is no global setting here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AngleFormat {
    decimals: u8,
    is_constant_width: bool,
}

impl Default for AngleFormat {
    /// A thousandth of a second, without zeros at the end.
    fn default() -> Self {
        Self {
            decimals: 3,
            is_constant_width: false,
        }
    }
}

/// Thousandths of a second in a radian, with the digits of upstream.
const PER_RADIAN: f64 = 206_264_806.247_096_36;

impl AngleFormat {
    /// Seconds with `decimals` digits after the point. With `is_constant_width`,
    /// minutes and seconds are always written and have leading zeros.
    ///
    /// Returns `None` for more than 8 digits.
    #[must_use]
    pub const fn new(decimals: u8, is_constant_width: bool) -> Option<Self> {
        if decimals > 8 {
            return None;
        }
        Some(Self {
            decimals,
            is_constant_width,
        })
    }

    /// Writes an angle in radians as degrees, minutes, and seconds.
    ///
    /// `letters` are those for positive and negative angles, as in
    /// [`format_angle`].
    ///
    /// Without constant width, zeros at the end of the seconds are left out. As
    /// upstream, this also removes them from whole seconds if there are no
    /// decimals.
    #[must_use]
    pub fn format(self, radians: f64, letters: Option<(char, char)>) -> String {
        let scale = (0..self.decimals).fold(1.0_f64, |scale, _| scale * 10.0);
        let per_radian = if self == Self::default() {
            PER_RADIAN
        } else {
            180.0 * 3600.0 * scale / std::f64::consts::PI
        };
        let is_negative = radians < 0.0;
        let total = (radians.abs() * per_radian + 0.5).floor();
        let seconds = (total / scale) % 60.0;
        let total_minutes = (total / (scale * 60.0)).floor();
        let minutes = total_minutes % 60.0;
        let degrees = (total_minutes / 60.0).floor();
        let decimals = usize::from(self.decimals);
        let mut text = String::new();
        if is_negative && letters.is_none() {
            text.push('-');
        }
        // Writing to a `String` cannot fail.
        let _ = write!(text, "{degrees}d");
        if self.is_constant_width {
            let width = decimals + 2 + usize::from(decimals > 0);
            let _ = write!(text, "{minutes:02}'{seconds:0width$.decimals$}\"");
        } else if seconds != 0.0 {
            let seconds = format!("{seconds:.decimals$}");
            let seconds = seconds.trim_end_matches('0').trim_end_matches('.');
            let _ = write!(text, "{minutes}'{seconds}\"");
        } else if minutes != 0.0 {
            let _ = write!(text, "{minutes}'");
        }
        if let Some((positive, negative)) = letters {
            text.push(if is_negative { negative } else { positive });
        }
        text
    }
}

/// Writes an angle in radians as degrees, minutes, and seconds, rounded to a
/// thousandth of a second.
///
/// `letters` are those for positive and negative angles, such as `('E', 'W')`.
/// Without letters, a negative angle starts with `-`. Parts that are 0 at the
/// end are left out.
///
/// ```
/// use projrs_core::sexagesimal::format_angle;
///
/// assert_eq!(format_angle(-2.0, Some(('N', 'S'))), "114d35'29.612\"S");
/// assert_eq!(format_angle(-2.0, None), "-114d35'29.612\"");
/// ```
#[must_use]
pub fn format_angle(radians: f64, letters: Option<(char, char)>) -> String {
    AngleFormat::default().format(radians, letters)
}
