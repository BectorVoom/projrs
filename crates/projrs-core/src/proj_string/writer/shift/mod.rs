// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp
// Upstream: PROJ/src/iso19111/operation/transformation.cpp
// Upstream: PROJ/src/iso19111/crs.cpp

//! Writes datum shifts: offsets, Helmert and Molodensky transformations, and
//! grids. This is the rest of upstream's `exportToPROJStringGeneric`.

mod datum;
mod grid;
mod model;
mod point_motion;

use self::datum::{
    helmert_kind, write_grid_offsets, write_helmert, write_molodensky, write_molodensky_badekas,
    write_offsets, write_vertical_offset,
};
use self::grid::{
    add_vertical_grid, file, forward_name, geoid_file, horizontal_grid, velocity_file,
    write_geocentric_grid, write_geoid_grid, write_horizontal_grid, write_velocity_offsets,
    write_vertical_velocity,
};
use self::model::{
    write_deformation_model, write_geographic_tin, write_nordic, write_projected_tin,
    write_vertical_tin,
};
use super::ProjStringExport;
use super::ProjStringWriter;
use super::linked::number;
use super::units::write_angular_unit_convert_and_axis_swap;
use super::units::write_unit_name_or_factor;
use crate::conversion::Conversion;
use crate::conversion::Epochs;
use crate::conversion::codes;
use crate::coordinate_system::AxisDirection;
use crate::crs::Crs;
use crate::crs::GeodeticCrs;
use crate::crs::VerticalCrs;
use crate::datum::PrimeMeridian;
use crate::error::CoreError;
use crate::error::ExportProblem;
use crate::object::Criterion;
use crate::object::ObjectProperties;
use crate::unit::Measure;
use crate::unit::UnitOfMeasure;
use std::sync::Arc;

const INVERSE_OF: &str = "Inverse of ";

const LATITUDE_OFFSET: i32 = 8601;
const LONGITUDE_OFFSET: i32 = 8602;
const VERTICAL_OFFSET: i32 = 8603;
const GEOID_HEIGHT: i32 = 8604;
const EASTING_OFFSET: i32 = 8728;
const NORTHING_OFFSET: i32 = 8729;

/// EPSG codes of the methods with a model or a triangulation.
mod codes_of {
    pub(super) const NEW_ZEALAND_DEFORMATION: i32 = 1079;
    pub(super) const VERTICAL_TIN: i32 = 1137;
    pub(super) const CARTESIAN_TIN: i32 = 1138;
    pub(super) const GEOGRAPHIC_TIN: i32 = 1145;
}

const THREE_DIFFERENCES_FILE: &str = "Latitude, longitude and ellipsoidal height difference file";

/// The CRSs of the operation that is written.
#[derive(Clone, Copy)]
struct Ends<'a> {
    source: Option<&'a Crs>,
    target: Option<&'a Crs>,
}

fn unsupported() -> CoreError {
    ExportProblem::UnsupportedConversion.into()
}

/// The value of a parameter in SI units, which must exist.
fn si(conversion: &Conversion, code: i32) -> f64 {
    conversion.measure(code).map_or(0.0, Measure::si_value)
}

fn geographic(crs: &Crs) -> Option<&GeodeticCrs> {
    match crs {
        Crs::Geodetic(crs) if crs.is_geographic() => Some(crs),
        _ => None,
    }
}

/// The geographic CRS of a CRS itself, a bound CRS, or the first part of a
/// compound CRS.
fn extract_geographic(crs: Option<&Crs>) -> Option<&GeodeticCrs> {
    let crs = crs?;
    match crs {
        Crs::Compound(compound) => match compound.components().first()?.as_ref() {
            Crs::Bound(bound) => geographic(bound.base()),
            first => geographic(first),
        },
        Crs::Bound(bound) => geographic(bound.base()),
        _ => geographic(crs),
    }
}

fn vertical_part(crs: Option<&Crs>) -> Option<&VerticalCrs> {
    match crs? {
        Crs::Vertical(crs) => Some(crs),
        Crs::Bound(bound) => vertical_part(Some(bound.base())),
        Crs::Compound(compound) => compound
            .components()
            .iter()
            .find_map(|part| vertical_part(Some(part))),
        _ => None,
    }
}

/// The parts that a height operation between two compound CRSs with the same
/// horizontal part works on.
fn vertical_parts<'a>(ends: Ends<'a>) -> (Option<&'a Crs>, Option<&'a Crs>) {
    if let (Some(Crs::Compound(source)), Some(Crs::Compound(target))) = (ends.source, ends.target)
        && let ([first, height], [other, other_height]) = (source.components(), target.components())
        && first.is_equivalent_to(other, Criterion::Equivalent, None)
    {
        return (Some(height), Some(other_height));
    }
    (ends.source, ends.target)
}

fn swap(writer: &mut ProjStringWriter, geodetic: &GeodeticCrs) {
    write_angular_unit_convert_and_axis_swap(geodetic, writer);
}

fn inverted(
    writer: &mut ProjStringWriter,
    write: impl FnOnce(&mut ProjStringWriter) -> Result<(), CoreError>,
) -> Result<(), CoreError> {
    writer.start_inversion();
    let result = write(writer);
    writer.stop_inversion();
    result
}

fn inverted_if(
    writer: &mut ProjStringWriter,
    is_inverted: bool,
    write: impl FnOnce(&mut ProjStringWriter) -> Result<(), CoreError>,
) -> Result<(), CoreError> {
    if is_inverted {
        inverted(writer, write)
    } else {
        write(writer)
    }
}

/// Upstream's `addLinearUnitConvert` of a vertical CRS.
fn write_height_unit(crs: &VerticalCrs, writer: &mut ProjStringWriter) {
    if let Some(unit) = crs
        .coordinate_system()
        .axes()
        .first()
        .map(|axis| axis.unit())
        && unit.conversion_to_si() != 1.0
    {
        writer.add_step("unitconvert");
        writer.add_value("z_in", "m");
        write_unit_name_or_factor("z_out", unit, writer);
    }
}

fn push_height(writer: &mut ProjStringWriter, pop: bool) {
    writer.add_step(if pop { "pop" } else { "push" });
    writer.add_flag("v_3");
}

fn write_cart(geodetic: &GeodeticCrs, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
    writer.add_step("cart");
    geodetic.ellipsoid().write_proj_string(writer)
}

fn write_inverse_cart(
    geodetic: &GeodeticCrs,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    inverted(writer, |writer| write_cart(geodetic, writer))
}

/// Upstream's `setupPROJGeodeticSourceCRS`.
fn geodetic_source(crs: &Crs, push: bool, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
    if let Some(geographic) = extract_geographic(Some(crs)) {
        inverted(writer, |writer| geographic.write_proj_string(writer))?;
        // A derived CRS writes the unit conversion of its base too.
        if geographic.conversion().is_some()
            && let Some(base) = geographic.base()
        {
            inverted(writer, |writer| {
                swap(writer, base);
                Ok(())
            })?;
        }
        if push {
            push_height(writer, false);
        }
        write_cart(geographic, writer)
    } else {
        let Crs::Geodetic(geodetic) = crs else {
            return Err(unsupported());
        };
        inverted(writer, |writer| {
            super::units::write_geocentric_unit_conversion(geodetic, writer)
        })
    }
}

/// Upstream's `setupPROJGeodeticTargetCRS`.
fn geodetic_target(crs: &Crs, pop: bool, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
    if let Some(geographic) = extract_geographic(Some(crs)) {
        write_cart(geographic, writer)?;
        writer.set_current_step_inverted(true);
        // The ellipsoid comes after the mark, so it stays.
        if pop {
            push_height(writer, true);
        }
        if geographic.conversion().is_some()
            && let Some(base) = geographic.base()
        {
            swap(writer, base);
        }
        geographic.write_proj_string(writer)
    } else {
        let Crs::Geodetic(geodetic) = crs else {
            return Err(unsupported());
        };
        super::units::write_geocentric_unit_conversion(geodetic, writer)
    }
}

/// Writes a `set` step with a coordinate epoch, as upstream's PROJ string
/// exports do around the inner step.
pub(super) fn write_epoch_set(writer: &mut ProjStringWriter, year: f64) {
    writer.add_step("set");
    writer.add_number("v_4", year);
}

pub(super) use point_motion::write_point_motion;

/// Writes a datum shift. Returns whether the method is one of them.
pub(super) fn write_shift(
    conversion: &Conversion,
    writer: &mut ProjStringWriter,
    source: Option<&Crs>,
    target: Option<&Crs>,
    interpolation: Option<&Arc<Crs>>,
    epochs: Epochs,
) -> Result<bool, CoreError> {
    let ends = Ends { source, target };
    let method = conversion.method();
    let code = method.epsg_code().unwrap_or(0);
    let name = method.properties().name();
    let lower = forward_name(conversion);
    writer.set_coord_operation_optimizations(true);

    if let Some(kind) = helmert_kind(conversion) {
        write_helmert(conversion, &kind, ends, epochs, writer)?;
        return Ok(true);
    }
    match code {
        1034 | 1061 | 1039 | 1062 | 9636 | 1063 => {
            write_molodensky_badekas(conversion, code, ends, writer)?;
        }
        9604 | 9605 => write_molodensky(conversion, code, ends, writer)?,
        codes::METHOD_GEOGRAPHIC2D_OFFSETS => {
            let (Some(source), Some(target)) =
                (extract_geographic(source), extract_geographic(target))
            else {
                return Err(unsupported());
            };
            write_offsets(conversion, None, source, target, writer)?;
        }
        codes::METHOD_GEOGRAPHIC3D_OFFSETS => {
            let bound = |crs: Option<&Crs>| match crs {
                Some(Crs::Bound(bound)) => geographic(bound.base()).cloned(),
                Some(crs) => geographic(crs).cloned(),
                None => None,
            };
            let (Some(source), Some(target)) = (bound(source), bound(target)) else {
                return Err(unsupported());
            };
            write_offsets(conversion, Some(VERTICAL_OFFSET), &source, &target, writer)?;
        }
        codes::METHOD_GEOGRAPHIC2D_WITH_HEIGHT_OFFSETS => {
            let part = |crs: Option<&Crs>| match crs {
                Some(Crs::Compound(compound)) => compound
                    .components()
                    .first()
                    .and_then(|first| geographic(first))
                    .cloned(),
                Some(crs) => geographic(crs).cloned(),
                None => None,
            };
            let (Some(source), Some(target)) = (part(source), part(target)) else {
                return Err(unsupported());
            };
            write_offsets(conversion, Some(GEOID_HEIGHT), &source, &target, writer)?;
        }
        9656 => write_grid_offsets(conversion, ends, writer)?,
        9616 | codes::METHOD_VERTICAL_OFFSET_AND_SLOPE => {
            write_vertical_offset(conversion, code, ends, writer)?;
        }
        9615 | 9614 => return write_grid(conversion, writer, ends, interpolation, epochs),
        // The method of an inverse that was read on its own.
        _ if matches!(
            name.to_ascii_lowercase().as_str(),
            "inverse of geographic3d to gravityrelatedheight"
                | "inverse of geog3d to geog2d+gravityrelatedheight"
        ) =>
        {
            let source = match source {
                Some(Crs::Compound(compound)) => compound.components().get(1).map(AsRef::as_ref),
                other => other,
            };
            let Some(Crs::Vertical(source)) = source else {
                return Err(unsupported());
            };
            let height = si(conversion, GEOID_HEIGHT);
            writer.start_inversion();
            write_height_unit(source, writer);
            writer.stop_inversion();
            if height != 0.0 {
                writer.add_step("affine");
                writer.add_number("zoff", height);
            }
        }
        _ => {
            if matches!(code, 1136 | 1131)
                || lower.starts_with("geographic3d to gravityrelatedheight")
                    && geoid_file(conversion).is_none()
                    && (code == 9665 || conversion.value(GEOID_HEIGHT).is_some())
            {
                let target = match target {
                    Some(Crs::Compound(compound)) => {
                        compound.components().get(1).map(AsRef::as_ref)
                    }
                    other => other,
                };
                let Some(Crs::Vertical(target)) = target else {
                    return Err(unsupported());
                };
                let height = si(conversion, GEOID_HEIGHT);
                if height != 0.0 {
                    writer.add_step("affine");
                    let sign = if name.starts_with(INVERSE_OF) {
                        height
                    } else {
                        -height
                    };
                    writer.add_number("zoff", sign);
                }
                write_height_unit(target, writer);
                return Ok(true);
            }
            return write_grid(conversion, writer, ends, interpolation, epochs);
        }
    }
    Ok(true)
}

/// The methods with a grid file, and the longitude rotation.
fn write_grid(
    conversion: &Conversion,
    writer: &mut ProjStringWriter,
    ends: Ends<'_>,
    interpolation: Option<&Arc<Crs>>,
    epochs: Epochs,
) -> Result<bool, CoreError> {
    let method = conversion.method();
    let code = method.epsg_code().unwrap_or(0);
    let name = method.properties().name();
    let lower = forward_name(conversion);
    let is_inverse = name.starts_with(INVERSE_OF);

    if let Some(grid) = horizontal_grid(conversion) {
        write_horizontal_grid(conversion, &grid, ends, writer)?;
        return Ok(true);
    }
    if code == 1087
        && let Some(grid) = file(conversion, 8727, "Geocentric translation file")
    {
        write_geocentric_grid(conversion, &grid, interpolation, ends, writer)?;
        return Ok(true);
    }
    if code == 1114
        && let Some(grid) = velocity_file(conversion)
    {
        write_velocity_offsets(conversion, &grid, interpolation, ends, writer)?;
        return Ok(true);
    }
    if code == 1113
        && let Some(grid) = velocity_file(conversion)
    {
        write_vertical_velocity(conversion, &grid, interpolation, ends, writer)?;
        return Ok(true);
    }
    if lower == "gravityrelatedheight to geographic3d"
        && let Some(grid) = geoid_file(conversion)
    {
        let Some(target) = extract_geographic(ends.target) else {
            return Err(unsupported());
        };
        write_geoid_grid(target, writer, is_inverse, |writer| {
            add_vertical_grid(writer, &grid, 1.0);
        })?;
        return Ok(true);
    }
    if crate::conversion::is_geographic_3d_to_height(method, true)
        && let Some(grid) = geoid_file(conversion)
    {
        let Some(source) = extract_geographic(ends.source) else {
            return Err(unsupported());
        };
        let Some(height) = vertical_part(ends.target) else {
            return Err(unsupported());
        };
        let is_down = height
            .coordinate_system()
            .axes()
            .first()
            .is_some_and(|axis| axis.direction() == AxisDirection::Down);
        write_geoid_grid(source, writer, !is_inverse, |writer| {
            if is_down {
                writer.add_step("axisswap");
                writer.add_value("order", "1,2,-3");
            }
            add_vertical_grid(writer, &grid, 1.0);
        })?;
        return Ok(true);
    }
    if code == 9658
        && let Some(grid) = file(conversion, 8732, "Vertical offset file")
    {
        let multiplier = if grid.contains(".tif") { 1.0 } else { 0.001 };
        add_vertical_grid(writer, &grid, multiplier);
        return Ok(true);
    }
    // NRCan grids hold the value to subtract.
    let reverses = matches!(code, 1112 | 1126);
    if reverses || matches!(code, 1071 | 1080 | 1081 | 1084 | 1085 | 1101 | 1129) {
        let grid = file(conversion, 8732, "Vertical offset file")
            .or_else(|| file(conversion, 1063, "Geoid model difference file"));
        if let Some(grid) = grid {
            add_vertical_grid(writer, &grid, if reverses { -1.0 } else { 1.0 });
            return Ok(true);
        }
    }
    if code == codes_of::NEW_ZEALAND_DEFORMATION
        && let Some(grid) = velocity_file(conversion)
    {
        write_deformation_model(&grid, ends, is_inverse, epochs, writer)?;
        return Ok(true);
    }
    if matches!(code, 1142..=1144) {
        write_nordic(conversion, code, ends, is_inverse, writer)?;
        return Ok(true);
    }
    if let Some(grid) = file(conversion, 1064, "TIN offset file") {
        match code {
            codes_of::CARTESIAN_TIN => write_projected_tin(&grid, ends, is_inverse, writer)?,
            codes_of::GEOGRAPHIC_TIN => write_geographic_tin(&grid, ends, is_inverse, writer)?,
            codes_of::VERTICAL_TIN => write_vertical_tin(&grid, ends, is_inverse, writer)?,
            _ => return Ok(false),
        }
        return Ok(true);
    }
    if code == 9601 {
        write_longitude_rotation(conversion, ends, writer)?;
        return Ok(true);
    }
    Ok(false)
}

fn write_longitude_rotation(
    conversion: &Conversion,
    ends: Ends<'_>,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let offset = number(conversion, LONGITUDE_OFFSET, &UnitOfMeasure::DEGREE);
    let (Some(source), Some(target)) = (
        extract_geographic(ends.source),
        extract_geographic(ends.target),
    ) else {
        return Err(unsupported());
    };
    if !source
        .ellipsoid()
        .is_equivalent_to(target.ellipsoid(), Criterion::Equivalent)
    {
        return Err(unsupported());
    }
    inverted(writer, |writer| {
        swap(writer, source);
        Ok(())
    })?;
    let meridian = |degrees| {
        PrimeMeridian::new(
            ObjectProperties::default(),
            Measure::new(degrees, UnitOfMeasure::DEGREE),
        )
    };
    let known = (offset != 0.0)
        .then(|| meridian(-offset).proj_name())
        .flatten();
    if let Some(known) = known {
        writer.add_step("longlat");
        source.ellipsoid().write_proj_string(writer)?;
        writer.add_value("pm", known);
    } else {
        // The offset is added by the backward direction of `longlat`.
        inverted(writer, |writer| {
            writer.add_step("longlat");
            source.ellipsoid().write_proj_string(writer)?;
            meridian(offset).write_proj_string(writer)
        })?;
    }
    swap(writer, target);
    Ok(())
}
