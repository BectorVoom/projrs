// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp

//! Point motions: a velocity grid between two coordinate epochs.

use super::super::{ProjConvention, ProjStringExport, ProjStringWriter};
use super::{geographic, inverted, unsupported, write_cart, write_inverse_cart};
use crate::conversion::{
    Transformation, is_point_motion_method, missing_source_epoch, missing_target_epoch,
    missing_velocity_grid, proj4_point_motion, velocity_grid_file,
};
use crate::coordinate_metadata::rounded_epoch;
use crate::error::CoreError;

/// Writes a point motion as a pipeline, as upstream does: the source CRS
/// backwards, a `set` step, a `deformation` step, another `set` step, and the
/// source CRS forwards.
///
/// # Errors
/// Returns an error for a PROJ.4 string, a missing epoch, a missing velocity
/// grid, or a method without a PROJ string form.
pub(crate) fn write_point_motion(
    transformation: &Transformation,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    if writer.convention() == ProjConvention::Proj4 {
        return Err(proj4_point_motion());
    }
    let conversion = transformation.operation();
    if !is_point_motion_method(conversion.method().epsg_code()) {
        return Err(unsupported());
    }
    let epochs = transformation.epochs();
    let source_year = rounded_epoch(epochs.source.ok_or_else(missing_source_epoch)?);
    let target_year = rounded_epoch(epochs.target.ok_or_else(missing_target_epoch)?);
    let Some(source) = geographic(transformation.source_crs().as_ref()) else {
        return Err(CoreError::InvalidOperation {
            reason: "a point motion needs a geodetic source CRS",
        });
    };
    let grid = velocity_grid_file(conversion).ok_or_else(missing_velocity_grid)?;
    if !source.is_geocentric() {
        inverted(writer, |writer| {
            source.write_proj_string(writer)?;
            Ok(())
        })?;
        // `cart` writes the ellipsoid of the CRS too.
        write_cart(source, writer)?;
    } else {
        inverted(writer, |writer| {
            super::super::units::write_geocentric_unit_conversion(source, writer)?;
            Ok(())
        })?;
    }
    writer.add_step("set");
    writer.add_number("v_4", source_year);
    writer.add_flag("omit_fwd");
    writer.add_step("deformation");
    writer.add_number("dt", target_year - source_year);
    writer.add_value("grids", &grid);
    source.ellipsoid().write_proj_string(writer)?;
    writer.add_step("set");
    writer.add_number("v_4", target_year);
    writer.add_flag("omit_inv");
    if !source.is_geocentric() {
        write_inverse_cart(source, writer)?;
        source.write_proj_string(writer)?;
    } else {
        super::super::units::write_geocentric_unit_conversion(source, writer)?;
    }
    Ok(())
}
