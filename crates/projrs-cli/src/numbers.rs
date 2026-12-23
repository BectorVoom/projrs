// Upstream: PROJ/src/apps/proj_strtod.cpp
// Upstream: PROJ/src/coordinates.cpp

//! Numbers as `cct` and `gie` read them.

/// Reads a number that may hold `_` separators, as `proj_strtod` of `gie.cpp`
/// and `cct` does. Returns the value and the rest of the text.
#[must_use]
pub fn read_number(text: &str) -> (f64, &str) {
    let start = text.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let mut rest = start;
    if let Some(after) = rest.strip_prefix("NaN") {
        return (f64::NAN, after);
    }
    if !rest.starts_with(|c: char| matches!(c, '0'..='9' | '+' | '-' | '.' | '_')) {
        return (0.0, text);
    }
    let bytes = rest.as_bytes();
    let mut index = 0;
    if bytes[index] == b'+' || bytes[index] == b'-' {
        index += 1
    }
    while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == b'_') {
        index += 1;
    }
    if bytes.get(index) == Some(&b'.') {
        index += 1;
        while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == b'_') {
            index += 1;
        }
    }
    if bytes.get(index) == Some(&b'e') || bytes.get(index) == Some(&b'E') {
        let mut end = index + 1;
        if bytes.get(end) == Some(&b'+')
            || bytes.get(end) == Some(&b'-')
            || bytes.get(end) == Some(&b'_')
        {
            end += 1;
        }
        if end < bytes.len() && bytes[end].is_ascii_digit() {
            while end < bytes.len() && (bytes[end].is_ascii_digit() || bytes[end] == b'_') {
                end += 1;
            }
            index = end;
        }
    }
    let digits: String = rest[..index].chars().filter(|c| *c != '_').collect();
    rest = &rest[index..];
    if digits.is_empty() || digits == "+" || digits == "-" || digits == "." {
        return (0.0, text);
    }
    (digits.parse().unwrap_or(f64::NAN), rest)
}

/// Degrees in radians. The last digit differs from a product with one factor.
///
/// Upstream: `proj_torad`.
#[must_use]
pub fn to_radians(degrees: f64) -> f64 {
    degrees * std::f64::consts::PI / 180.0
}

/// Radians in degrees.
///
/// Upstream: `proj_todeg`.
#[must_use]
pub fn to_degrees(radians: f64) -> f64 {
    radians * 180.0 / std::f64::consts::PI
}
