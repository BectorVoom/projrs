// Upstream: PROJ/src/iso19111/io.cpp

//! The units of a PROJ string.

use crate::metadata::Identifier;
use crate::number_format::parse_number;
use crate::parse_error::ParseError;
use crate::unit::{UnitKind, UnitOfMeasure};

use super::parameters::{Parameters, invalid, number};

/// The key in PROJ strings, the metres per unit, the name, and the EPSG code.
/// The code is 0 if EPSG has no such unit.
const LINEAR_UNITS: [(&str, f64, &str, u32); 23] = [
    ("mm", 0.001, "millimetre", 1025),
    ("cm", 0.01, "centimetre", 1033),
    ("m", 1.0, "metre", 9001),
    ("meter", 1.0, "metre", 9001),
    ("metre", 1.0, "metre", 9001),
    ("ft", 0.3048, "foot", 9002),
    ("us-ft", 0.304_800_609_601_219_2, "US survey foot", 9003),
    ("fath", 1.8288, "fathom", 9014),
    ("kmi", 1852.0, "nautical mile", 9030),
    ("us-ch", 20.116_840_233_680_47, "US survey chain", 9033),
    ("us-mi", 1_609.347_218_694_437, "US survey mile", 9035),
    ("km", 1000.0, "kilometre", 9036),
    ("ind-ft", 0.304_798_41, "Indian foot (1937)", 9081),
    ("ind-yd", 0.914_395_23, "Indian yard (1937)", 9085),
    ("mi", 1609.344, "Statute mile", 9093),
    ("yd", 0.9144, "yard", 9096),
    ("ch", 20.1168, "chain", 9097),
    ("link", 0.201_168, "link", 9098),
    ("dm", 0.1, "decimetre", 0),
    ("in", 0.0254, "inch", 0),
    ("us-in", 0.025_400_050_800_101, "US survey inch", 0),
    ("us-yd", 0.914_401_828_803_658, "US survey yard", 0),
    ("ind-ch", 20.116_695_06, "Indian chain", 0),
];

fn known(is_match: impl Fn(&str, f64) -> bool) -> Option<UnitOfMeasure> {
    let (_, factor, name, code) = LINEAR_UNITS
        .iter()
        .find(|(key, factor, ..)| is_match(key, *factor))?;
    let unit = UnitOfMeasure::new(*name, *factor, UnitKind::Linear);
    Some(if *code == 0 {
        unit
    } else {
        unit.with_id(Identifier::EPSG, code.to_string())
    })
}

fn from_factor(factor: f64) -> Option<UnitOfMeasure> {
    known(|_, known| (known - factor).abs() < 1e-10 * factor).or_else(|| {
        (factor != 0.0).then(|| UnitOfMeasure::new("unknown", factor, UnitKind::Linear))
    })
}

/// Reads a factor, or the name of a unit.
fn linear_unit(text: &str) -> Option<UnitOfMeasure> {
    match parse_number(text) {
        Some(factor) => from_factor(factor),
        None => known(|key, _| key == text),
    }
}

/// The unit from a name and a factor. The factor wins.
pub fn unit(
    parameters: &Parameters,
    step: usize,
    name_key: &'static str,
    factor_key: &'static str,
) -> Result<UnitOfMeasure, ParseError> {
    let name = parameters.get(step, name_key);
    let mut unit = UnitOfMeasure::METRE;
    if !name.is_empty() {
        unit = known(|key, _| key == name).ok_or_else(|| invalid(name_key))?;
    }
    let factor = parameters.get(step, factor_key);
    if !factor.is_empty() {
        unit = from_factor(number(factor, factor_key)?).ok_or_else(|| invalid(factor_key))?;
    }
    Ok(unit)
}

/// The two values of a `unitconvert` step, such as `xy_in` and `xy_out`.
fn conversion<'a>(
    parameters: &'a Parameters,
    step: usize,
    from: &str,
    to: &str,
    is_reversed: bool,
) -> (&'a str, &'a str) {
    let (from, to) = (parameters.get(step, from), parameters.get(step, to));
    if is_reversed { (to, from) } else { (from, to) }
}

/// The unit of the axes of a geographic step.
pub fn angular_unit(
    parameters: &Parameters,
    step: usize,
    unit_convert: Option<usize>,
) -> Result<UnitOfMeasure, ParseError> {
    let Some(convert) = unit_convert else {
        return Ok(UnitOfMeasure::DEGREE);
    };
    let is_reversed = parameters.is_inverted(convert) != (convert < step);
    match conversion(parameters, convert, "xy_in", "xy_out", is_reversed) {
        ("rad", "rad") => Ok(UnitOfMeasure::RADIAN),
        ("rad", "deg") => Ok(UnitOfMeasure::DEGREE),
        ("rad", "grad") => Ok(UnitOfMeasure::GRAD),
        _ => Err(invalid("xy_out")),
    }
}

/// The unit of the axes of a projected step.
pub fn projected_unit(
    parameters: &Parameters,
    step: usize,
    unit_convert: Option<usize>,
) -> Result<UnitOfMeasure, ParseError> {
    let unit = unit(parameters, step, "units", "to_meter")?;
    let Some(convert) = unit_convert else {
        return Ok(unit);
    };
    let is_reversed = parameters.is_inverted(convert);
    let (from, to) = conversion(parameters, convert, "xy_in", "xy_out", is_reversed);
    // The result of a rotated projection can also be an angle.
    let is_rotated = parameters.name(step) == "ob_tran";
    if from != "m" && !is_rotated {
        return Err(invalid("xy_in"));
    }
    match linear_unit(to) {
        Some(unit) => Ok(unit),
        None if is_rotated && parse_number(to).is_none() => Ok(unit),
        None => Err(invalid("xy_out")),
    }
}

/// The unit of the axes of a geocentric step.
pub fn geocentric_unit(
    parameters: &Parameters,
    step: usize,
    unit_convert: Option<usize>,
) -> Result<UnitOfMeasure, ParseError> {
    let unit = unit(parameters, step, "units", "")?;
    let Some(convert) = unit_convert else {
        return Ok(unit);
    };
    let is_reversed = parameters.is_inverted(convert);
    let (from, to) = conversion(parameters, convert, "xy_in", "xy_out", is_reversed);
    let (z_from, z_to) = conversion(parameters, convert, "z_in", "z_out", is_reversed);
    if from != "m" || z_from != "m" {
        return Err(invalid("xy_in"));
    }
    if to != z_to {
        return Err(invalid("z_out"));
    }
    linear_unit(to).ok_or_else(|| invalid("xy_out"))
}
