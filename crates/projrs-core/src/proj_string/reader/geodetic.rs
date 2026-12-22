// Upstream: PROJ/src/iso19111/io.cpp

//! Geographic, geocentric, vertical, and bound CRSs of a PROJ string.

use std::sync::Arc;

use crate::CoreError;
use crate::conversion::Transformation;
use crate::coordinate_system::CoordinateSystem;
use crate::crs::{BoundCrs, CompoundCrs, Crs, GeodeticCrs, VerticalCrs};
use crate::datum::{GeodeticDatum, PrimeMeridian, VerticalDatum};
use crate::object::ObjectProperties;
use crate::parse_error::{ParseError, ParseErrorKind};
use crate::unit::UnitOfMeasure;

use super::axes::{ellipsoidal_system, spherical_system};
use super::datum::datum;
use super::parameters::{Parameters, error, invalid, number, number_or_zero};
use super::units::{geocentric_unit, unit};

pub fn is_geographic(operation: &str) -> bool {
    matches!(operation, "longlat" | "lonlat" | "latlong" | "latlon")
}

pub fn is_geocentric(operation: &str) -> bool {
    matches!(operation, "geocent" | "cart")
}

pub fn object_error(problem: CoreError) -> ParseError {
    error(ParseErrorKind::Object(problem))
}

/// The name of a CRS: its title, or `unknown`.
pub fn named(title: &str) -> ObjectProperties {
    ObjectProperties::new(if title.is_empty() { "unknown" } else { title })
}

/// The CRS of a geographic step, or the base of a projected one.
pub fn geodetic_crs(
    parameters: &Parameters,
    step: usize,
    unit_convert: Option<usize>,
    axis_swap: Option<usize>,
    ignores_axis: bool,
) -> Result<GeodeticCrs, ParseError> {
    let is_geographic = is_geographic(parameters.name(step));
    let title = if is_geographic { &parameters.title } else { "" };
    // Many strings have `+units=m` here. It means nothing, so it counts as read.
    parameters.has(step, "units");

    let datum = datum(parameters, step, title)?;
    let needs_text = is_geographic
        && (parameters.has_unread(step) || number_or_zero(parameters.get(step, "lon_0")) != 0.0);
    let system = if parameters.has(step, "geoc") {
        spherical_system(parameters, step, unit_convert, axis_swap, ignores_axis)?
    } else {
        ellipsoidal_system(parameters, step, unit_convert, axis_swap, ignores_axis)?
    };
    let crs = GeodeticCrs::new(named(title), datum, system)
        .map_err(object_error)?
        .with_implicit_axes(true);
    Ok(if needs_text {
        crs.with_proj_extension(&parameters.text)
    } else {
        crs
    })
}

pub fn geocentric_crs(
    parameters: &Parameters,
    step: usize,
    unit_convert: Option<usize>,
) -> Result<GeodeticCrs, ParseError> {
    let datum = datum(parameters, step, &parameters.title)?;
    let unit = geocentric_unit(parameters, step, unit_convert)?;
    let system = CoordinateSystem::geocentric(unit);
    let crs = GeodeticCrs::new(named(&parameters.title), datum, system).map_err(object_error)?;
    Ok(if parameters.has_unread(step) {
        crs.with_proj_extension(&parameters.text)
    } else {
        crs
    })
}

/// A height without a step, such as `+vunits=m`.
pub fn height_crs(parameters: &Parameters) -> Result<Crs, ParseError> {
    let unit = unit(parameters, 0, "vunits", "vto_meter")?;
    vertical_crs(VerticalDatum::new(named("")), unit)
}

fn vertical_crs(datum: VerticalDatum, unit: UnitOfMeasure) -> Result<Crs, ParseError> {
    let system = CoordinateSystem::gravity_related_height(unit);
    let crs = VerticalCrs::new(named(""), datum, system).map_err(object_error)?;
    Ok(crs.into())
}

/// Adds what `+nadgrids`, `+towgs84`, and `+geoidgrids` say.
pub fn with_transformations(
    parameters: &Parameters,
    step: usize,
    mut crs: Crs,
) -> Result<Crs, ParseError> {
    let nadgrids = parameters.get(step, "nadgrids");
    let towgs84 = parameters.get(step, "towgs84");
    if !nadgrids.is_empty() && !parameters.ignores_nadgrids.get() {
        crs = BoundCrs::from_nadgrids(crs, nadgrids).into();
    } else if !towgs84.is_empty() {
        let values: Vec<_> = towgs84
            .split(',')
            .map(|value| number(value, "towgs84"))
            .collect::<Result<_, _>>()?;
        crs = BoundCrs::from_towgs84(crs, &values)
            .map_err(object_error)?
            .into();
    }

    let grids = parameters.get(step, "geoidgrids");
    if grids.is_empty() {
        return Ok(crs);
    }
    let datum = VerticalDatum::new(ObjectProperties::new(format!(
        "unknown using geoidgrids={grids}"
    )));
    let unit = unit(parameters, step, "vunits", "vto_meter")?;
    let heights = vertical_crs(datum.clone(), unit)?;
    let hub = Arc::new(hub_of_geoid(parameters, step, &crs)?);
    let transformation = Transformation::height_to_geographic_3d(
        ObjectProperties::new(format!(
            "unknown to {} ellipsoidal height",
            hub.properties().name()
        )),
        Arc::new(vertical_crs(datum, UnitOfMeasure::METRE)?),
        Arc::clone(&hub),
        grids,
    );
    let heights = BoundCrs::new(ObjectProperties::default(), heights, hub, transformation);
    let components = vec![Arc::new(crs), Arc::new(heights.into())];
    let crs = CompoundCrs::new(named(""), components).map_err(object_error)?;
    Ok(crs.into())
}

/// The CRS of the heights that the geoid grid gives.
fn hub_of_geoid(parameters: &Parameters, step: usize, crs: &Crs) -> Result<Crs, ParseError> {
    match parameters.get(step, "geoid_crs") {
        "" | "WGS84" => return Ok(GeodeticCrs::epsg_4979().into()),
        "horizontal_crs" => {}
        _ => return Err(invalid("geoid_crs")),
    }
    let Some(horizontal) = crs.geographic_crs() else {
        return Ok(GeodeticCrs::epsg_4979().into());
    };
    let axes = horizontal.coordinate_system().axes();
    let is_in_degrees = axes
        .first()
        .is_some_and(|axis| *axis.unit() == UnitOfMeasure::DEGREE);
    if horizontal.prime_meridian().longitude().si_value() == 0.0 && is_in_degrees {
        return Crs::from(horizontal.clone())
            .promote_to_3d(None, None)
            .map_err(object_error);
    }
    let datum = horizontal.single_datum();
    let name = datum.properties().name();
    let datum = GeodeticDatum::new(
        ObjectProperties::new(format!("{name} (with Greenwich prime meridian)")),
        datum.ellipsoid().clone(),
        PrimeMeridian::greenwich(),
    );
    let system =
        CoordinateSystem::longitude_latitude_height(UnitOfMeasure::DEGREE, UnitOfMeasure::METRE);
    let crs = GeodeticCrs::new(named(""), datum, system).map_err(object_error)?;
    Ok(crs.into())
}
