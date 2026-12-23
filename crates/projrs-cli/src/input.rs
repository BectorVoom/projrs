// Upstream: PROJ/src/dmstor.cpp

//! Reading lines and numbers as the C library and upstream's programs do.

use std::io::{self, BufRead};

use projrs::projrs_core::sexagesimal::parse_angle;

/// Reads as C's `fgets` with a buffer of `size` bytes: up to the end of a line,
/// but at most `size - 1` bytes. Returns `None` at the end of the input.
pub(crate) fn read_chunk(input: &mut dyn BufRead, size: usize) -> io::Result<Option<Vec<u8>>> {
    let mut chunk = Vec::new();
    while chunk.len() + 1 < size {
        let available = match input.fill_buf() {
            Ok(available) => available,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if available.is_empty() {
            break;
        }
        let room = available.len().min(size - 1 - chunk.len());
        let part = available.get(..room).unwrap_or_default();
        let end = part.iter().position(|&byte| byte == b'\n');
        let taken = end.map_or(part.len(), |end| end + 1);
        chunk.extend_from_slice(part.get(..taken).unwrap_or_default());
        input.consume(taken);
        if end.is_some() {
            break;
        }
    }
    Ok((!chunk.is_empty()).then_some(chunk))
}

/// Reads one line with its newline. Of a line that does not fit in `size` bytes,
/// the rest is left out. The last line gets a newline if it has none.
pub(crate) fn read_line(input: &mut dyn BufRead, size: usize) -> io::Result<Option<Vec<u8>>> {
    let Some(mut line) = read_chunk(input, size)? else {
        return Ok(None);
    };
    // C strings end at a NUL.
    let has_newline = line.ends_with(b"\n");
    if let Some(end) = line.iter().position(|&byte| byte == 0) {
        line.truncate(end);
    }
    if !line.ends_with(b"\n") {
        line.push(b'\n');
        if !has_newline {
            skip_line(input)?;
        }
    }
    Ok(Some(line))
}

fn skip_line(input: &mut dyn BufRead) -> io::Result<()> {
    loop {
        let available = input.fill_buf()?;
        if available.is_empty() {
            return Ok(());
        }
        match available.iter().position(|&byte| byte == b'\n') {
            Some(end) => {
                input.consume(end + 1);
                return Ok(());
            }
            None => {
                let length = available.len();
                input.consume(length);
            }
        }
    }
}

/// C's `isspace` in the C locale.
pub(crate) const fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r')
}

fn count(text: &[u8], start: usize, is_wanted: impl Fn(u8) -> bool) -> usize {
    let rest = text.get(start..).unwrap_or_default();
    rest.iter().take_while(|&&byte| is_wanted(byte)).count()
}

fn starts_with_ignoring_case(text: &[u8], start: &[u8]) -> bool {
    text.get(..start.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(start))
}

/// C's `strtod` for decimal numbers, `inf`, and `nan`. Returns the number, or 0
/// if there is none, and the number of bytes that belong to it. Unlike C, it
/// does not read hexadecimal numbers.
pub(crate) fn strtod(text: &[u8]) -> (f64, usize) {
    let mut start = count(text, 0, is_space);
    let is_negative = text.get(start) == Some(&b'-');
    if matches!(text.get(start), Some(b'+' | b'-')) {
        start += 1;
    }
    let signed = |value: f64| if is_negative { -value } else { value };
    let rest = text.get(start..).unwrap_or_default();
    for (name, value) in [
        (&b"infinity"[..], f64::INFINITY),
        (&b"inf"[..], f64::INFINITY),
        (&b"nan"[..], f64::NAN),
    ] {
        if starts_with_ignoring_case(rest, name) {
            return (signed(value), start + name.len());
        }
    }
    let is_digit = |byte: u8| byte.is_ascii_digit();
    let integer = count(text, start, is_digit);
    let mut end = start + integer;
    let mut digits = integer;
    if text.get(end) == Some(&b'.') {
        let fraction = count(text, end + 1, is_digit);
        digits += fraction;
        end += 1 + fraction;
    }
    if digits == 0 {
        return (0.0, 0);
    }
    if matches!(text.get(end), Some(b'e' | b'E')) {
        let sign = usize::from(matches!(text.get(end + 1), Some(b'+' | b'-')));
        let exponent = count(text, end + 1 + sign, is_digit);
        if exponent > 0 {
            end += 1 + sign + exponent;
        }
    }
    let number = text
        .get(start..end)
        .and_then(|number| std::str::from_utf8(number).ok())
        .and_then(|number| number.parse().ok());
    (signed(number.unwrap_or(0.0)), end)
}

/// C's `atof`.
pub(crate) fn atof(text: &str) -> f64 {
    strtod(text.as_bytes()).0
}

/// C's `atoi`. Numbers that do not fit stay at the limit.
pub(crate) fn atoi(text: &str) -> i32 {
    let bytes = text.as_bytes();
    let mut at = count(bytes, 0, is_space);
    let is_negative = bytes.get(at) == Some(&b'-');
    if matches!(bytes.get(at), Some(b'+' | b'-')) {
        at += 1;
    }
    let digits = bytes.get(at..).unwrap_or_default().iter();
    let digits = digits.take_while(|byte| byte.is_ascii_digit());
    digits.fold(0_i32, |value, digit| {
        let digit = i32::from(digit - b'0');
        let digit = if is_negative { -digit } else { digit };
        value.saturating_mul(10).saturating_add(digit)
    })
}

/// Upstream's `dmstor`: an angle such as `12d34'56"W` in radians, and the number
/// of bytes that belong to it. An angle that is wrong is infinite.
pub(crate) fn dmstor(text: &[u8]) -> (f64, usize) {
    // A copy with the same positions, as far as it can belong to an angle. A
    // degree sign may be one byte of an old character set.
    let mut copy = String::new();
    let mut bytes = text.iter().copied().peekable();
    while let Some(byte) = bytes.next() {
        match byte {
            0xc2 if bytes.peek() == Some(&0xb0) => {
                bytes.next();
                copy.push('\u{b0}');
            }
            0xb0 => copy.push('d'),
            byte if byte.is_ascii() => copy.push(char::from(byte)),
            _ => break,
        }
    }
    parse_angle(&copy).unwrap_or((f64::INFINITY, 0))
}
