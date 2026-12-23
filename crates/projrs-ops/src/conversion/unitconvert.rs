// Upstream: PROJ/src/conversions/unitconvert.cpp

//! Changes of the units of lengths, angles, and times.

use projrs_core::device_program::{OpCode, Program};
use projrs_core::sexagesimal::leading_number;
use projrs_core::unit::{ANGULAR_UNITS, LINEAR_UNITS, ProjUnit};
use projrs_core::{Coord, TransformError};

use crate::OperationError;
use crate::frame::Frame;
use crate::parameters::{Parameters, invalid_text};
use crate::step::{Kernel, NoProgram, Setup, Units};

/// Dates beyond these limits are rejected. Upstream counts the years one by
/// one, so it would not come to an end for them.
const MAX_MJD: f64 = 1e8;
const MAX_DATE: f64 = 1e10;

/// A way to write a time.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TimeUnit {
    /// Modified Julian date: days since 1858-11-17.
    Mjd,
    /// Year with a fraction, such as `2004.25`.
    DecimalYear,
    /// Weeks since 1980-01-06.
    GpsWeek,
    /// A date written as the number `YYYYMMDD`.
    Yyyymmdd,
}

impl TimeUnit {
    fn from_id(id: &str) -> Option<Self> {
        match id {
            "mjd" => Some(Self::Mjd),
            "decimalyear" => Some(Self::DecimalYear),
            "gps_week" => Some(Self::GpsWeek),
            "yyyymmdd" => Some(Self::Yyyymmdd),
            _ => None,
        }
    }

    fn time_to_mjd(self, time: f64) -> Result<f64, TransformError> {
        Ok(match self {
            Self::Mjd => time,
            Self::DecimalYear => decimal_year_to_mjd(time),
            Self::GpsWeek => 44244.0 + time * 7.0,
            Self::Yyyymmdd => date_to_mjd(time)?,
        })
    }

    fn mjd_to_time(self, mjd: f64) -> Result<f64, TransformError> {
        match self {
            Self::Mjd => Ok(mjd),
            Self::DecimalYear => mjd_to_decimal_year(mjd),
            Self::GpsWeek => Ok((mjd - 44244.0) / 7.0),
            Self::Yyyymmdd => mjd_to_date(mjd),
        }
    }
}

const fn is_leap_year(year: i64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

const fn days_in_year(year: i64) -> i64 {
    if is_leap_year(year) { 366 } else { 365 }
}

/// Days of a month. A month outside 1 to 12 counts as the nearest one.
fn days_in_month(year: i64, month: u64) -> u32 {
    let month = month.clamp(1, 12);
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Day of the year. A negative month or day counts as too large, as upstream
/// reads them without a sign.
fn day_of_year(year: i64, month: i64, day: i64) -> u64 {
    let month = month.cast_unsigned().clamp(1, 12);
    let day = day.cast_unsigned().min(days_in_month(year, month).into());
    let before: u64 = (1..month)
        .map(|month| u64::from(days_in_month(year, month)))
        .sum();
    before + day
}

/// Years outside ±10000, and NaN, give 0.
#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn decimal_year_to_mjd(decimal_year: f64) -> f64 {
    if !(-10_000.0..=10_000.0).contains(&decimal_year) {
        return 0.0;
    }
    let mut year = decimal_year.floor() as i64;
    let fraction = decimal_year - year as f64;
    let mut mjd = ((year - 1859) * 365 + 14 + 31) as f64;
    mjd += fraction * days_in_year(year) as f64;
    // Leap days.
    year -= 1;
    while year > 1858 {
        if is_leap_year(year) {
            mjd += 1.0;
        }
        year -= 1;
    }
    mjd
}

#[allow(clippy::cast_precision_loss)]
fn mjd_to_decimal_year(mjd: f64) -> Result<f64, TransformError> {
    if mjd > MAX_MJD {
        return Err(TransformError::InvalidCoordinate);
    }
    let mut start = f64::from(14 + 31);
    let mut year: i64 = 1859;
    while mjd >= start {
        start += days_in_year(year) as f64;
        year += 1;
    }
    year -= 1;
    start -= days_in_year(year) as f64;
    Ok(year as f64 + (mjd - start) / days_in_year(year) as f64)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
fn date_to_mjd(date: f64) -> Result<f64, TransformError> {
    if !(-MAX_DATE..=MAX_DATE).contains(&date) {
        return Err(TransformError::InvalidCoordinate);
    }
    let mut year = (date / 10000.0).floor() as i64;
    let month = ((date - (year * 10000) as f64) / 100.0).floor() as i64;
    let day = (date - (year * 10000) as f64 - (month * 100) as f64).floor() as i64;
    let mut mjd = day_of_year(year, month, day) as f64;
    year -= 1;
    while year > 1858 {
        mjd += days_in_year(year) as f64;
        year -= 1;
    }
    Ok(mjd + 13.0 + 31.0)
}

/// Before 1859 upstream counts with numbers without a sign. Dates before
/// 1858-11-17 are rejected; those up to the end of 1858 give the same numbers
/// as upstream, which are not the real dates.
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn mjd_to_date(mjd: f64) -> Result<f64, TransformError> {
    let rounded = mjd.round();
    if !(0.0..=MAX_MJD).contains(&rounded) {
        return Err(TransformError::InvalidCoordinate);
    }
    let date = rounded as u32;
    let mut start: u32 = 14 + 31;
    let mut year: u32 = 1859;
    let length = |year: u32| days_in_year(year.into()) as u32;
    while date >= start {
        start = start.wrapping_add(length(year));
        year += 1;
    }
    year -= 1;
    start = start.wrapping_sub(length(year));
    let mut month: u32 = 1;
    loop {
        let days = days_in_month(year.into(), month.into());
        if start.wrapping_add(days) > date {
            break;
        }
        start = start.wrapping_add(days);
        month += 1;
    }
    let day = date.wrapping_sub(start).wrapping_add(1);
    Ok(f64::from(year) * 10000.0 + f64::from(month) * 100.0 + f64::from(day))
}

/// Multiplies the components by factors and changes the unit of the time
/// (`unitconvert`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct UnitConvert {
    horizontal: f64,
    vertical: f64,
    time_in: Option<TimeUnit>,
    time_out: Option<TimeUnit>,
}

impl UnitConvert {
    /// Creates a conversion. `horizontal` multiplies `x` and `y`, and
    /// `vertical` multiplies `z`. Without a time unit, the time is taken as, or
    /// stays, a modified Julian date.
    #[must_use]
    pub const fn new(
        horizontal: f64,
        vertical: f64,
        time_in: Option<TimeUnit>,
        time_out: Option<TimeUnit>,
    ) -> Self {
        Self {
            horizontal,
            vertical,
            time_in,
            time_out,
        }
    }

    fn change_time(
        time: f64,
        from: Option<TimeUnit>,
        to: Option<TimeUnit>,
    ) -> Result<f64, TransformError> {
        let mut time = time;
        if let Some(from) = from {
            time = from.time_to_mjd(time)?;
        }
        if let Some(to) = to {
            time = to.mjd_to_time(time)?;
        }
        Ok(time)
    }
}

impl Kernel for UnitConvert {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        Ok(Coord {
            x: coord.x * self.horizontal,
            y: coord.y * self.horizontal,
            z: coord.z * self.vertical,
            t: Self::change_time(coord.t, self.time_in, self.time_out)?,
        })
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        Ok(Coord {
            x: coord.x / self.horizontal,
            y: coord.y / self.horizontal,
            z: coord.z / self.vertical,
            t: Self::change_time(coord.t, self.time_out, self.time_in)?,
        })
    }

    fn write_program(&self, is_forward: bool, program: &mut Program) -> Result<(), NoProgram> {
        // Dates need whole numbers and loops over the years.
        if self.time_in.is_some() || self.time_out.is_some() {
            return Err(NoProgram::default());
        }
        let (mut horizontal, mut vertical) = (self.horizontal, self.vertical);
        if !is_forward {
            (horizontal, vertical) = (1.0 / horizontal, 1.0 / vertical);
        }
        program.push(
            OpCode::ScaleThenAdd,
            &[horizontal, horizontal, vertical, -0.0, -0.0, -0.0],
        );
        Ok(())
    }
}

/// The unit of a parameter such as `xy_in`.
struct LengthOrAngle {
    factor: f64,
    /// `None` if the unit was given as a number.
    unit: Option<&'static ProjUnit>,
    is_angular: Option<bool>,
}

fn read_unit(
    parameters: &Parameters,
    key: &'static str,
) -> Result<Option<LengthOrAngle>, OperationError> {
    let Some(name) = parameters.text(key) else {
        return Ok(None);
    };
    let linear = LINEAR_UNITS.iter().map(|unit| (unit, false));
    let angular = ANGULAR_UNITS.iter().map(|unit| (unit, true));
    if let Some((unit, is_angular)) = linear.chain(angular).find(|(unit, _)| unit.id == name) {
        return Ok(Some(LengthOrAngle {
            factor: unit.factor,
            unit: Some(unit),
            is_angular: Some(is_angular),
        }));
    }
    let factor = leading_number(name).0;
    if factor == 0.0 || 1.0 / factor == 0.0 {
        return Err(invalid_text(key, name));
    }
    Ok(Some(LengthOrAngle {
        factor,
        unit: None,
        is_angular: None,
    }))
}

/// The factor from the unit of `in_key` to the unit of `out_key`, and the two
/// units.
fn read_factor(
    parameters: &Parameters,
    in_key: &'static str,
    out_key: &'static str,
) -> Result<(f64, Units, Units), OperationError> {
    let input = read_unit(parameters, in_key)?;
    let output = read_unit(parameters, out_key)?;
    let kind = |unit: &Option<LengthOrAngle>| unit.as_ref().and_then(|unit| unit.is_angular);
    if let (Some(first), Some(second)) = (kind(&input), kind(&output))
        && first != second
    {
        return Err(invalid_text(
            out_key,
            parameters.text(out_key).unwrap_or(""),
        ));
    }
    let mut factor = 1.0;
    if let Some(input) = &input {
        factor = input.factor;
    }
    if let Some(output) = &output {
        factor /= output.factor;
    }
    let units = |unit: Option<LengthOrAngle>| match unit.and_then(|unit| unit.unit) {
        Some(unit) if unit.id == "rad" => Units::Radians,
        Some(unit) if unit.id == "deg" => Units::Degrees,
        _ => Units::Any,
    };
    Ok((factor, units(input), units(output)))
}

fn read_time_unit(
    parameters: &Parameters,
    key: &'static str,
) -> Result<Option<TimeUnit>, OperationError> {
    parameters
        .text(key)
        .map(|name| TimeUnit::from_id(name).ok_or_else(|| invalid_text(key, name)))
        .transpose()
}

pub(super) fn create(parameters: &Parameters, _: &mut Frame) -> Result<Setup, OperationError> {
    let (horizontal, input, output) = read_factor(parameters, "xy_in", "xy_out")?;
    let (vertical, ..) = read_factor(parameters, "z_in", "z_out")?;
    let kernel = UnitConvert::new(
        horizontal,
        vertical,
        read_time_unit(parameters, "t_in")?,
        read_time_unit(parameters, "t_out")?,
    );
    Ok(Setup {
        skips_preparation: true,
        ..Setup::new(kernel, input, output)
    })
}
