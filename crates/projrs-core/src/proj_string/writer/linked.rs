// Upstream: PROJ/src/iso19111/operation/conversion.cpp
// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp
// Upstream: PROJ/src/iso19111/operation/transformation.cpp

//! The linkage of a [`Conversion`] with its source and target CRSs.

use super::units::write_unit_name_or_factor;
use super::{ProjStringExport, ProjStringWriter};
use crate::conversion::{Conversion, codes};
use crate::crs::{Crs, GeodeticCrs, ProjectedCrs};
use crate::error::{CoreError, ExportProblem};
use crate::unit::{Measure, UnitKind, UnitOfMeasure};

/// The value of a parameter in a unit, or 0 when it is missing.
pub(super) fn number(conversion: &Conversion, code: i32, unit: &UnitOfMeasure) -> f64 {
    conversion
        .value(code)
        .and_then(|value| value.as_measure())
        .map(|measure| measure.convert_to(unit))
        .unwrap_or(0.0)
}

/// The SI value of a parameter, or 0 when it is missing.
pub(super) fn number_si(conversion: &Conversion, code: i32) -> f64 {
    conversion
        .value(code)
        .and_then(|value| value.as_measure())
        .map(Measure::si_value)
        .unwrap_or(0.0)
}

/// The value of a parameter looked up by code, then by name.
pub(super) fn mapped_value<'a>(
    conversion: &'a Conversion,
    code: i32,
    wkt2_name: &str,
) -> Option<&'a Measure> {
    if code != 0
        && let Some(measure) = conversion.measure(code)
    {
        return Some(measure);
    }
    conversion.value_by_name(wkt2_name)?.as_measure()
}

/// The value of a parameter looked up by name only.
pub(super) fn named_measure<'a>(conversion: &'a Conversion, name: &str) -> Option<&'a Measure> {
    conversion.value_by_name(name)?.as_measure()
}

/// The value of an ESRI-style parameter looked up by name, in a unit.
pub(super) fn named_number(conversion: &Conversion, name: &str, unit: &UnitOfMeasure) -> f64 {
    named_measure(conversion, name)
        .map(|measure| measure.convert_to(unit))
        .unwrap_or(0.0)
}

/// The horizontal CRS that the source modifiers undo: the source itself, or
/// its first component with a bound base, inside a compound CRS.
fn horizontal_source(source: Option<&Crs>) -> Option<&Crs> {
    let mut current: &Crs = source?;
    if let Crs::Compound(compound) = current
        && let Some(first) = compound.components().first()
    {
        current = first.as_ref();
        if let Crs::Bound(bound) = current {
            current = bound.base();
        }
    }
    Some(current)
}

/// The geographic CRS of the source, if the source modifiers can undo one.
pub(super) fn source_geographic(source: Option<&Crs>) -> Option<&GeodeticCrs> {
    match horizontal_source(source)? {
        Crs::Geodetic(geodetic) if geodetic.is_geographic() => Some(geodetic),
        _ => None,
    }
}

/// Whether the source modifiers change the text for this method.
pub(super) fn applies_to_source(method_code: Option<i32>) -> bool {
    !matches!(
        method_code,
        Some(
            codes::METHOD_CHANGE_VERTICAL_UNIT
                | codes::METHOD_CHANGE_VERTICAL_UNIT_NO_CONV_FACTOR
                | codes::METHOD_AFFINE_PARAMETRIC_TRANSFORMATION
                | codes::METHOD_SIMILARITY_TRANSFORMATION
                | codes::METHOD_SEISMIC_BIN_GRID_I_EQ_J_PLUS_90
                | codes::METHOD_SEISMIC_BIN_GRID_I_EQ_J_MINUS_90
                | codes::METHOD_AXIS_ORDER_REVERSAL_2D
                | codes::METHOD_AXIS_ORDER_REVERSAL_3D
                | codes::METHOD_GEOGRAPHIC_GEOCENTRIC
                | codes::METHOD_GEOGRAPHIC2D_OFFSETS
                | codes::METHOD_GEOGRAPHIC3D_OFFSETS
                | codes::METHOD_GEOGRAPHIC2D_WITH_HEIGHT_OFFSETS
                | codes::METHOD_HEIGHT_DEPTH_REVERSAL,
        )
    )
}

/// Writes a change of vertical unit for the factor between two units.
pub(super) fn write_change_vertical_unit(writer: &mut ProjStringWriter, factor: f64) {
    let probe = UnitOfMeasure::new(String::new(), factor, UnitKind::Linear);
    let unit = probe.proj_name().unwrap_or_default().to_owned();
    let reverse = if factor == 0.0 {
        String::new()
    } else {
        UnitOfMeasure::new(String::new(), 1.0 / factor, UnitKind::Linear)
            .proj_name()
            .unwrap_or_default()
            .to_owned()
    };
    if unit == "m" {
        // Nothing to do.
    } else if !unit.is_empty() {
        writer.add_step("unitconvert");
        writer.add_value("z_in", &unit);
        writer.add_value("z_out", "m");
    } else if !reverse.is_empty() {
        writer.add_step("unitconvert");
        writer.add_value("z_in", "m");
        writer.add_value("z_out", &reverse);
    } else if (factor
        - UnitOfMeasure::FOOT.conversion_to_si() / UnitOfMeasure::US_FOOT.conversion_to_si())
    .abs()
        < 1e-10
    {
        writer.add_step("unitconvert");
        writer.add_value("z_in", "ft");
        writer.add_value("z_out", "us-ft");
    } else if (factor
        - UnitOfMeasure::US_FOOT.conversion_to_si() / UnitOfMeasure::FOOT.conversion_to_si())
    .abs()
        < 1e-10
    {
        writer.add_step("unitconvert");
        writer.add_value("z_in", "us-ft");
        writer.add_value("z_out", "ft");
    } else {
        writer.add_step("affine");
        writer.add_number("s33", factor);
    }
}

/// The factor between the vertical units of two CRSs, for a conversion
/// without its own factor.
pub(super) fn vertical_unit_factor(
    conversion: &Conversion,
    source: Option<&Crs>,
    target: Option<&Crs>,
) -> Result<f64, CoreError> {
    if conversion.method().epsg_code() == Some(codes::METHOD_CHANGE_VERTICAL_UNIT) {
        return Ok(number_si(
            conversion,
            codes::PARAMETER_UNIT_CONVERSION_SCALAR,
        ));
    }
    let (Some(Crs::Vertical(source)), Some(Crs::Vertical(target))) = (source, target) else {
        return Err(ExportProblem::UnsupportedConversion.into());
    };
    Ok(vertical_unit_si(source) / vertical_unit_si(target))
}

/// The SI value of the unit of the first axis.
fn vertical_unit_si(crs: &crate::crs::VerticalCrs) -> f64 {
    crs.coordinate_system()
        .axes()
        .first()
        .map(|axis| axis.unit().conversion_to_si())
        .unwrap_or(1.0)
}

/// The geodetic CRS inside a CRS, without going through a projected one: the
/// CRS itself, the first component of a compound CRS with a bound base, or a
/// bound base.
pub(super) fn direct_geodetic(crs: Option<&Crs>) -> Option<&GeodeticCrs> {
    match crs? {
        Crs::Geodetic(geodetic) => Some(geodetic),
        Crs::Compound(compound) => {
            let first: &Crs = compound.components().first()?.as_ref();
            match first {
                Crs::Geodetic(geodetic) => Some(geodetic),
                Crs::Bound(bound) => match bound.base().as_ref() {
                    Crs::Geodetic(geodetic) => Some(geodetic),
                    _ => None,
                },
                _ => None,
            }
        }
        Crs::Bound(bound) => match bound.base().as_ref() {
            Crs::Geodetic(geodetic) => Some(geodetic),
            _ => None,
        },
        _ => None,
    }
}

/// Writes a conversion between geographic and geocentric latitudes.
pub(super) fn write_geocentric_latitude(
    writer: &mut ProjStringWriter,
    source: Option<&Crs>,
    target: Option<&Crs>,
) -> Result<(), CoreError> {
    let source = direct_geodetic(source);
    let target = direct_geodetic(target);
    let (Some(source), Some(target)) = (source, target) else {
        return Err(ExportProblem::UnsupportedConversion.into());
    };
    let source_is_spherical = source.is_spherical_planetocentric();
    let target_is_spherical = target.is_spherical_planetocentric();
    if (source_is_spherical && target.is_geographic())
        || (source.is_geographic() && target_is_spherical)
    {
        writer.set_omit_longlat(true);
        writer.start_inversion();
        source.write_proj_string(writer)?;
        writer.stop_inversion();
        target.write_proj_string(writer)?;
        writer.set_omit_longlat(false);
        return Ok(());
    }
    Err(ExportProblem::UnsupportedConversion.into())
}

/// Writes a conversion from geographic to topocentric coordinates.
pub(super) fn write_topocentric(
    conversion: &Conversion,
    writer: &mut ProjStringWriter,
    geographic: &GeodeticCrs,
) -> Result<(), CoreError> {
    if !geographic.is_geographic() {
        return Err(ExportProblem::UnsupportedConversion.into());
    }
    writer.add_step("cart");
    geographic.ellipsoid().write_proj_string(writer)?;
    writer.add_step("topocentric");
    writer.add_number(
        "lat_0",
        number(
            conversion,
            codes::PARAMETER_LATITUDE_TOPOGRAPHIC_ORIGIN,
            &UnitOfMeasure::DEGREE,
        ),
    );
    writer.add_number(
        "lon_0",
        number(
            conversion,
            codes::PARAMETER_LONGITUDE_TOPOGRAPHIC_ORIGIN,
            &UnitOfMeasure::DEGREE,
        ),
    );
    writer.add_number(
        "h_0",
        number(
            conversion,
            codes::PARAMETER_ELLIPSOIDAL_HEIGHT_TOPOCENTRIC_ORIGIN,
            &UnitOfMeasure::METRE,
        ),
    );
    Ok(())
}

/// Writes the steps that undo the source CRS of a conversion.
pub(super) fn apply_source_modifiers(
    source: Option<&Crs>,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let Some(current) = horizontal_source(source) else {
        return Ok(());
    };
    if let Crs::Geodetic(geodetic) = current
        && (geodetic.is_geographic() || geodetic.is_spherical_planetocentric())
    {
        writer.set_omit_longlat(true);
        writer.start_inversion();
        geodetic.write_proj_string(writer)?;
        writer.stop_inversion();
        writer.set_omit_longlat(false);
    }
    if let Crs::Projected(projected) = current {
        writer.start_inversion();
        writer.push_omit_z_unit();
        super::units::write_unit_convert_and_axis_swap(
            projected.coordinate_system(),
            false,
            writer,
        );
        writer.pop_omit_z_unit();
        writer.stop_inversion();
    }
    Ok(())
}

/// What a conversion already wrote, so the target adds only the rest.
pub(super) struct WrittenParts {
    /// An axis specification was written.
    pub(super) axis_spec: bool,
    /// The ellipsoid parameters were written.
    pub(super) ellipsoid: bool,
}

/// Writes the steps that reach the target CRS of a conversion.
pub(super) fn apply_target_modifiers(
    target: Option<&Crs>,
    written: &WrittenParts,
    writer: &mut ProjStringWriter,
) -> Result<(), CoreError> {
    let Some(target) = target else {
        return Ok(());
    };
    let mut horizontal: &Crs = target;
    if let Crs::Compound(compound) = horizontal
        && let Some(first) = compound.components().first()
    {
        horizontal = first.as_ref();
    }
    let is_derived_projected = matches!(horizontal, Crs::DerivedProjected(_));
    if !written.ellipsoid
        && !is_derived_projected
        && let Some(geodetic) = horizontal.geodetic_crs()
    {
        if geodetic.is_geographic() {
            if writer.is_crs_export() {
                super::crs::write_datum_info(geodetic, writer)?;
            } else {
                geodetic.ellipsoid().write_proj_string(writer)?;
                geodetic.prime_meridian().write_proj_string(writer)?;
            }
        } else {
            geodetic.ellipsoid().write_proj_string(writer)?;
        }
    }
    let projected: Option<&ProjectedCrs> = match horizontal {
        Crs::Projected(projected) => Some(projected),
        Crs::Bound(bound) => match bound.base().as_ref() {
            Crs::Projected(projected) => Some(projected),
            _ => None,
        },
        _ => None,
    };
    if let Some(projected) = projected {
        writer.push_omit_z_unit();
        super::units::write_unit_convert_and_axis_swap(
            projected.coordinate_system(),
            written.axis_spec,
            writer,
        );
        writer.pop_omit_z_unit();
        if projected.has_over() {
            writer.add_flag("over");
        }
    } else if let Crs::DerivedProjected(derived) = horizontal {
        writer.push_omit_z_unit();
        super::units::write_unit_convert_and_axis_swap(derived.coordinate_system(), false, writer);
        writer.pop_omit_z_unit();
    }
    if !writer.is_crs_export()
        && let Crs::Geodetic(geodetic) = horizontal
        && geodetic.is_geographic()
        && geodetic.conversion().is_some()
    {
        writer.set_omit_longlat(true);
        super::units::write_angular_unit_convert_and_axis_swap(geodetic, writer);
        writer.set_omit_longlat(false);
    }
    Ok(())
}

/// Writes the unit conversion of an axis order reversal between two
/// geographic CRSs with different angular units.
pub(super) fn write_axis_reversal_units(
    source: &GeodeticCrs,
    target: &GeodeticCrs,
    writer: &mut ProjStringWriter,
) {
    let Some(first) = source.coordinate_system().axes().first() else {
        return;
    };
    let unit_in = first.unit();
    let Some(last) = target.coordinate_system().axes().first() else {
        return;
    };
    let unit_out = last.unit();
    if unit_in.is_equivalent_to(unit_out) {
        return;
    }
    writer.add_step("unitconvert");
    write_unit_name_or_factor("xy_in", unit_in, writer);
    write_unit_name_or_factor("xy_out", unit_out, writer);
}
