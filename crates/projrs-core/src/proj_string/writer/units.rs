// Upstream: PROJ/src/iso19111/crs.cpp

//! The unit conversions and axis swaps of a PROJ string.

use super::ProjStringWriter;
use crate::coordinate_system::{Axis, AxisDirection, CoordinateSystem};
use crate::crs::GeodeticCrs;
use crate::error::{CoreError, ExportProblem};
use crate::unit::UnitOfMeasure;

/// Writes the unit conversion of a geocentric CRS.
pub(super) fn write_geocentric_unit_conversion(
    geodetic: &GeodeticCrs,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let axes = geodetic.coordinate_system().axes();
    let Some(first) = axes.first() else {
        return Ok(());
    };
    let unit = first.unit();
    if !unit.is_equivalent_to(&UnitOfMeasure::METRE) {
        if writer.is_crs_export() {
            return Err(ExportProblem::UnsupportedCrs.into());
        }
        writer.add_step("unitconvert");
        writer.add_value("xy_in", "m");
        writer.add_value("z_in", "m");
        write_unit_name_or_factor("xy_out", unit, writer);
        write_unit_name_or_factor("z_out", unit, writer);
        return Ok(());
    }
    if writer.is_crs_export() {
        writer.add_value("units", "m");
    }
    Ok(())
}

/// Writes a unit by name, or its factor to SI.
pub(super) fn write_unit_name_or_factor(
    name: &str,
    unit: &UnitOfMeasure,
    writer: &mut ProjStringWriter,
) {
    if let Some(proj_name) = unit.proj_name() {
        writer.add_value(name, proj_name);
    } else {
        writer.add_number(name, unit.conversion_to_si());
    }
}

/// Writes the angular conversion and axis swap of a geodetic CRS.
pub(super) fn write_angular_unit_convert_and_axis_swap(
    geodetic: &GeodeticCrs,
    writer: &mut ProjStringWriter,
) {
    writer.add_step("unitconvert");
    writer.add_value("xy_in", "rad");
    if geodetic.coordinate_system().axes().len() == 3 && !writer.omit_z_unit() {
        writer.add_value("z_in", "m");
    }
    if let Some(unit) = geodetic
        .coordinate_system()
        .axes()
        .first()
        .map(|axis| axis.unit())
    {
        write_unit_name_or_factor("xy_out", unit, writer);
    }
    if geodetic.coordinate_system().axes().len() == 3
        && !writer.omit_z_unit()
        && let Some(unit) = geodetic
            .coordinate_system()
            .axes()
            .get(2)
            .map(|axis| axis.unit())
    {
        write_unit_name_or_factor("z_out", unit, writer);
    }
    write_axis_swap(geodetic.coordinate_system(), writer);
}

/// Writes the axis swap of the first two axes.
pub(super) fn write_axis_swap(system: &CoordinateSystem, writer: &mut ProjStringWriter) {
    let axes = system.axes();
    if axes.len() < 2 {
        return;
    }
    let mut order = [None, None];
    for (index, axis) in axes.iter().take(2).enumerate() {
        order[index] = match axis.direction() {
            AxisDirection::West => Some("-1"),
            AxisDirection::East => Some("1"),
            AxisDirection::South => Some("-2"),
            AxisDirection::North => Some("2"),
            _ => None,
        };
    }
    if order[0].is_some_and(|first| first != "1" || order[1] != Some("2"))
        && let [Some(first), Some(second)] = order
    {
        writer.add_step("axisswap");
        writer.add_value("order", &format!("{first},{second}"));
    }
}

/// Writes the unit conversion and axis swap of a projected CRS.
pub(super) fn write_unit_convert_and_axis_swap(
    system: &CoordinateSystem,
    axis_spec_found: bool,
    writer: &mut ProjStringWriter,
) {
    let axes = system.axes();
    if axes.is_empty() {
        return;
    }
    let unit = axes[0].unit();
    let z_unit = if axes.len() == 3 {
        Some(axes[2].unit())
    } else {
        None
    };
    let is_metre = unit.is_equivalent_to(&UnitOfMeasure::METRE)
        && z_unit.is_none_or(|z| z.is_equivalent_to(&UnitOfMeasure::METRE));
    if !is_metre {
        if !writer.is_crs_export() {
            writer.add_step("unitconvert");
            writer.add_value("xy_in", "m");
            if z_unit.is_some() {
                writer.add_value("z_in", "m");
            }
            write_unit_name_or_factor("xy_out", unit, writer);
            if let Some(z) = z_unit {
                write_unit_name_or_factor("z_out", z, writer);
            }
        } else if let Some(name) = unit.proj_name() {
            writer.add_value("units", name);
        } else {
            writer.add_number("to_meter", unit.conversion_to_si());
        }
    } else if writer.is_crs_export() && !writer.legacy_context() {
        writer.add_value("units", "m");
    }
    if axis_spec_found || (writer.is_crs_export() && !writer.legacy_context()) {
        return;
    }
    if axes.len() < 2 {
        return;
    }
    let east_north =
        axes[0].direction() == AxisDirection::East && axes[1].direction() == AxisDirection::North;
    let (mut first, mut second) = (None, None);
    for (index, axis) in axes.iter().take(2).enumerate() {
        let order = match axis.direction() {
            AxisDirection::West => Some("-1"),
            AxisDirection::East => Some("1"),
            AxisDirection::South => Some("-2"),
            AxisDirection::North => Some("2"),
            _ => None,
        };
        if index == 0 {
            first = order;
        } else {
            second = order;
        }
    }
    if !east_north {
        if axes[0].direction() != axes[1].direction() {
            if let (Some(first), Some(second)) = (first, second) {
                writer.add_step("axisswap");
                writer.add_value("order", &format!("{first},{second}"));
            }
        } else if is_south_north_named(axes) {
            writer.add_step("axisswap");
            writer.add_value("order", "2,1");
        }
    }
}

/// Returns whether axes called northing and easting point south.
pub(super) fn is_south_north_named(axes: &[Axis]) -> bool {
    if axes.len() < 2 {
        return false;
    }
    let both_south =
        axes[0].direction() == AxisDirection::South && axes[1].direction() == AxisDirection::South;
    let both_north =
        axes[0].direction() == AxisDirection::North && axes[1].direction() == AxisDirection::North;
    (both_south || both_north)
        && axes[0]
            .properties()
            .name()
            .to_lowercase()
            .starts_with("northing")
        && axes[1]
            .properties()
            .name()
            .to_lowercase()
            .starts_with("easting")
}
