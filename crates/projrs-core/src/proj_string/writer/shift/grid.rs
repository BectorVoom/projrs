// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp
// Upstream: PROJ/src/iso19111/operation/transformation.cpp

//! Shifts from grid files.

use super::super::ProjStringExport;
use super::super::ProjStringWriter;
use super::{
    Ends, INVERSE_OF, THREE_DIFFERENCES_FILE, extract_geographic, geographic, inverted,
    inverted_if, push_height, swap, unsupported, write_cart, write_inverse_cart,
};
use crate::conversion::Conversion;
use crate::conversion::ParameterValue;
use crate::conversion::codes;
use crate::crs::Crs;
use crate::crs::GeodeticCrs;
use crate::error::CoreError;
use crate::object::Criterion;
use crate::unit::Measure;
use crate::unit::UnitOfMeasure;
use std::sync::Arc;

/// The file of a parameter, found by its code or name.
pub(super) fn file(conversion: &Conversion, code: i32, name: &str) -> Option<String> {
    let value = conversion
        .value(code)
        .or_else(|| conversion.value_by_name(name))?;
    match value {
        ParameterValue::FileName(file) if !file.is_empty() => Some(file.clone()),
        _ => None,
    }
}

pub(super) fn difference_file(conversion: &Conversion) -> Option<String> {
    file(
        conversion,
        codes::PARAMETER_LATITUDE_LONGITUDE_DIFFERENCE_FILE,
        "Latitude and longitude difference file",
    )
}

/// The method name without `Inverse of `, in lower case.
pub(super) fn forward_name(conversion: &Conversion) -> String {
    let name = conversion.method().properties().name().to_ascii_lowercase();
    match name.strip_prefix("inverse of ") {
        Some(rest) => rest.to_owned(),
        None => name,
    }
}

/// The file of a horizontal grid that `hgridshift` or `gridshift` reads.
pub(super) fn horizontal_grid(conversion: &Conversion) -> Option<String> {
    let code = conversion.method().epsg_code();
    let name = forward_name(conversion);
    let gtiff = matches!(
        name.as_str(),
        "horizontal_shift_gtiff" | "general_shift_gtiff"
    );
    if gtiff {
        return difference_file(conversion).or_else(|| file(conversion, 0, THREE_DIFFERENCES_FILE));
    }
    if matches!(code, Some(9614 | 9615)) || matches!(name.as_str(), "ntv1" | "ntv2" | "ctable2") {
        return difference_file(conversion);
    }
    None
}

pub(super) fn write_horizontal_grid(
    conversion: &Conversion,
    grid: &str,
    ends: Ends<'_>,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let (Some(source), Some(target)) = (
        extract_geographic(ends.source),
        extract_geographic(ends.target),
    ) else {
        return Err(unsupported());
    };
    let name = conversion.method().properties().name();
    if !writer.omit_horizontal() {
        inverted(writer, |writer| {
            swap(writer, source);
            Ok(())
        })?;
    }
    inverted_if(writer, name.starts_with(INVERSE_OF), |writer| {
        if name.contains("GENERAL_SHIFT_GTIFF") {
            writer.add_step("gridshift");
            if source.coordinate_system().axes().len() == 2
                && conversion.value_by_name(THREE_DIFFERENCES_FILE).is_some()
            {
                writer.add_flag("no_z_transform");
            }
        } else {
            writer.add_step("hgridshift");
        }
        writer.add_value("grids", grid);
        Ok(())
    })?;
    if !writer.omit_horizontal() {
        swap(writer, target);
    }
    Ok(())
}

/// Whether the interpolation CRS is the source or the target; `true` means the
/// target.
pub(super) fn reads_in_target(
    interpolation: Option<&Arc<Crs>>,
    ends: Ends<'_>,
    criterion: Criterion,
    to_2d: bool,
) -> Result<bool, CoreError> {
    let interpolation = interpolation.ok_or_else(unsupported)?;
    let matches = |crs: Option<&Crs>| -> Result<bool, CoreError> {
        let Some(crs) = crs else {
            return Ok(false);
        };
        Ok(if to_2d {
            interpolation.is_equivalent_to(&crs.demote_to_2d(None, None)?, criterion, None)
        } else {
            interpolation.is_equivalent_to(crs, criterion, None)
        })
    };
    let is_source = matches(ends.source)?;
    let is_target = matches(ends.target)?;
    if !is_source && !is_target {
        return Err(unsupported());
    }
    Ok(is_target)
}

/// A shift of geocentric coordinates from a grid.
pub(super) fn write_geocentric_grid(
    conversion: &Conversion,
    grid: &str,
    interpolation: Option<&Arc<Crs>>,
    ends: Ends<'_>,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let (Some(source), Some(target)) = (
        ends.source.and_then(geographic),
        ends.target.and_then(geographic),
    ) else {
        return Err(unsupported());
    };
    let in_target = reads_in_target(
        interpolation,
        ends,
        Criterion::EquivalentExceptAxisOrder,
        false,
    )?;
    inverted(writer, |writer| {
        swap(writer, source);
        Ok(())
    })?;
    let name = conversion.method().properties().name();
    inverted_if(writer, name.starts_with(INVERSE_OF), |writer| {
        push_height(writer, false);
        write_cart(source, writer)?;
        writer.add_step("xyzgridshift");
        writer.add_value("grids", grid);
        writer.add_value(
            "grid_ref",
            if in_target { "output_crs" } else { "input_crs" },
        );
        let read = if in_target { target } else { source };
        read.ellipsoid().write_proj_string(writer)?;
        write_inverse_cart(target, writer)?;
        push_height(writer, true);
        Ok(())
    })?;
    swap(writer, target);
    Ok(())
}

/// The velocity grid of a point motion between two epochs.
pub(super) fn velocity_file(conversion: &Conversion) -> Option<String> {
    file(conversion, 1050, "Point motion velocity grid file")
}

pub(super) fn epochs(source: Option<&Measure>, target: Option<&Measure>) -> Result<f64, CoreError> {
    let year = |epoch: Option<&Measure>| {
        epoch
            .map(|epoch| epoch.convert_to(&UnitOfMeasure::YEAR))
            .ok_or_else(unsupported)
    };
    let source = year(source)?;
    Ok(year(target)? - source)
}

pub(super) fn write_velocity_offsets(
    conversion: &Conversion,
    grid: &str,
    interpolation: Option<&Arc<Crs>>,
    ends: Ends<'_>,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let (Some(source), Some(target)) = (
        ends.source.and_then(geographic),
        ends.target.and_then(geographic),
    ) else {
        return Err(unsupported());
    };
    let elapsed = epochs(
        source.single_datum().anchor_epoch(),
        target.single_datum().anchor_epoch(),
    )?;
    let in_target = reads_in_target(interpolation, ends, Criterion::Equivalent, true)?;
    inverted(writer, |writer| {
        swap(writer, source);
        Ok(())
    })?;
    let push = source.coordinate_system().axes().len() == 2
        || target.coordinate_system().axes().len() == 2;
    let name = conversion.method().properties().name();
    inverted_if(writer, name.starts_with(INVERSE_OF), |writer| {
        if push {
            push_height(writer, false);
        }
        write_cart(source, writer)?;
        writer.add_step("deformation");
        writer.add_number("dt", elapsed);
        writer.add_value("grids", grid);
        let read = if in_target { target } else { source };
        read.ellipsoid().write_proj_string(writer)?;
        write_inverse_cart(target, writer)?;
        if push {
            push_height(writer, true);
        }
        Ok(())
    })?;
    swap(writer, target);
    Ok(())
}

pub(super) fn write_vertical_velocity(
    conversion: &Conversion,
    grid: &str,
    interpolation: Option<&Arc<Crs>>,
    ends: Ends<'_>,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let Some(read) = interpolation.and_then(|crs| geographic(crs)) else {
        return Err(unsupported());
    };
    let (Some(Crs::Vertical(source)), Some(Crs::Vertical(target))) = (ends.source, ends.target)
    else {
        return Err(unsupported());
    };
    let elapsed = epochs(
        source
            .datum()
            .as_datum()
            .and_then(|datum| datum.anchor_epoch()),
        target
            .datum()
            .as_datum()
            .and_then(|datum| datum.anchor_epoch()),
    )?;
    let name = conversion.method().properties().name();
    inverted_if(writer, name.starts_with(INVERSE_OF), |writer| {
        let horizontal = |writer: &mut ProjStringWriter, pop: bool| {
            writer.add_step(if pop { "pop" } else { "push" });
            writer.add_flag("v_1");
            writer.add_flag("v_2");
        };
        horizontal(writer, false);
        write_cart(read, writer)?;
        writer.add_step("deformation");
        writer.add_number("dt", elapsed);
        writer.add_value("grids", grid);
        read.ellipsoid().write_proj_string(writer)?;
        write_inverse_cart(read, writer)?;
        horizontal(writer, true);
        Ok(())
    })
}

pub(super) fn geoid_file(conversion: &Conversion) -> Option<String> {
    file(
        conversion,
        codes::PARAMETER_GEOID_CORRECTION_FILENAME,
        "Geoid (height correction) model file",
    )
}

/// Writes `vgridshift` between the unit conversions of a geographic CRS.
pub(super) fn write_geoid_grid(
    geodetic: &GeodeticCrs,
    writer: &mut ProjStringWriter,
    is_inverted: bool,
    write: impl FnOnce(&mut ProjStringWriter),
) -> Result<(), CoreError> {
    let swap_height_off = |writer: &mut ProjStringWriter| {
        writer.push_omit_z_unit();
        swap(writer, geodetic);
        writer.pop_omit_z_unit();
    };
    if !writer.omit_horizontal() {
        inverted(writer, |writer| {
            swap_height_off(writer);
            Ok(())
        })?;
    }
    inverted_if(writer, is_inverted, |writer| {
        write(writer);
        Ok(())
    })?;
    if !writer.omit_horizontal() {
        swap_height_off(writer);
    }
    Ok(())
}

pub(super) fn add_vertical_grid(writer: &mut ProjStringWriter, grid: &str, multiplier: f64) {
    writer.add_step("vgridshift");
    writer.add_value("grids", grid);
    writer.add_number("multiplier", multiplier);
}
