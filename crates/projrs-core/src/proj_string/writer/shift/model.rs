// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp

//! Shifts from a deformation model or a triangulation file.

use super::super::ProjStringExport;
use super::super::ProjStringWriter;
use super::super::linked::number;
use super::super::units::{write_axis_swap, write_unit_convert_and_axis_swap};
use super::grid::{file, velocity_file};
use super::{
    Ends, geodetic_source, geodetic_target, geographic, inverted, inverted_if, si, swap,
    unsupported,
};
use crate::conversion::Conversion;
use crate::conversion::Epochs;
use crate::crs::Crs;
use crate::crs::GeodeticCrs;
use crate::error::CoreError;
use crate::unit::UnitOfMeasure;

/// The New Zealand deformation model, with the coordinate epochs around it.
pub(super) fn write_deformation_model(
    model: &str,
    ends: Ends<'_>,
    is_inverse: bool,
    epochs: Epochs,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let (Some(source), Some(target)) = (
        ends.source.and_then(geographic),
        ends.target.and_then(geographic),
    ) else {
        return Err(unsupported());
    };
    inverted(writer, |writer| {
        swap(writer, source);
        Ok(())
    })?;
    let (source_year, target_year) = epochs.years();
    if source_year > 0.0 {
        super::write_epoch_set(writer, source_year);
    }
    // EPSG defines these in the other order than `+proj=defmodel`.
    inverted_if(writer, is_inverse, |writer| {
        inverted(writer, |writer| {
            writer.add_step("defmodel");
            writer.add_value("model", model);
            Ok(())
        })
    })?;
    if target_year > 0.0 {
        super::write_epoch_set(writer, target_year);
    }
    swap(writer, target);
    Ok(())
}

fn write_tin(writer: &mut ProjStringWriter, file: &str, is_inverse: bool) -> Result<(), CoreError> {
    inverted_if(writer, is_inverse, |writer| {
        writer.add_step("tinshift");
        writer.add_value("file", file);
        Ok(())
    })
}

pub(super) fn write_projected_tin(
    file: &str,
    ends: Ends<'_>,
    is_inverse: bool,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let (Some(Crs::Projected(source)), Some(Crs::Projected(target))) = (ends.source, ends.target)
    else {
        return Err(unsupported());
    };
    inverted(writer, |writer| {
        write_unit_convert_and_axis_swap(source.coordinate_system(), false, writer);
        Ok(())
    })?;
    write_tin(writer, file, is_inverse)?;
    write_unit_convert_and_axis_swap(target.coordinate_system(), false, writer);
    Ok(())
}

pub(super) fn write_geographic_tin(
    file: &str,
    ends: Ends<'_>,
    is_inverse: bool,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let in_degrees = |crs: &&GeodeticCrs| {
        crs.coordinate_system()
            .axes()
            .first()
            .is_some_and(|axis| *axis.unit() == UnitOfMeasure::DEGREE)
    };
    let part = |crs: Option<&'_ Crs>| crs.and_then(geographic).filter(in_degrees).cloned();
    let (Some(source), Some(target)) = (part(ends.source), part(ends.target)) else {
        return Err(unsupported());
    };
    inverted(writer, |writer| {
        write_axis_swap(source.coordinate_system(), writer);
        Ok(())
    })?;
    write_tin(writer, file, is_inverse)?;
    write_axis_swap(target.coordinate_system(), writer);
    Ok(())
}

pub(super) fn write_vertical_tin(
    file: &str,
    ends: Ends<'_>,
    is_inverse: bool,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let (Some(Crs::Vertical(_)), Some(Crs::Vertical(_))) = (ends.source, ends.target) else {
        return Err(unsupported());
    };
    write_tin(writer, file, is_inverse)
}

const SOURCE_EPOCH: i32 = 1068;
const TARGET_EPOCH: i32 = 1069;

/// The methods of the Nordic transformations, on geocentric coordinates.
pub(super) fn write_nordic(
    conversion: &Conversion,
    code: i32,
    ends: Ends<'_>,
    is_inverse: bool,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let (Some(source_crs), Some(target_crs)) = (ends.source, ends.target) else {
        return Err(unsupported());
    };
    let geocentric = |crs: &Crs| match crs {
        Crs::Geodetic(crs) if crs.is_geocentric() => Some(crs.ellipsoid().clone()),
        _ => None,
    };
    let (Some(ellipsoid), Some(_)) = (geocentric(source_crs), geocentric(target_crs)) else {
        return Err(unsupported());
    };
    let Some(velocities) = velocity_file(conversion) else {
        return Err(unsupported());
    };
    let year = |code: i32| {
        conversion
            .measure(code)
            .map(|measure| measure.convert_to(&UnitOfMeasure::YEAR))
    };
    let (from, to) = (year(SOURCE_EPOCH), year(TARGET_EPOCH));
    let Some(to) = to else {
        return Err(unsupported());
    };
    inverted_if(writer, is_inverse, |writer| {
        geodetic_source(source_crs, false, writer)?;
        match code {
            1143 => {
                writer.add_step("helmert");
                for (key, parameter) in [("x", 8605), ("y", 8606), ("z", 8607)] {
                    writer.add_number(key, si(conversion, parameter));
                }
                let arc_second = UnitOfMeasure::ARC_SECOND;
                for (key, parameter) in [("rx", 8608), ("ry", 8609), ("rz", 8610)] {
                    writer.add_number(key, number(conversion, parameter, &arc_second));
                }
                let scale = UnitOfMeasure::PARTS_PER_MILLION;
                writer.add_number("s", number(conversion, 8611, &scale));
                writer.add_value("convention", "position_vector");
                writer.add_step("deformation");
                match from {
                    Some(from) => writer.add_number("dt", to - from),
                    None => writer.add_number("t_epoch", to),
                }
                writer.add_value("grids", &velocities);
                ellipsoid.write_proj_string(writer)?;
            }
            1144 => {
                if from.is_some() {
                    return Err(unsupported());
                }
                inverted(writer, |writer| {
                    writer.add_step("deformation");
                    writer.add_number("t_epoch", to);
                    writer.add_value("grids", &velocities);
                    ellipsoid.write_proj_string(writer)
                })?;
            }
            _ => {
                let (Some(from), Some(shifts)) =
                    (from, file(conversion, 8727, "Geocentric translation file"))
                else {
                    return Err(unsupported());
                };
                writer.add_step("xyzgridshift");
                writer.add_value("grids", &shifts);
                writer.add_step("deformation");
                writer.add_number("dt", to - from);
                writer.add_value("grids", &velocities);
                ellipsoid.write_proj_string(writer)?;
            }
        }
        geodetic_target(target_crs, false, writer)
    })
}
