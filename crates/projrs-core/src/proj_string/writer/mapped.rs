// Upstream: PROJ/src/iso19111/operation/conversion.cpp

//! Writes a [`Conversion`] from its method mapping.

use super::ProjStringWriter;
use super::linked::source_geographic;
use crate::conversion::{Conversion, MethodMapping, codes};
use crate::coordinate_system::AxisDirection;
use crate::crs::Crs;
use crate::error::{CoreError, ExportProblem};
use crate::unit::{UnitKind, UnitOfMeasure};

/// Output tweaks for a mapped conversion step.
pub(super) struct MappedFlags {
    /// Writes `+approx` for transverse Mercator and UTM.
    pub(super) use_approx: bool,
    /// Writes `+axis=wsu` for a south-orientated transverse Mercator.
    pub(super) insert_axis_wsu: bool,
    /// Writes the scale factor with its sign flipped.
    pub(super) negate_scale_factor: bool,
}

/// Writes a conversion from its entry in the method table.
pub(super) fn write_mapped(
    conversion: &Conversion,
    mapping: &MethodMapping,
    writer: &mut ProjStringWriter,
    source: Option<&Crs>,
    target: Option<&Crs>,
    flags: &MappedFlags,
) -> Result<bool, CoreError> {
    let Some(name) = mapping.proj_name else {
        return Err(ExportProblem::UnsupportedConversion.into());
    };
    writer.add_step(name);
    if flags.use_approx {
        writer.add_flag("approx");
    }
    let mut axis_spec = false;
    if let Some(extra) = mapping.proj_extra {
        axis_spec = write_extra(extra, mapping, writer, source, target);
    }
    if flags.insert_axis_wsu {
        writer.add_value("axis", "wsu");
    }
    if mapping.epsg_code == codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_B {
        let parallel = super::linked::mapped_value(
            conversion,
            codes::PARAMETER_LATITUDE_STD_PARALLEL,
            "Latitude of standard parallel",
        )
        .map(|measure| measure.convert_to(&UnitOfMeasure::DEGREE))
        .unwrap_or(0.0);
        writer.add_number("lat_0", if parallel >= 0.0 { 90.0 } else { -90.0 });
    }
    for param in mapping.parameters {
        let Some(proj_name) = param.proj_name else {
            continue;
        };
        let value = super::linked::mapped_value(conversion, param.epsg_code, param.wkt2_name);
        let mut number = 0.0;
        if let Some(measure) = value {
            number = match param.kind {
                UnitKind::Angular => measure.convert_to(&UnitOfMeasure::DEGREE),
                _ => measure.si_value(),
            };
        } else if param.epsg_code == codes::PARAMETER_SCALE_FACTOR_AT_NATURAL_ORIGIN {
            number = 1.0;
        } else if is_hotline_skew(conversion, mapping, param) {
            continue;
        }
        if mapping.epsg_code == codes::METHOD_LAMBERT_CONIC_CONFORMAL_1SP && proj_name == "lat_1" {
            writer.add_number(proj_name, number);
            writer.add_number("lat_0", number);
        } else if flags.negate_scale_factor
            && param.epsg_code == codes::PARAMETER_SCALE_FACTOR_AT_NATURAL_ORIGIN
        {
            writer.add_number(proj_name, -number);
        } else {
            writer.add_number(proj_name, number);
        }
    }
    Ok(axis_spec)
}

/// Returns whether the parameter is the missing skew angle of Hotine.
fn is_hotline_skew(
    conversion: &Conversion,
    mapping: &MethodMapping,
    param: &crate::conversion::ParameterMapping,
) -> bool {
    (mapping.epsg_code == codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_A
        || mapping.epsg_code == codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_B)
        && param.epsg_code == codes::PARAMETER_ANGLE_RECTIFIED_TO_SKEW_GRID
        && super::linked::mapped_value(conversion, param.epsg_code, param.wkt2_name).is_none()
}

/// Writes the extra text of a mapping, such as `+axis=wsu`, and returns
/// whether it specifies the axes.
fn write_extra(
    extra: &str,
    mapping: &MethodMapping,
    writer: &mut ProjStringWriter,
    source: Option<&Crs>,
    target: Option<&Crs>,
) -> bool {
    let mut add = true;
    let is_axis = extra.starts_with("axis=");
    if is_axis
        && (mapping.epsg_code == codes::METHOD_KROVAK
            || mapping.epsg_code == codes::METHOD_KROVAK_MODIFIED)
        && let Some(Crs::Projected(projected)) = target
    {
        let axes = projected.coordinate_system().axes();
        if axes.len() >= 2
            && axes[0].direction() == AxisDirection::West
            && axes[1].direction() == AxisDirection::South
        {
            writer.add_flag("czech");
            add = false;
        }
    }
    // A sphere needs neither `+f=0` nor `+R_A`.
    if (extra == "f=0" || extra == "R_A")
        && source_geographic(source).is_some_and(|crs| crs.ellipsoid().is_sphere())
    {
        add = false;
    }
    if add {
        match extra.split_once('=') {
            Some((key, value)) => writer.add_value(key, value),
            None => writer.add_flag(extra),
        }
    }
    is_axis
}
