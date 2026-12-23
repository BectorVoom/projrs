// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp

//! The fallback that writes a [`Conversion`] without a projection method.

use super::linked::{
    number, number_si, vertical_unit_factor, write_axis_reversal_units, write_change_vertical_unit,
};
use super::{ProjConvention, ProjStringExport, ProjStringWriter};
use crate::conversion::{Conversion, Transformation, codes};
use crate::crs::{Crs, GeodeticCrs};
use crate::error::{CoreError, ExportProblem};
use crate::float_math;
use crate::unit::UnitOfMeasure;

// A transformation takes only this path upstream, never the projection one.
impl ProjStringExport for Transformation {
    fn write_proj_string(&self, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
        if writer.convention() == ProjConvention::Proj4 {
            return Err(ExportProblem::UnsupportedConversion.into());
        }
        let source = Some(self.source_crs().as_ref());
        let target = Some(self.target_crs().as_ref());
        match write_generic(self.operation(), writer, source, target) {
            Err(CoreError::CannotExport {
                problem: ExportProblem::UnsupportedConversion,
            }) => {
                let interpolation = self.interpolation_crs();
                if super::shift::write_shift(
                    self.operation(),
                    writer,
                    source,
                    target,
                    interpolation,
                    self.epochs(),
                )? {
                    Ok(())
                } else {
                    Err(ExportProblem::UnsupportedConversion.into())
                }
            }
            other => other,
        }
    }
}

/// Writes a conversion that no projection method covers, such as an affine
/// one. Shifts are left to the caller, which gets
/// [`ExportProblem::UnsupportedConversion`].
pub(super) fn write_generic(
    conversion: &Conversion,
    writer: &mut ProjStringWriter,
    source: Option<&Crs>,
    target: Option<&Crs>,
) -> Result<(), CoreError> {
    let method = conversion.method();
    let code = method.epsg_code();
    if code == Some(codes::METHOD_AFFINE_PARAMETRIC_TRANSFORMATION) {
        write_affine(conversion, writer);
        return Ok(());
    }
    if method.properties().name() == "3D Affine parametric transformation" {
        write_affine_3d(conversion, writer);
        return Ok(());
    }
    if code == Some(codes::METHOD_SIMILARITY_TRANSFORMATION) {
        write_similarity(conversion, writer);
        return Ok(());
    }
    if code == Some(codes::METHOD_SEISMIC_BIN_GRID_I_EQ_J_PLUS_90)
        || code == Some(codes::METHOD_SEISMIC_BIN_GRID_I_EQ_J_MINUS_90)
    {
        write_seismic(conversion, code, writer, source)?;
        return Ok(());
    }
    if code == Some(codes::METHOD_AXIS_ORDER_REVERSAL_2D)
        || code == Some(codes::METHOD_AXIS_ORDER_REVERSAL_3D)
    {
        writer.add_step("axisswap");
        writer.add_value("order", "2,1");
        if let (Some(Crs::Geodetic(before)), Some(Crs::Geodetic(after))) = (source, target)
            && before.is_geographic()
            && after.is_geographic()
        {
            write_axis_reversal_units(before, after, writer);
        }
        return Ok(());
    }
    if code == Some(codes::METHOD_GEOGRAPHIC_GEOCENTRIC) {
        write_geographic_geocentric(writer, source, target)?;
        return Ok(());
    }
    if code == Some(codes::METHOD_CHANGE_VERTICAL_UNIT) {
        let factor = vertical_unit_factor(conversion, source, target)?;
        write_change_vertical_unit(writer, factor);
        return Ok(());
    }
    if code == Some(codes::METHOD_HEIGHT_DEPTH_REVERSAL) {
        writer.add_step("axisswap");
        writer.add_value("order", "1,2,-3");
        return Ok(());
    }
    if let Some(text) = method
        .properties()
        .name()
        .strip_prefix("PROJ-based operation method: ")
    {
        let parsed = crate::proj_string::ProjString::parse(text)
            .map_err(|_| ExportProblem::UnsupportedConversion)?;
        writer.ingest(&parsed);
        return Ok(());
    }
    Err(ExportProblem::UnsupportedConversion.into())
}

/// The raw value of a parameter, or 0 when it is missing.
fn raw(conversion: &Conversion, code: i32) -> f64 {
    conversion
        .measure(code)
        .map(|measure| measure.value())
        .unwrap_or(0.0)
}

/// The raw value of a parameter looked up by name, or 0 when it is missing.
fn raw_named(conversion: &Conversion, name: &str) -> f64 {
    conversion
        .value_by_name(name)
        .and_then(|value| value.as_measure())
        .map(|measure| measure.value())
        .unwrap_or(0.0)
}

/// Writes a two-dimensional affine conversion.
fn write_affine(conversion: &Conversion, writer: &mut ProjStringWriter) {
    writer.add_step("affine");
    writer.add_number("xoff", raw(conversion, codes::PARAMETER_A0));
    writer.add_number("s11", raw(conversion, codes::PARAMETER_A1));
    writer.add_number("s12", raw(conversion, codes::PARAMETER_A2));
    writer.add_number("yoff", raw(conversion, codes::PARAMETER_B0));
    writer.add_number("s21", raw(conversion, codes::PARAMETER_B1));
    writer.add_number("s22", raw(conversion, codes::PARAMETER_B2));
}

/// Writes a three-dimensional affine conversion.
fn write_affine_3d(conversion: &Conversion, writer: &mut ProjStringWriter) {
    writer.add_step("affine");
    writer.add_number("xoff", raw(conversion, codes::PARAMETER_A0));
    writer.add_number("s11", raw(conversion, codes::PARAMETER_A1));
    writer.add_number("s12", raw(conversion, codes::PARAMETER_A2));
    writer.add_number("s13", raw_named(conversion, "A3"));
    writer.add_number("yoff", raw(conversion, codes::PARAMETER_B0));
    writer.add_number("s21", raw(conversion, codes::PARAMETER_B1));
    writer.add_number("s22", raw(conversion, codes::PARAMETER_B2));
    writer.add_number("s23", raw_named(conversion, "B3"));
    writer.add_number("zoff", raw_named(conversion, "C0"));
    writer.add_number("s31", raw_named(conversion, "C1"));
    writer.add_number("s32", raw_named(conversion, "C2"));
    writer.add_number("s33", raw_named(conversion, "C3"));
}

/// Writes a similarity transformation.
fn write_similarity(conversion: &Conversion, writer: &mut ProjStringWriter) {
    let across = raw(
        conversion,
        codes::PARAMETER_ORDINATE_1_EVAL_POINT_TARGET_CRS,
    );
    let down = raw(
        conversion,
        codes::PARAMETER_ORDINATE_2_EVAL_POINT_TARGET_CRS,
    );
    let scale = raw(
        conversion,
        codes::PARAMETER_SCALE_FACTOR_FOR_SOURCE_CRS_AXES,
    );
    let angle = conversion
        .value(codes::PARAMETER_ROTATION_ANGLE_OF_SOURCE_CRS_AXES)
        .and_then(|value| value.as_measure())
        .map(|measure| measure.convert_to(&UnitOfMeasure::RADIAN))
        .unwrap_or(0.0);
    writer.add_step("affine");
    writer.add_number("xoff", across);
    writer.add_number("s11", scale * float_math::cos(angle));
    writer.add_number("s12", scale * float_math::sin(angle));
    writer.add_number("yoff", down);
    writer.add_number("s21", -scale * float_math::sin(angle));
    writer.add_number("s22", scale * float_math::cos(angle));
}

/// Writes a seismic bin grid operation as an affine step.
fn write_seismic(
    conversion: &Conversion,
    code: Option<i32>,
    writer: &mut ProjStringWriter,
    source: Option<&Crs>,
) -> Result<(), CoreError> {
    let first = number_si(conversion, codes::PARAMETER_BIN_GRID_ORIGIN_I);
    let second = number_si(conversion, codes::PARAMETER_BIN_GRID_ORIGIN_J);
    let east = number(
        conversion,
        codes::PARAMETER_BIN_GRID_ORIGIN_EASTING,
        &UnitOfMeasure::METRE,
    );
    let north = number(
        conversion,
        codes::PARAMETER_BIN_GRID_ORIGIN_NORTHING,
        &UnitOfMeasure::METRE,
    );
    let scale = number_si(conversion, codes::PARAMETER_SCALE_FACTOR_OF_BIN_GRID);
    let across = number(
        conversion,
        codes::PARAMETER_BIN_WIDTH_ON_I_AXIS,
        &UnitOfMeasure::METRE,
    );
    let down = number(
        conversion,
        codes::PARAMETER_BIN_WIDTH_ON_J_AXIS,
        &UnitOfMeasure::METRE,
    );
    let bearing = conversion
        .value(codes::PARAMETER_MAP_GRID_BEARING_OF_BIN_GRID_J_AXIS)
        .and_then(|value| value.as_measure())
        .map(|measure| measure.convert_to(&UnitOfMeasure::RADIAN))
        .unwrap_or(0.0);
    let step_i = number_si(conversion, codes::PARAMETER_BIN_NODE_INCREMENT_ON_I_AXIS);
    let step_j = number_si(conversion, codes::PARAMETER_BIN_NODE_INCREMENT_ON_J_AXIS);
    if scale == 0.0 || across == 0.0 || down == 0.0 {
        return Err(ExportProblem::UnsupportedConversion.into());
    }
    let unit_i = step_i / (scale * across);
    let unit_j = step_j / (scale * down);
    let sign = if code == Some(codes::METHOD_SEISMIC_BIN_GRID_I_EQ_J_PLUS_90) {
        1.0
    } else {
        -1.0
    };
    let across_east = sign * unit_i * float_math::cos(bearing);
    let across_north = -sign * unit_i * float_math::sin(bearing);
    let down_east = unit_j * float_math::sin(bearing);
    let down_north = unit_j * float_math::cos(bearing);
    let easting = first - (across_east * east + across_north * north);
    let northing = second - (down_east * east + down_north * north);
    if let Some(Crs::Projected(projected)) = source {
        writer.start_inversion();
        super::units::write_unit_convert_and_axis_swap(
            projected.coordinate_system(),
            false,
            writer,
        );
        writer.stop_inversion();
    }
    writer.add_step("affine");
    writer.add_number("xoff", easting);
    writer.add_number("s11", across_east);
    writer.add_number("s12", across_north);
    writer.add_number("yoff", northing);
    writer.add_number("s21", down_east);
    writer.add_number("s22", down_north);
    Ok(())
}

/// Writes a conversion between geographic and geocentric coordinates.
fn write_geographic_geocentric(
    writer: &mut ProjStringWriter,
    source: Option<&Crs>,
    target: Option<&Crs>,
) -> Result<(), CoreError> {
    fn geodetic(crs: Option<&Crs>) -> Option<&GeodeticCrs> {
        match crs? {
            Crs::Geodetic(geodetic) => Some(geodetic),
            Crs::Compound(compound) => match compound.components().first()?.as_ref() {
                Crs::Geodetic(geodetic) => Some(geodetic),
                _ => None,
            },
            _ => None,
        }
    }
    let (Some(before), Some(after)) = (geodetic(source), geodetic(target)) else {
        return Err(ExportProblem::UnsupportedConversion.into());
    };
    let before_is_geocentric = before.is_geocentric();
    let before_is_geographic = before.is_geographic();
    let after_is_geocentric = after.is_geocentric();
    let after_is_geographic = after.is_geographic();
    if (before_is_geocentric && after_is_geographic)
        || (before_is_geographic && after_is_geocentric)
    {
        writer.start_inversion();
        before.write_proj_string(writer)?;
        writer.stop_inversion();
        after.write_proj_string(writer)?;
        return Ok(());
    }
    Err(ExportProblem::UnsupportedConversion.into())
}
