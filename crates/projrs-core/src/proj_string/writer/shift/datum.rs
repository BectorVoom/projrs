// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp
// Upstream: PROJ/src/iso19111/operation/transformation.cpp

//! Offsets, Helmert and Molodensky transformations.

use super::super::ProjStringExport;
use super::super::ProjStringWriter;
use super::super::linked::number;
use super::{
    EASTING_OFFSET, Ends, LATITUDE_OFFSET, LONGITUDE_OFFSET, NORTHING_OFFSET, VERTICAL_OFFSET,
    geodetic_source, geodetic_target, geographic, inverted, si, swap, unsupported, vertical_parts,
    write_height_unit,
};
use crate::conversion::Conversion;
use crate::conversion::Epochs;
use crate::conversion::codes;
use crate::crs::Crs;
use crate::crs::GeodeticCrs;
use crate::error::CoreError;
use crate::unit::UnitOfMeasure;

/// The kind of a Helmert transformation.
pub(super) struct Helmert {
    rotates: bool,
    has_rates: bool,
    is_position_vector: bool,
    is_full_matrix: bool,
}

pub(super) fn helmert_kind(conversion: &Conversion) -> Option<Helmert> {
    let code = conversion.method().epsg_code().unwrap_or(0);
    let name = conversion.method().properties().name().to_ascii_lowercase();
    let count = conversion.values().len();
    let is_timed = name.contains("time-dependent") || name.contains("time dependent");
    let is_position_vector = name.contains("position vector") || name.contains("pv");
    let is_coordinate_frame = name.contains("coordinate frame") || name.contains("cf");
    let kind = |rotates, has_rates, is_position_vector| Helmert {
        rotates,
        has_rates,
        is_position_vector,
        is_full_matrix: false,
    };
    Some(if matches!(code, 1132 | 1133 | 1140) {
        Helmert {
            is_full_matrix: true,
            ..kind(true, false, false)
        }
    } else if (count == 7 && is_coordinate_frame && !is_timed)
        || matches!(code, 1032 | 9607 | 1038 | 1149)
    {
        kind(true, false, false)
    } else if (count == 15 && is_coordinate_frame && is_timed) || matches!(code, 1056..=1058) {
        kind(true, true, false)
    } else if (count == 7 && is_position_vector && !is_timed) || matches!(code, 1033 | 9606 | 1037)
    {
        kind(true, false, true)
    } else if (count == 15 && is_position_vector && is_timed) || matches!(code, 1053..=1055) {
        kind(true, true, true)
    } else if (count == 3 && name.contains("geocentric translations"))
        || matches!(code, 1031 | 9603 | 1035)
    {
        kind(false, false, true)
    } else {
        return None;
    })
}

/// The seven values of a Helmert or Molodensky-Badekas step.
pub(super) fn write_seven(conversion: &Conversion, writer: &mut ProjStringWriter) {
    for (name, code) in [
        ("rx", codes::PARAMETER_X_AXIS_ROTATION),
        ("ry", codes::PARAMETER_Y_AXIS_ROTATION),
        ("rz", codes::PARAMETER_Z_AXIS_ROTATION),
    ] {
        writer.add_number(name, number(conversion, code, &UnitOfMeasure::ARC_SECOND));
    }
    writer.add_number(
        "s",
        number(
            conversion,
            codes::PARAMETER_SCALE_DIFFERENCE,
            &UnitOfMeasure::PARTS_PER_MILLION,
        ),
    );
}

pub(super) fn write_translation(conversion: &Conversion, writer: &mut ProjStringWriter) {
    for (name, code) in [
        ("x", codes::PARAMETER_X_AXIS_TRANSLATION),
        ("y", codes::PARAMETER_Y_AXIS_TRANSLATION),
        ("z", codes::PARAMETER_Z_AXIS_TRANSLATION),
    ] {
        writer.add_number(name, si(conversion, code));
    }
}

/// The rates of a time-dependent transformation, with the EPSG codes of the
/// parameters and their unit of time.
pub(super) fn write_rates(conversion: &Conversion, writer: &mut ProjStringWriter) {
    for (name, code, unit) in [
        ("dx", 1040, UnitOfMeasure::METRE_PER_YEAR),
        ("dy", 1041, UnitOfMeasure::METRE_PER_YEAR),
        ("dz", 1042, UnitOfMeasure::METRE_PER_YEAR),
        ("drx", 1043, UnitOfMeasure::ARC_SECOND_PER_YEAR),
        ("dry", 1044, UnitOfMeasure::ARC_SECOND_PER_YEAR),
        ("drz", 1045, UnitOfMeasure::ARC_SECOND_PER_YEAR),
        ("ds", 1046, UnitOfMeasure::PPM_PER_YEAR),
        ("t_epoch", 1047, UnitOfMeasure::YEAR),
    ] {
        writer.add_number(name, number(conversion, code, &unit));
    }
}

pub(super) fn is_two_dimensional(geodetic: Option<&GeodeticCrs>) -> bool {
    geodetic.is_some_and(|crs| crs.coordinate_system().axes().len() == 2)
}

pub(super) fn write_helmert(
    conversion: &Conversion,
    kind: &Helmert,
    ends: Ends<'_>,
    epochs: Epochs,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let source = ends.source.and_then(geographic);
    let target = ends.target.and_then(geographic);
    let is_compound = |crs: Option<&Crs>| matches!(crs, Some(Crs::Compound(_)));
    let source_is_compound = is_compound(ends.source);
    let target_is_compound = is_compound(ends.target);
    let is_three = |crs: Option<&GeodeticCrs>| crs.is_some() && !is_two_dimensional(crs);
    let push = (is_two_dimensional(source)
        || is_two_dimensional(target)
        || source_is_compound
        || target_is_compound)
        && !(is_three(source) && target_is_compound)
        && !(is_three(target) && source_is_compound);
    if let Some(crs) = ends.source {
        geodetic_source(crs, push, writer)?;
    }
    let (source_year, target_year) = epochs.years();
    if source_year > 0.0 {
        super::write_epoch_set(writer, source_year);
    }
    writer.add_step("helmert");
    if kind.is_full_matrix {
        writer.add_flag("exact");
    }
    write_translation(conversion, writer);
    if kind.rotates {
        write_seven(conversion, writer);
        if kind.has_rates {
            write_rates(conversion, writer);
        }
        let convention = if kind.is_position_vector {
            "position_vector"
        } else {
            "coordinate_frame"
        };
        writer.add_value("convention", convention);
    }
    if target_year > 0.0 {
        super::write_epoch_set(writer, target_year);
    }
    if let Some(crs) = ends.target {
        geodetic_target(crs, push, writer)?;
    }
    Ok(())
}

pub(super) fn write_molodensky_badekas(
    conversion: &Conversion,
    code: i32,
    ends: Ends<'_>,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let name = conversion.method().properties().name().to_ascii_lowercase();
    let is_position_vector =
        name.contains("position vector") || name.contains("pv") || matches!(code, 1061..=1063);
    let push = matches!(code, 1063 | 9636);
    if let Some(crs) = ends.source {
        geodetic_source(crs, push, writer)?;
    }
    writer.add_step("molobadekas");
    write_translation(conversion, writer);
    write_seven(conversion, writer);
    for (name, code) in [("px", 8617), ("py", 8618), ("pz", 8667)] {
        writer.add_number(name, si(conversion, code));
    }
    writer.add_value(
        "convention",
        if is_position_vector {
            "position_vector"
        } else {
            "coordinate_frame"
        },
    );
    if let Some(crs) = ends.target {
        geodetic_target(crs, push, writer)?;
    }
    Ok(())
}

pub(super) fn write_molodensky(
    conversion: &Conversion,
    code: i32,
    ends: Ends<'_>,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let (Some(source), Some(target)) = (
        ends.source.and_then(geographic),
        ends.target.and_then(geographic),
    ) else {
        return Err(unsupported());
    };
    inverted(writer, |writer| source.write_proj_string(writer))?;
    writer.add_step("molodensky");
    source.ellipsoid().write_proj_string(writer)?;
    for (name, code) in [
        ("dx", codes::PARAMETER_X_AXIS_TRANSLATION),
        ("dy", codes::PARAMETER_Y_AXIS_TRANSLATION),
        ("dz", codes::PARAMETER_Z_AXIS_TRANSLATION),
        ("da", 8654),
        ("df", 8655),
    ] {
        writer.add_number(name, si(conversion, code));
    }
    if code == 9605 || conversion.method().properties().name().contains("Abridged") {
        writer.add_flag("abridged");
    }
    target.write_proj_string(writer)
}

/// Offsets of latitude, longitude, and maybe height. `height` is the code of
/// the height parameter.
pub(super) fn write_offsets(
    conversion: &Conversion,
    height: Option<i32>,
    source: &GeodeticCrs,
    target: &GeodeticCrs,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let latitude = number(conversion, LATITUDE_OFFSET, &UnitOfMeasure::ARC_SECOND);
    let longitude = number(conversion, LONGITUDE_OFFSET, &UnitOfMeasure::ARC_SECOND);
    let up = height.map(|code| si(conversion, code));
    inverted(writer, |writer| {
        swap(writer, source);
        Ok(())
    })?;
    if latitude != 0.0 || longitude != 0.0 || up.is_some_and(|up| up != 0.0) {
        writer.add_step("geogoffset");
        writer.add_number("dlat", latitude);
        writer.add_number("dlon", longitude);
        if let Some(up) = up {
            writer.add_number("dh", up);
        }
    }
    swap(writer, target);
    Ok(())
}

pub(super) fn write_grid_offsets(
    conversion: &Conversion,
    ends: Ends<'_>,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let easting = number(conversion, EASTING_OFFSET, &UnitOfMeasure::METRE);
    let northing = number(conversion, NORTHING_OFFSET, &UnitOfMeasure::METRE);
    let system = |crs: Option<&Crs>| match crs {
        Some(Crs::Projected(crs)) => Ok(crs.coordinate_system().clone()),
        Some(Crs::Engineering(crs))
            if crs
                .coordinate_system()
                .axes()
                .first()
                .is_some_and(|axis| axis.unit().is_equivalent_to(&UnitOfMeasure::METRE)) =>
        {
            Ok(crs.coordinate_system().clone())
        }
        _ => Err(unsupported()),
    };
    let source = system(ends.source)?;
    let target = system(ends.target)?;
    inverted(writer, |writer| {
        super::super::units::write_unit_convert_and_axis_swap(&source, false, writer);
        Ok(())
    })?;
    if easting != 0.0 || northing != 0.0 {
        writer.add_step("affine");
        writer.add_number("xoff", easting);
        writer.add_number("yoff", northing);
    }
    super::super::units::write_unit_convert_and_axis_swap(&target, false, writer);
    Ok(())
}

pub(super) fn write_vertical_offset(
    conversion: &Conversion,
    code: i32,
    ends: Ends<'_>,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let (source, target) = vertical_parts(ends);
    let (Some(Crs::Vertical(source)), Some(Crs::Vertical(target))) = (source, target) else {
        return Err(unsupported());
    };
    inverted(writer, |writer| {
        write_height_unit(source, writer);
        Ok(())
    })?;
    let height = si(conversion, VERTICAL_OFFSET);
    if code == codes::METHOD_VERTICAL_OFFSET_AND_SLOPE {
        writer.add_step("vertoffset");
        for (name, code, unit) in [
            ("lat_0", 8617, UnitOfMeasure::DEGREE),
            ("lon_0", 8618, UnitOfMeasure::DEGREE),
        ] {
            writer.add_number(name, number(conversion, code, &unit));
        }
        writer.add_number("dh", height);
        for (name, code) in [("slope_lat", 8730), ("slope_lon", 8731)] {
            writer.add_number(name, number(conversion, code, &UnitOfMeasure::ARC_SECOND));
        }
    } else if height != 0.0 {
        writer.add_step("geogoffset");
        writer.add_number("dh", height);
    }
    write_height_unit(target, writer);
    Ok(())
}
