// Upstream: PROJ/src/iso19111/io.cpp

//! `AUTO:` codes of WMS, which make a CRS around a place.

use super::{Read, UserInputError, number};
use crate::conversion::{Conversion, MethodMapping, codes};
use crate::coordinate_system::CoordinateSystem;
use crate::crs::{Crs, GeodeticCrs, ProjectedCrs};
use crate::object::ObjectProperties;
use crate::unit::{Measure, UnitOfMeasure};

const UTM: i64 = 42001;
const TRANSVERSE_MERCATOR: i64 = 42002;
const ORTHOGRAPHIC: i64 = 42003;
const EQUIRECTANGULAR: i64 = 42004;
const MOLLWEIDE: i64 = 42005;

/// The number at the start of a text, as `std::stoi` reads it.
fn integer(text: &str) -> Read<i64> {
    let text = text.trim_start();
    let digits = text.strip_prefix(['+', '-']).unwrap_or(text);
    let length = digits.bytes().take_while(u8::is_ascii_digit).count();
    let end = text.len() - digits.len() + length;
    text.get(..end)
        .and_then(|number| number.parse().ok())
        .ok_or(UserInputError::BadAutoCrs)
}

fn decimal(text: &str) -> Read<f64> {
    number(text).ok_or(UserInputError::BadAutoCrs)
}

/// Reads the text after `AUTO:`, such as `42001,9001,-117,33`.
pub(super) fn auto_crs(text: &str) -> Read<Crs> {
    let parts: Vec<&str> = text.split(',').collect();
    let (units, longitude, latitude) = match parts[..] {
        [_, units, longitude, latitude] => {
            (integer(units)?, decimal(longitude)?, decimal(latitude)?)
        }
        [id, units, longitude] if integer(id)? == MOLLWEIDE => {
            (integer(units)?, decimal(longitude)?, 0.0)
        }
        [_, longitude, latitude] => (9001, decimal(longitude)?, decimal(latitude)?),
        [id, longitude] if integer(id)? == MOLLWEIDE => (9001, decimal(longitude)?, 0.0),
        _ => return Err(UserInputError::BadAutoCrs),
    };
    let id = integer(parts.first().copied().unwrap_or_default())?;
    let conversion = conversion(id, longitude, latitude)?;
    let unit = match units {
        9001 => UnitOfMeasure::METRE,
        9002 => UnitOfMeasure::FOOT,
        9003 => UnitOfMeasure::US_FOOT,
        _ => return Err(UserInputError::BadAutoCrs),
    };
    let crs = ProjectedCrs::new(
        ObjectProperties::new("unknown"),
        std::sync::Arc::new(GeodeticCrs::epsg_4326()),
        std::sync::Arc::new(conversion),
        CoordinateSystem::easting_northing(unit),
    )?;
    Ok(Crs::Projected(crs))
}

fn conversion(id: i64, longitude: f64, latitude: f64) -> Read<Conversion> {
    let degrees = |value| Measure::new(value, UnitOfMeasure::DEGREE);
    let metres = |value| Measure::new(value, UnitOfMeasure::METRE);
    let properties = ObjectProperties::new("");
    let (mapping, values) = match id {
        UTM => {
            if !(-180.0..180.0).contains(&longitude) {
                return Err(UserInputError::BadAutoCrs);
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // 1 to 60.
            let zone = ((longitude + 180.0) / 6.0).floor() as u32 + 1;
            return Ok(Conversion::utm(properties, zone, latitude >= 0.0)?);
        }
        TRANSVERSE_MERCATOR => (
            MethodMapping::from_code(codes::METHOD_TRANSVERSE_MERCATOR),
            vec![
                degrees(0.0),
                degrees(longitude),
                Measure::new(0.9996, UnitOfMeasure::SCALE_UNITY),
                metres(500_000.0),
                metres(if latitude >= 0.0 { 0.0 } else { 10_000_000.0 }),
            ],
        ),
        ORTHOGRAPHIC => (
            MethodMapping::from_code(codes::METHOD_ORTHOGRAPHIC),
            vec![
                degrees(latitude),
                degrees(longitude),
                metres(0.0),
                metres(0.0),
            ],
        ),
        EQUIRECTANGULAR => (
            MethodMapping::from_code(codes::METHOD_EQUIDISTANT_CYLINDRICAL),
            vec![
                degrees(latitude),
                degrees(0.0),
                degrees(longitude),
                metres(0.0),
                metres(0.0),
            ],
        ),
        MOLLWEIDE => (
            MethodMapping::from_wkt2_name("Mollweide"),
            vec![degrees(longitude), metres(0.0), metres(0.0)],
        ),
        _ => return Err(UserInputError::BadAutoCrs),
    };
    let mapping = mapping.ok_or(UserInputError::BadAutoCrs)?;
    Conversion::from_mapping(properties, mapping, values).map_err(|_| UserInputError::BadAutoCrs)
}
