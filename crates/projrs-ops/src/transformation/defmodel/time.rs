// Upstream: PROJ/src/transformations/defmodel.hpp
// Upstream: PROJ/src/transformations/defmodel_impl.hpp

//! Dates, and the functions that say how much of a component applies at a time.

use projrs_core::float_math::exp;

/// A date of a master file. An empty text stands for no date, with the year 0.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Epoch {
    /// The date as the file has it.
    pub text: String,
    /// The same as a decimal year.
    pub year: f64,
}

impl Epoch {
    /// Reads `YYYY-MM-DDTHH:MM:SSZ`.
    ///
    /// # Errors
    /// Returns a description of the problem.
    pub fn new(text: &str) -> Result<Self, String> {
        let year = if text.is_empty() {
            0.0
        } else {
            decimal_year(text)?
        };
        Ok(Self {
            text: text.to_owned(),
            year,
        })
    }
}

/// Reads an integer of at most `width` characters after any white space, as `%d` of
/// `sscanf` does.
fn read_integer(text: &mut &[u8], width: usize) -> Option<i32> {
    let blank = |byte: &u8| byte.is_ascii_whitespace() || *byte == 0x0b;
    let start = text.iter().position(|byte| !blank(byte))?;
    *text = text.get(start..)?;
    let sign = match text.first() {
        Some(b'-') => Some(-1),
        Some(b'+') => Some(1),
        _ => None,
    };
    let signs = usize::from(sign.is_some());
    let digits = text.iter().skip(signs).take(width - signs);
    let digits = digits.take_while(|byte| byte.is_ascii_digit());
    let count = digits.clone().count();
    let value = digits.fold(0, |value, digit| value * 10 + i32::from(digit - b'0'));
    *text = text.get(signs + count..)?;
    (count > 0).then_some(sign.unwrap_or(1) * value)
}

/// The six numbers of a date. What follows the seconds does not matter.
fn read_date(text: &str) -> Option<[i32; 6]> {
    let mut rest = text.as_bytes();
    let mut numbers = [0; 6];
    let separators = [
        None,
        Some(b'-'),
        Some(b'-'),
        Some(b'T'),
        Some(b':'),
        Some(b':'),
    ];
    for (index, (number, separator)) in numbers.iter_mut().zip(separators).enumerate() {
        if let Some(separator) = separator {
            rest = rest.strip_prefix(&[separator])?;
        }
        *number = read_integer(&mut rest, if index == 0 { 4 } else { 2 })?;
    }
    Some(numbers)
}

/// The decimal year of an ISO 8601 date (`ISO8601ToDecimalYear`). Leap seconds do not
/// count.
///
/// # Errors
/// Returns a description of the problem.
pub fn decimal_year(text: &str) -> Result<f64, String> {
    let invalid = || format!("wrong formatting or invalid date-time: {text}");
    let [year, month, day, hour, minute, second] = read_date(text).ok_or_else(invalid)?;
    let is_valid = year >= 1582 // Start of the Gregorian calendar.
        && (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && (0..24).contains(&hour)
        && (0..60).contains(&minute)
        && (0..61).contains(&second);
    if !is_valid {
        return Err(invalid());
    }
    let is_leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let february = if is_leap { 29 } else { 28 };
    let months = [31, february, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let mut before = 0;
    let mut length = 0;
    for (number, days) in (1..=month).zip(months) {
        if number < month {
            before += days;
        } else {
            length = days;
        }
    }
    if day > length {
        return Err(invalid());
    }
    let seconds = (before + day - 1) * 86400 + hour * 3600 + minute * 60 + second;
    let seconds_of_year = if is_leap {
        86400. * 366.
    } else {
        86400. * 365.
    };
    Ok(f64::from(year) + f64::from(seconds) / seconds_of_year)
}

/// What a piecewise function does outside its points.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[allow(missing_docs)]
pub enum Extrapolation {
    Zero,
    Constant,
    Linear,
}

/// The factor of a component as a function of the time.
#[derive(Clone, Debug, PartialEq)]
#[allow(missing_docs)] // The names are those of the members of the file.
pub enum TimeFunction {
    Constant,
    Velocity {
        reference: Epoch,
    },
    Step {
        step: Epoch,
    },
    ReverseStep {
        step: Epoch,
    },
    /// Points in the order of time. Two with the same date make a step.
    Piecewise {
        before_first: Extrapolation,
        after_last: Extrapolation,
        model: Vec<(Epoch, f64)>,
    },
    Exponential {
        reference: Epoch,
        end: Epoch,
        relaxation_constant: f64,
        before_scale_factor: f64,
        initial_scale_factor: f64,
        final_scale_factor: f64,
    },
}

impl TimeFunction {
    /// The factor at a time in decimal years.
    #[must_use]
    pub fn value_at(&self, time: f64) -> f64 {
        match self {
            Self::Constant => 1.0,
            Self::Velocity { reference } => time - reference.year,
            Self::Step { step } => {
                if time < step.year {
                    0.0
                } else {
                    1.0
                }
            }
            Self::ReverseStep { step } => {
                if time < step.year {
                    -1.0
                } else {
                    0.0
                }
            }
            Self::Piecewise {
                before_first,
                after_last,
                model,
            } => piecewise(*before_first, *after_last, model, time),
            Self::Exponential {
                reference,
                end,
                relaxation_constant,
                before_scale_factor,
                initial_scale_factor,
                final_scale_factor,
            } => {
                let start = reference.year;
                if time < start {
                    return *before_scale_factor;
                }
                let time = if !end.text.is_empty() && end.year < time {
                    end.year
                } else {
                    time
                };
                initial_scale_factor
                    + (final_scale_factor - initial_scale_factor)
                        * (1.0 - exp(-(time - start) / relaxation_constant))
            }
        }
    }
}

/// The line through two points, or the second value if they have the same date.
fn line(first: &(Epoch, f64), second: &(Epoch, f64), time: f64, if_equal: f64) -> f64 {
    let (t1, f1) = (first.0.year, first.1);
    let (t2, f2) = (second.0.year, second.1);
    #[allow(clippy::float_cmp)]
    if t1 == t2 {
        return if_equal;
    }
    (f1 * (t2 - time) + f2 * (time - t1)) / (t2 - t1)
}

fn piecewise(
    before_first: Extrapolation,
    after_last: Extrapolation,
    model: &[(Epoch, f64)],
    time: f64,
) -> f64 {
    let (Some(first), Some(last)) = (model.first(), model.last()) else {
        return 0.0;
    };
    if time < first.0.year {
        return match (before_first, model.get(1)) {
            (Extrapolation::Zero, _) => 0.0,
            (Extrapolation::Linear, Some(second)) => line(first, second, time, first.1),
            _ => first.1,
        };
    }
    for (previous, point) in model.iter().zip(model.iter().skip(1)) {
        let next = point.0.year;
        if time < next {
            let start = previous.0.year;
            return (previous.1 * (next - time) + point.1 * (time - start)) / (next - start);
        }
    }
    let previous = model.iter().rev().nth(1);
    match (after_last, previous) {
        (Extrapolation::Zero, _) => 0.0,
        (Extrapolation::Linear, Some(previous)) => line(previous, last, time, last.1),
        _ => last.1,
    }
}
