// Upstream: PROJ/src/iso19111/operation/conversion.cpp
// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp

//! Writes [`Conversion`] as PROJ steps.

use super::generic::write_generic;
use super::linked::{
    WrittenParts, applies_to_source, apply_source_modifiers, apply_target_modifiers, named_measure,
    named_number, number, number_si, source_geographic, vertical_unit_factor,
    write_change_vertical_unit, write_geocentric_latitude, write_topocentric,
};
use super::mapped::{MappedFlags, write_mapped};
use super::{ProjStringExport, ProjStringWriter};
use crate::conversion::{Conversion, MethodMapping, codes};
use crate::crs::{Crs, GeodeticCrs};
use crate::error::{CoreError, ExportProblem};
use crate::unit::{UnitKind, UnitOfMeasure};

/// Writes a conversion with its source and target, and returns whether an
/// axis specification was written.
pub(super) fn write_conversion(
    conversion: &Conversion,
    writer: &mut ProjStringWriter,
    source: Option<&Crs>,
    target: Option<&Crs>,
) -> Result<bool, CoreError> {
    let method = conversion.method();
    let method_name = method.properties().name();
    let code = method.epsg_code();

    if method_name == "Geographic latitude / Geocentric latitude" {
        write_geocentric_latitude(writer, source, target)?;
        return Ok(false);
    }

    if writer.is_crs_export()
        && (code == Some(codes::METHOD_GEOCENTRIC_TOPOCENTRIC)
            || code == Some(codes::METHOD_GEOGRAPHIC_TOPOCENTRIC))
    {
        return Err(ExportProblem::UnsupportedConversion.into());
    }

    let apply_source = applies_to_source(code);
    let mut source_geog: Option<&GeodeticCrs> = None;
    if !writer.is_crs_export() && source.is_some() && apply_source {
        source_geog = source_geographic(source);
        apply_source_modifiers(source, writer)?;
    }

    let name = conversion.properties().name();
    let mut done = false;
    let mut ellipsoid_done = false;
    let mut apply_target = apply_source;
    let mut use_approx = false;
    let mut insert_axis_wsu = false;
    let mut negate_scale_factor = false;

    if code == Some(codes::METHOD_TRANSVERSE_MERCATOR) {
        use_approx = writer.approx_tmerc() || method.is_approx();
        if let Some((zone, north)) = conversion.utm_zone() {
            writer.add_step("utm");
            if use_approx {
                writer.add_flag("approx");
            }
            writer.add_int("zone", zone as i32);
            if !north {
                writer.add_flag("south");
            }
            done = true;
        } else if target.is_some()
            && number(
                conversion,
                codes::PARAMETER_SCALE_FACTOR_AT_NATURAL_ORIGIN,
                &UnitOfMeasure::SCALE_UNITY,
            ) < 0.0
            && number(
                conversion,
                codes::PARAMETER_FALSE_EASTING,
                &UnitOfMeasure::METRE,
            ) == 0.0
            && number(
                conversion,
                codes::PARAMETER_FALSE_NORTHING,
                &UnitOfMeasure::METRE,
            ) == 0.0
        {
            // ESRI:102470 uses a scale of -1 for a westing-southing system.
            if let Some(Crs::Projected(projected)) = target {
                let axes = projected.coordinate_system().axes();
                if axes.len() >= 2
                    && axes[0].direction() == crate::coordinate_system::AxisDirection::East
                    && axes[1].direction() == crate::coordinate_system::AxisDirection::North
                {
                    insert_axis_wsu = true;
                    negate_scale_factor = true;
                }
            }
        }
    } else if code == Some(codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_A) {
        done = write_somerc(conversion, writer, true)?;
    } else if code == Some(codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_B) {
        done = write_somerc(conversion, writer, false)?;
    } else if code == Some(codes::METHOD_KROVAK_NORTH_ORIENTED)
        || code == Some(codes::METHOD_KROVAK_MODIFIED_NORTH_ORIENTED)
    {
        check_krovak(conversion)?;
    } else if code == Some(codes::METHOD_MERCATOR_VARIANT_A) {
        if number(
            conversion,
            codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN,
            &UnitOfMeasure::DEGREE,
        ) != 0.0
        {
            return Err(ExportProblem::UnsupportedConversion.into());
        }
    } else if code == Some(codes::METHOD_MERCATOR_VARIANT_B) {
        if let Some(scale) = named_measure(conversion, "scale_factor")
            && !matches!(scale.unit().kind(), UnitKind::Unknown)
            && (scale.si_value() - 1.0).abs() > 1e-10
        {
            return Err(ExportProblem::UnsupportedConversion.into());
        }
        if number(
            conversion,
            codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN,
            &UnitOfMeasure::DEGREE,
        ) != 0.0
        {
            return Err(ExportProblem::UnsupportedConversion.into());
        }
    } else if code == Some(codes::METHOD_TRANSVERSE_MERCATOR_SOUTH_ORIENTATED) {
        if number(
            conversion,
            codes::PARAMETER_FALSE_EASTING,
            &UnitOfMeasure::METRE,
        ) != 0.0
            || number(
                conversion,
                codes::PARAMETER_FALSE_NORTHING,
                &UnitOfMeasure::METRE,
            ) != 0.0
        {
            return Err(ExportProblem::UnsupportedConversion.into());
        }
    } else if writer.is_crs_export()
        && code == Some(codes::METHOD_POPULAR_VISUALISATION_PSEUDO_MERCATOR)
    {
        if !write_webmerc(conversion, writer, source, target)? {
            return Err(ExportProblem::UnsupportedConversion.into());
        }
        done = true;
        ellipsoid_done = true;
        apply_target = false;
    } else if name.eq_ignore_ascii_case("Popular Visualisation Mercator") {
        if writer.is_crs_export() {
            if !write_webmerc(conversion, writer, source, target)? {
                return Err(ExportProblem::UnsupportedConversion.into());
            }
            apply_target = false;
        } else {
            writer.add_step("webmerc");
            if source.is_some() {
                crate::datum::EllipsoidDefinition::wgs84().write_proj_string(writer)?;
            }
        }
        done = true;
        ellipsoid_done = true;
    } else if method_name.strip_prefix("PROJ ").is_some() {
        done = true;
        write_custom(conversion, writer, method_name, None)?;
    } else if method_name.eq_ignore_ascii_case("Pole rotation (GRIB convention)")
        || method_name.eq_ignore_ascii_case("Pole rotation (netCDF CF convention)")
    {
        write_pole_rotation(conversion, writer, method_name);
        done = true;
    } else if method_name.eq_ignore_ascii_case("Adams_Square_II") {
        write_spilhaus(conversion, writer);
        done = true;
    } else if method_name.eq_ignore_ascii_case("Peirce Quincuncial (Square)")
        || method_name.eq_ignore_ascii_case("Peirce Quincuncial (Diamond)")
    {
        check_peirce(conversion)?;
    } else if writer.convention() == super::ProjConvention::Proj5
        && (code == Some(codes::METHOD_CHANGE_VERTICAL_UNIT)
            || code == Some(codes::METHOD_CHANGE_VERTICAL_UNIT_NO_CONV_FACTOR))
    {
        let factor = vertical_unit_factor(conversion, source, target)?;
        write_change_vertical_unit(writer, factor);
        done = true;
        ellipsoid_done = true;
    } else if code == Some(codes::METHOD_GEOGRAPHIC_TOPOCENTRIC) {
        let Some(geographic) = source_geog else {
            return Err(ExportProblem::UnsupportedConversion.into());
        };
        write_topocentric(conversion, writer, geographic)?;
        done = true;
    }

    let mut axis_spec = false;
    if !done {
        let mapping = MethodMapping::of(method);
        if let Some(mapping) = mapping.filter(|mapping| mapping.proj_name.is_some()) {
            let flags = MappedFlags {
                use_approx,
                insert_axis_wsu,
                negate_scale_factor,
            };
            axis_spec = write_mapped(conversion, mapping, writer, source, target, &flags)?;
        } else {
            write_generic_or_shift(conversion, writer, source, target)?;
        }
    }

    if apply_target {
        let written = WrittenParts {
            axis_spec,
            ellipsoid: ellipsoid_done,
        };
        apply_target_modifiers(target, &written, writer)?;
    }
    Ok(axis_spec)
}

/// Methods without a projection: the plain ones, then the shifts that a
/// deriving conversion can use too.
fn write_generic_or_shift(
    conversion: &Conversion,
    writer: &mut ProjStringWriter,
    source: Option<&Crs>,
    target: Option<&Crs>,
) -> Result<(), CoreError> {
    match write_generic(conversion, writer, source, target) {
        Err(CoreError::CannotExport {
            problem: ExportProblem::UnsupportedConversion,
        }) if super::shift::write_shift(
            conversion,
            writer,
            source,
            target,
            conversion.interpolation_crs(),
            crate::conversion::Epochs::NONE,
        )? =>
        {
            Ok(())
        }
        other => other,
    }
}

/// Writes a Hotine Oblique Mercator as Swiss Oblique Mercator when the angles
/// are right angles, and reports whether it did.
fn write_somerc(
    conversion: &Conversion,
    writer: &mut ProjStringWriter,
    is_variant_a: bool,
) -> Result<bool, CoreError> {
    let azimuth = number(
        conversion,
        codes::PARAMETER_AZIMUTH_PROJECTION_CENTRE,
        &UnitOfMeasure::DEGREE,
    );
    let skew = number(
        conversion,
        codes::PARAMETER_ANGLE_RECTIFIED_TO_SKEW_GRID,
        &UnitOfMeasure::DEGREE,
    );
    if (azimuth - 90.0).abs() >= 1e-4 || (skew - 90.0).abs() >= 1e-4 {
        return Ok(false);
    }
    writer.add_step("somerc");
    writer.add_number(
        "lat_0",
        number(
            conversion,
            codes::PARAMETER_LATITUDE_PROJECTION_CENTRE,
            &UnitOfMeasure::DEGREE,
        ),
    );
    writer.add_number(
        "lon_0",
        number(
            conversion,
            codes::PARAMETER_LONGITUDE_PROJECTION_CENTRE,
            &UnitOfMeasure::DEGREE,
        ),
    );
    writer.add_number(
        "k_0",
        number_si(conversion, codes::PARAMETER_SCALE_FACTOR_PROJECTION_CENTRE),
    );
    let (easting_code, northing_code) = if is_variant_a {
        (
            codes::PARAMETER_FALSE_EASTING,
            codes::PARAMETER_FALSE_NORTHING,
        )
    } else {
        (
            codes::PARAMETER_EASTING_PROJECTION_CENTRE,
            codes::PARAMETER_NORTHING_PROJECTION_CENTRE,
        )
    };
    writer.add_number("x_0", number_si(conversion, easting_code));
    writer.add_number("y_0", number_si(conversion, northing_code));
    Ok(true)
}

/// Checks the fixed angles of a north oriented Krovak conversion.
fn check_krovak(conversion: &Conversion) -> Result<(), CoreError> {
    let colatitude = number(
        conversion,
        codes::PARAMETER_COLATITUDE_CONE_AXIS,
        &UnitOfMeasure::DEGREE,
    );
    if (colatitude - 30.2881397).abs() > 1e-7 {
        return Err(ExportProblem::UnsupportedConversion.into());
    }
    let pseudo = number(
        conversion,
        codes::PARAMETER_LATITUDE_PSEUDO_STANDARD_PARALLEL,
        &UnitOfMeasure::DEGREE,
    );
    if (pseudo - 78.5).abs() > 1e-8 {
        return Err(ExportProblem::UnsupportedConversion.into());
    }
    Ok(())
}

/// Writes a web Mercator from the direct geographic source, and reports
/// whether it could.
fn write_webmerc(
    conversion: &Conversion,
    writer: &mut ProjStringWriter,
    source: Option<&Crs>,
    target: Option<&Crs>,
) -> Result<bool, CoreError> {
    let Some(Crs::Geodetic(geodetic)) = source else {
        return Ok(false);
    };
    if !geodetic.is_geographic() {
        return Ok(false);
    }
    let mut units = "m".to_owned();
    let mut has_over = false;
    if let Some(Crs::Projected(projected)) = target {
        let unit = projected
            .coordinate_system()
            .axes()
            .first()
            .map(|axis| axis.unit());
        if unit.is_some_and(|unit| !unit.is_equivalent_to(&UnitOfMeasure::METRE)) {
            if let Some(name) = unit.and_then(|unit| unit.proj_name()) {
                units = name.to_owned();
            } else {
                return Ok(false);
            }
        }
        has_over = projected.has_over();
    }
    writer.add_step("merc");
    let radius = geodetic.ellipsoid().semi_major_axis().si_value();
    writer.add_number("a", radius);
    writer.add_number("b", radius);
    writer.add_number("lat_ts", 0.0);
    writer.add_number(
        "lon_0",
        number(
            conversion,
            codes::PARAMETER_LONGITUDE_OF_NATURAL_ORIGIN,
            &UnitOfMeasure::DEGREE,
        ),
    );
    writer.add_number("x_0", number_si(conversion, codes::PARAMETER_FALSE_EASTING));
    writer.add_number(
        "y_0",
        number_si(conversion, codes::PARAMETER_FALSE_NORTHING),
    );
    writer.add_number("k", 1.0);
    writer.add_value("units", &units);
    writer.add_value("nadgrids", "@null");
    if has_over {
        writer.add_flag("over");
    }
    writer.add_flag("wktext");
    writer.add_flag("no_defs");
    Ok(true)
}

/// Writes the steps of a method called `PROJ xxx`, with the parameter values
/// of the conversion after them.
pub(super) fn write_custom(
    conversion: &Conversion,
    writer: &mut ProjStringWriter,
    method_name: &str,
    datum_of: Option<&GeodeticCrs>,
) -> Result<(), CoreError> {
    let Some(custom) = method_name.strip_prefix("PROJ ") else {
        return Err(ExportProblem::UnsupportedConversion.into());
    };
    let mut words = custom.split(' ');
    let Some(step) = words.next() else {
        return Err(ExportProblem::UnsupportedConversion.into());
    };
    writer.add_step(step);
    if let Some(geodetic) = datum_of {
        super::crs::write_datum_info(geodetic, writer)?;
    }
    for word in words {
        match word.split_once('=') {
            Some((key, value)) if !value.contains('=') => writer.add_value(key, value),
            _ => writer.add_flag(word),
        }
    }
    for entry in conversion.values() {
        let Some(measure) = entry.value.as_measure() else {
            continue;
        };
        let name = entry.parameter.properties().name();
        match measure.unit().kind() {
            UnitKind::Linear => writer.add_number(name, measure.si_value()),
            UnitKind::Angular => {
                writer.add_number(name, measure.convert_to(&UnitOfMeasure::DEGREE));
            }
            _ => writer.add_number(name, measure.value()),
        }
    }
    Ok(())
}

/// Writes a pole rotation as an oblique transformation.
fn write_pole_rotation(conversion: &Conversion, writer: &mut ProjStringWriter, method_name: &str) {
    writer.add_step("ob_tran");
    writer.add_value("o_proj", "longlat");
    if method_name.eq_ignore_ascii_case("Pole rotation (GRIB convention)") {
        let latitude = named_number(
            conversion,
            "Latitude of the southern pole (GRIB convention)",
            &UnitOfMeasure::DEGREE,
        );
        let longitude = named_number(
            conversion,
            "Longitude of the southern pole (GRIB convention)",
            &UnitOfMeasure::DEGREE,
        );
        let rotation = named_number(
            conversion,
            "Axis rotation (GRIB convention)",
            &UnitOfMeasure::DEGREE,
        );
        writer.add_number("o_lon_p", -rotation);
        writer.add_number("o_lat_p", -latitude);
        writer.add_number("lon_0", longitude);
    } else {
        let latitude = named_number(
            conversion,
            "Grid north pole latitude (netCDF CF convention)",
            &UnitOfMeasure::DEGREE,
        );
        let grid_longitude = named_number(
            conversion,
            "Grid north pole longitude (netCDF CF convention)",
            &UnitOfMeasure::DEGREE,
        );
        let north_longitude = named_number(
            conversion,
            "North pole grid longitude (netCDF CF convention)",
            &UnitOfMeasure::DEGREE,
        );
        writer.add_number("o_lon_p", north_longitude);
        writer.add_number("o_lat_p", latitude);
        writer.add_number("lon_0", 180.0 + grid_longitude);
    }
}

/// Writes an Adams Square projection as a Spilhaus ocean map.
fn write_spilhaus(conversion: &Conversion, writer: &mut ProjStringWriter) {
    writer.add_step("spilhaus");
    writer.add_number(
        "lat_0",
        named_number(conversion, "Latitude_Of_Center", &UnitOfMeasure::DEGREE),
    );
    writer.add_number(
        "lon_0",
        named_number(conversion, "Longitude_Of_Center", &UnitOfMeasure::DEGREE),
    );
    writer.add_number(
        "azi",
        named_number(conversion, "Azimuth", &UnitOfMeasure::DEGREE),
    );
    let scale = conversion
        .value_by_name("Scale_Factor")
        .and_then(|value| value.as_measure())
        .map(|measure| measure.convert_to(&UnitOfMeasure::SCALE_UNITY))
        .unwrap_or(1.0);
    writer.add_number("k_0", std::f64::consts::SQRT_2 * scale);
    writer.add_number(
        "rot",
        named_number(conversion, "XY_Plane_Rotation", &UnitOfMeasure::DEGREE),
    );
    writer.add_number(
        "x_0",
        named_number(conversion, "False_Easting", &UnitOfMeasure::METRE),
    );
    writer.add_number(
        "y_0",
        named_number(conversion, "False_Northing", &UnitOfMeasure::METRE),
    );
}

/// Writes a conversion without a CRS, as a single operation.
impl ProjStringExport for Conversion {
    fn write_proj_string(&self, writer: &mut ProjStringWriter) -> Result<(), CoreError> {
        write_conversion(self, writer, None, None)?;
        Ok(())
    }
}

impl ProjStringWriter {
    /// Adds a conversion with its source and target CRSs, as an operation
    /// does, and returns whether it wrote an axis specification.
    #[doc(hidden)]
    pub fn add_conversion(
        &mut self,
        conversion: &Conversion,
        source: Option<&Crs>,
        target: Option<&Crs>,
    ) -> Result<bool, CoreError> {
        write_conversion(conversion, self, source, target)
    }
}

/// Checks the fixed scale and latitude of a Peirce Quincuncial conversion.
fn check_peirce(conversion: &Conversion) -> Result<(), CoreError> {
    if let Some(scale) = conversion.measure(codes::PARAMETER_SCALE_FACTOR_AT_NATURAL_ORIGIN)
        && !matches!(scale.unit().kind(), UnitKind::Unknown)
        && (scale.si_value() - 1.0).abs() > 1e-10
    {
        return Err(ExportProblem::UnsupportedConversion.into());
    }
    if let Some(latitude) = conversion.measure(codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN)
        && !matches!(latitude.unit().kind(), UnitKind::Unknown)
        && (latitude.convert_to(&UnitOfMeasure::DEGREE) - 90.0).abs() > 1e-10
    {
        return Err(ExportProblem::UnsupportedConversion.into());
    }
    Ok(())
}
