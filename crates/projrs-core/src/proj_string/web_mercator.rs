// Upstream: PROJ/src/iso19111/operation/conversion.cpp

use super::format_parameter;
use crate::conversion::codes;
use crate::crs::ProjectedCrs;
use crate::unit::UnitOfMeasure;

/// The PROJ string of Web Mercator: the sphere has the radius of the ellipsoid,
/// but latitudes are not changed.
///
/// Returns `None` if the base is not geographic or PROJ has no name for the unit.
pub(crate) fn web_mercator_text(crs: &ProjectedCrs) -> Option<String> {
    let base = crs.base();
    if !base.is_geographic() {
        return None;
    }
    let unit = crs.coordinate_system().axes().first()?.unit();
    let unit = if unit.is_equivalent_to(&UnitOfMeasure::METRE) {
        "m"
    } else {
        unit.proj_name()?
    };
    let number = |code, unit: &UnitOfMeasure| {
        let value = crs.conversion().measure(code);
        format_parameter(value.map_or(0.0, |value| value.convert_to(unit)))
    };
    let radius = format_parameter(base.ellipsoid().semi_major_axis().si_value());
    let meridian = number(
        codes::PARAMETER_LONGITUDE_OF_NATURAL_ORIGIN,
        &UnitOfMeasure::DEGREE,
    );
    let easting = number(codes::PARAMETER_FALSE_EASTING, &UnitOfMeasure::METRE);
    let northing = number(codes::PARAMETER_FALSE_NORTHING, &UnitOfMeasure::METRE);
    let over = if crs.has_over() { " +over" } else { "" };
    Some(format!(
        "+proj=merc +a={radius} +b={radius} +lat_ts=0 +lon_0={meridian} +x_0={easting} \
         +y_0={northing} +k=1 +units={unit} +nadgrids=@null{over} +wktext +no_defs"
    ))
}
