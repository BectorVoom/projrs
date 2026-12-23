// Upstream: PROJ/src/iso19111/operation/conversion.cpp
// Upstream: PROJ/src/iso19111/operation/singleoperation.cpp
// Upstream: PROJ/src/iso19111/operation/parametervalue.cpp
// Upstream: PROJ/src/iso19111/operation/oputils.cpp

//! Writes conversions and transformations.

use std::sync::Arc;

use std::mem::replace;

use super::{WktExport, WktWriter, Written};
use crate::CoreError;
use crate::conversion::{
    Conversion, CoordinateOperation, EsriMethod, EsriParameter, EsriValue, MethodMapping,
    OperationMethod, OperationParameterValue, ParameterValue, Transformation, codes,
};
use crate::crs::{Crs, ProjectedCrs};
use crate::error::ExportProblem;
use crate::proj_string::wkt1_extension;
use crate::unit::{Measure, UnitKind, UnitOfMeasure};

/// The start of the names of methods that only a PROJ string describes.
const PROJ_BASED_METHOD: &str = "PROJ-based operation method";

const GEOSTATIONARY_SWEEP_X: &str = "Geostationary Satellite (Sweep X)";

impl WktWriter<'_> {
    /// Writes a conversion. `crs` is the projected CRS that it belongs to.
    pub(super) fn conversion(
        &mut self,
        conversion: &Conversion,
        crs: Option<&ProjectedCrs>,
    ) -> Written {
        if self.is_wkt2() {
            let keyword = if self.is_deriving {
                "DERIVINGCONVERSION"
            } else {
                "CONVERSION"
            };
            let properties = conversion.properties();
            let has_id = !properties.identifiers().is_empty();
            return self.node(keyword, has_id, |w| {
                w.quoted(properties.name());
                w.method(conversion.method())?;
                w.conversion_values(conversion, conversion.method().epsg_code(), None)?;
                let crs = conversion.interpolation_crs().map(Arc::as_ref);
                if let Some(value) = conversion.interpolation_parameter(crs) {
                    w.parameter_value(&value, None)?;
                }
                w.ids_if_needed(properties)
            });
        }
        self.group(|w| {
            let old_unit = replace(&mut w.writes_unit, false);
            let old_id = replace(&mut w.writes_id, false);
            if w.is_esri() {
                w.esri_conversion(conversion, crs)?;
            } else {
                w.gdal_conversion(conversion, crs)?;
            }
            w.writes_unit = old_unit;
            w.writes_id = old_id;
            Ok(())
        })
    }

    fn gdal_conversion(&mut self, conversion: &Conversion, crs: Option<&ProjectedCrs>) -> Written {
        let code = conversion.method().epsg_code();
        if code == Some(codes::METHOD_POPULAR_VISUALISATION_PSEUDO_MERCATOR) {
            let degrees = |code| number_in(conversion, code, &UnitOfMeasure::DEGREE);
            let metres = |code| number_in(conversion, code, &UnitOfMeasure::METRE);
            if degrees(codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN) != 0.0 {
                return Err(ExportProblem::LatitudeOfOrigin.into());
            }
            return self.mercator_1sp(
                degrees(codes::PARAMETER_LONGITUDE_OF_NATURAL_ORIGIN),
                metres(codes::PARAMETER_FALSE_EASTING),
                metres(codes::PARAMETER_FALSE_NORTHING),
            );
        }
        if conversion.method().properties().name().starts_with("PROJ ") {
            return self.text_node("PROJECTION", "custom_proj4");
        }
        if is_spherical_mercator(conversion, crs) {
            self.text_node("PROJECTION", "Mercator_1SP")?;
            let code = codes::METHOD_MERCATOR_VARIANT_A;
            return self.conversion_values(conversion, Some(code), MethodMapping::from_code(code));
        }
        self.method(conversion.method())?;
        self.conversion_values(conversion, code, MethodMapping::of(conversion.method()))
    }

    pub(super) fn mercator_1sp(
        &mut self,
        central_meridian: f64,
        false_easting: f64,
        false_northing: f64,
    ) -> Written {
        self.text_node("PROJECTION", "Mercator_1SP")?;
        self.number_parameter("central_meridian", central_meridian)?;
        self.number_parameter("scale_factor", 1.0)?;
        self.number_parameter("false_easting", false_easting)?;
        self.number_parameter("false_northing", false_northing)
    }

    fn esri_conversion(&mut self, conversion: &Conversion, crs: Option<&ProjectedCrs>) -> Written {
        let code = conversion.method().epsg_code();
        if code == Some(codes::METHOD_MERCATOR_VARIANT_A)
            && let Some(converted) = crs.and_then(|crs| {
                conversion.to_method(codes::METHOD_MERCATOR_VARIANT_B, crs.base().ellipsoid())
            })
        {
            return self.esri_conversion(&converted, crs);
        }
        let (name, code) = if is_spherical_mercator(conversion, crs) {
            (
                "Mercator (variant A)",
                Some(codes::METHOD_MERCATOR_VARIANT_A),
            )
        } else {
            (conversion.method().properties().name(), code)
        };
        let mapping = EsriMethod::all().iter().find(|method| {
            method.epsg_code != 0 && code == Some(method.epsg_code)
                || method.wkt2_name.eq_ignore_ascii_case(name)
        });
        let Some(mapping) = mapping else {
            self.method(conversion.method())?;
            return self.conversion_values(conversion, code, None);
        };
        let (name, parameters) = esri_method(mapping, conversion, crs);
        self.text_node("PROJECTION", name)?;
        for parameter in parameters {
            self.node("PARAMETER", false, |w| {
                w.quoted(parameter.esri_name);
                let Some(name) = parameter.wkt2_name else {
                    if let EsriValue::Fixed(value) | EsriValue::Default(value) = parameter.value {
                        w.raw(value);
                    }
                    return Ok(());
                };
                let value = Some(parameter.epsg_code)
                    .filter(|code| *code != 0)
                    .and_then(|code| conversion.value(code))
                    .or_else(|| conversion.value_by_name(name));
                match value.and_then(ParameterValue::as_measure) {
                    Some(measure) => w.number(w.esri_value(measure)),
                    None if parameter.esri_name.to_ascii_lowercase().contains("scale") => {
                        w.number(1.0);
                    }
                    None => w.number(0.0),
                }
                Ok(())
            })?;
        }
        Ok(())
    }

    fn esri_value(&self, measure: &Measure) -> f64 {
        match measure.unit().kind() {
            UnitKind::Linear => measure.convert_to(&self.linear_unit),
            UnitKind::Angular => {
                let value = measure.convert_to(&self.angular_unit);
                if self.angular_unit.name() != UnitOfMeasure::DEGREE.name() {
                    value
                } else if value > 180.0 {
                    value - 360.0
                } else if value < -180.0 {
                    value + 360.0
                } else {
                    value
                }
            }
            _ => measure.si_value(),
        }
    }

    fn method(&mut self, method: &OperationMethod) -> Written {
        let properties = method.properties();
        let is_wkt2 = self.is_wkt2();
        let keyword = if is_wkt2 { "METHOD" } else { "PROJECTION" };
        let name = properties.name();
        let name = if is_wkt2 {
            name.to_owned()
        } else {
            match MethodMapping::of(method) {
                None if name.starts_with(PROJ_BASED_METHOD) => {
                    let name = PROJ_BASED_METHOD;
                    return Err(ExportProblem::UnsupportedMethod { name }.into());
                }
                None => name.replace(' ', "_"),
                Some(_) if name == GEOSTATIONARY_SWEEP_X => "Geostationary_Satellite".to_owned(),
                Some(mapping) => mapping
                    .wkt1_name
                    .ok_or(ExportProblem::UnsupportedMethod {
                        name: mapping.wkt2_name,
                    })?
                    .to_owned(),
            }
        };
        self.node(keyword, !properties.identifiers().is_empty(), |w| {
            w.quoted(&name);
            w.ids_if_needed(properties)
        })
    }

    /// Writes the parameters of a conversion, except those that are zero and
    /// unusual for its method.
    fn conversion_values(
        &mut self,
        conversion: &Conversion,
        method_code: Option<i32>,
        mapping: Option<&MethodMapping>,
    ) -> Written {
        if !self.is_wkt2()
            && method_code == Some(codes::METHOD_MERCATOR_VARIANT_A)
            && conversion
                .measure(codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN)
                .is_some_and(|latitude| latitude.si_value() != 0.0)
        {
            return Err(ExportProblem::LatitudeOfOrigin.into());
        }
        for value in conversion.values() {
            let is_unusual = match method_code {
                Some(
                    codes::METHOD_EQUIDISTANT_CYLINDRICAL
                    | codes::METHOD_EQUIDISTANT_CYLINDRICAL_SPHERICAL,
                ) => {
                    value.parameter.epsg_code() == Some(codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN)
                }
                Some(codes::METHOD_VERTICAL_PERSPECTIVE) => matches!(
                    value.parameter.epsg_code(),
                    Some(codes::PARAMETER_FALSE_EASTING | codes::PARAMETER_FALSE_NORTHING)
                ),
                _ => false,
            };
            let is_zero = value
                .value
                .as_measure()
                .is_some_and(|measure| measure.si_value() == 0.0);
            if !(is_unusual && is_zero) {
                self.parameter_value(value, mapping)?;
            }
        }
        Ok(())
    }

    fn parameter_value(
        &mut self,
        value: &OperationParameterValue,
        mapping: Option<&MethodMapping>,
    ) -> Written {
        let properties = value.parameter.properties();
        let name = match mapping.and_then(|mapping| mapping.parameter(&value.parameter)) {
            Some(parameter) => match parameter.wkt1_name {
                Some(name) => name,
                None => return Ok(()),
            },
            None => properties.name(),
        };
        let keyword = match value.value {
            ParameterValue::FileName(_) if self.is_wkt2() => "PARAMETERFILE",
            _ => "PARAMETER",
        };
        self.node(keyword, !properties.identifiers().is_empty(), |w| {
            w.quoted(name);
            match &value.value {
                ParameterValue::Measure(measure) => w.measure(measure)?,
                ParameterValue::Text(text) | ParameterValue::FileName(text) => w.quoted(text),
                ParameterValue::Integer(value) => w.raw(&value.to_string()),
                ParameterValue::Boolean(_) => return Err(ExportProblem::BooleanParameter.into()),
            }
            w.ids_if_needed(properties)
        })
    }

    fn measure(&mut self, measure: &Measure) -> Written {
        let unit = measure.unit();
        if self.is_abridged {
            self.number(match unit.kind() {
                UnitKind::Linear => measure.si_value(),
                UnitKind::Angular => measure.convert_to(&UnitOfMeasure::ARC_SECOND),
                _ if unit.name() == UnitOfMeasure::PARTS_PER_MILLION.name() => {
                    1.0 + measure.value() * 1e-6
                }
                _ => measure.value(),
            });
            return Ok(());
        }
        if !self.is_wkt2() {
            let target = match unit.kind() {
                UnitKind::Linear => &self.linear_unit,
                UnitKind::Angular => &self.angular_unit,
                _ => {
                    self.number(measure.si_value());
                    return Ok(());
                }
            };
            if target.conversion_to_si() == 0.0 {
                return Err(ExportProblem::UnitWithoutFactor.into());
            }
            self.number(measure.convert_to(target));
            return Ok(());
        }
        self.number(measure.value());
        let is_known = |other: &UnitOfMeasure| unit.name() == other.name();
        let is_omitted = is_known(&UnitOfMeasure::NONE)
            || self.is_simplified()
                && (is_known(&UnitOfMeasure::SCALE_UNITY)
                    || is_known(&self.linear_unit)
                    || is_known(&self.angular_unit));
        if is_omitted {
            Ok(())
        } else {
            self.unit(unit, None)
        }
    }

    /// Writes what is needed to rebuild projections that WKT 1 cannot describe.
    pub(super) fn proj_extension(&mut self, crs: &ProjectedCrs) -> Written {
        match wkt1_extension(crs)? {
            Some(text) => self.extension("PROJ4", &text),
            None => Ok(()),
        }
    }

    fn end_point(&mut self, keyword: &str, crs: &Crs) -> Written {
        self.node(keyword, false, |w| {
            let old = w.has_id;
            if w.writes_base_id() && !crs.properties().identifiers().is_empty() {
                // The CRS gets its identifier although the operation has one.
                w.has_id = false;
            }
            crs.write_wkt(w)?;
            w.has_id = old;
            Ok(())
        })
    }
}

fn number_in(conversion: &Conversion, code: i32, unit: &UnitOfMeasure) -> f64 {
    conversion
        .measure(code)
        .map_or(0.0, |measure| measure.convert_to(unit))
}

/// Returns whether a spherical Mercator projection is on a sphere. Then it is the
/// same as the usual one.
fn is_spherical_mercator(conversion: &Conversion, crs: Option<&ProjectedCrs>) -> bool {
    conversion.method().epsg_code() == Some(codes::METHOD_MERCATOR_SPHERICAL)
        && crs.is_some_and(|crs| crs.base().ellipsoid().is_sphere())
}

/// The name that Esri gives to a method, and its parameters.
fn esri_method(
    mapping: &'static EsriMethod,
    conversion: &Conversion,
    crs: Option<&ProjectedCrs>,
) -> (&'static str, &'static [EsriParameter]) {
    let crs_name = crs.map_or("", |crs| crs.properties().name());
    let contains = |text: &str, part: &str| {
        text.to_ascii_lowercase()
            .contains(&part.to_ascii_lowercase())
    };
    let si_value = |code| conversion.measure(code).map_or(0.0, Measure::si_value);
    let table = |name: &'static str| {
        let method = EsriMethod::from_name(name).next();
        (
            name,
            method.map_or(mapping.parameters, |method| method.parameters),
        )
    };
    let has_equal_angles = || {
        let azimuth = si_value(codes::PARAMETER_AZIMUTH_PROJECTION_CENTRE);
        let angle = si_value(codes::PARAMETER_ANGLE_RECTIFIED_TO_SKEW_GRID);
        (azimuth - angle).abs() < 1e-15
    };
    match mapping.epsg_code {
        codes::METHOD_EQUIDISTANT_CYLINDRICAL | codes::METHOD_EQUIDISTANT_CYLINDRICAL_SPHERICAL => {
            if contains(crs_name, "Plate Carree")
                && si_value(codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN) == 0.0
            {
                table("Plate_Carree")
            } else {
                table("Equidistant_Cylindrical")
            }
        }
        codes::METHOD_TRANSVERSE_MERCATOR => {
            if contains(conversion.properties().name(), "Gauss Kruger")
                || contains(crs_name, "Gauss")
                || contains(crs_name, "GK_")
            {
                table("Gauss_Kruger")
            } else {
                table("Transverse_Mercator")
            }
        }
        codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_A => table(if has_equal_angles() {
            "Hotine_Oblique_Mercator_Azimuth_Natural_Origin"
        } else {
            "Rectified_Skew_Orthomorphic_Natural_Origin"
        }),
        codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_B => table(if has_equal_angles() {
            "Hotine_Oblique_Mercator_Azimuth_Center"
        } else {
            "Rectified_Skew_Orthomorphic_Center"
        }),
        codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_A => {
            let name = match crs_name {
                "WGS 84 / UPS North (E,N)" | "WGS 84 / UPS South (E,N)" => {
                    "Polar_Stereographic_Variant_A"
                }
                _ => "Stereographic",
            };
            (name, mapping.parameters)
        }
        codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_B => {
            let is_north = si_value(codes::PARAMETER_LATITUDE_STD_PARALLEL) > 0.0;
            let name = if is_north {
                "Stereographic_North_Pole"
            } else {
                "Stereographic_South_Pole"
            };
            (name, mapping.parameters)
        }
        codes::METHOD_LAMBERT_CYLINDRICAL_EQUAL_AREA
        | codes::METHOD_LAMBERT_CYLINDRICAL_EQUAL_AREA_SPHERICAL => {
            let parallel = number_in(
                conversion,
                codes::PARAMETER_LATITUDE_1ST_STD_PARALLEL,
                &UnitOfMeasure::DEGREE,
            );
            let name = if (parallel - 30.0).abs() < 1e-10 {
                "Behrmann"
            } else {
                "Cylindrical_Equal_Area"
            };
            (name, mapping.parameters)
        }
        _ => (mapping.esri_name, mapping.parameters),
    }
}

impl Conversion {
    /// The name that Esri gives to the method, if it has one. The CRS that
    /// uses the conversion can change it.
    #[must_use]
    pub fn esri_method_name(&self, crs: Option<&ProjectedCrs>) -> Option<&'static str> {
        let code = self.method().epsg_code();
        let name = self.method().properties().name();
        let mapping = EsriMethod::all().iter().find(|method| {
            method.epsg_code != 0 && code == Some(method.epsg_code)
                || method.wkt2_name.eq_ignore_ascii_case(name)
        })?;
        Some(esri_method(mapping, self, crs).0)
    }
}

impl WktExport for Conversion {
    fn write_wkt(&self, writer: &mut WktWriter<'_>) -> Result<(), CoreError> {
        writer.conversion(self, None)
    }
}

impl WktExport for Transformation {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        if !w.is_wkt2() {
            return Err(ExportProblem::NeedsWkt2.into());
        }
        let is_abridged = w.is_abridged;
        let keyword = if is_abridged {
            "ABRIDGEDTRANSFORMATION"
        } else {
            "COORDINATEOPERATION"
        };
        let properties = self.properties();
        w.node(keyword, !properties.identifiers().is_empty(), |w| {
            w.quoted(properties.name());
            if let Some(version) = self.version().filter(|_| w.is_2019()) {
                w.text_node("VERSION", version)?;
            }
            if !is_abridged {
                let omits_usage = w.omits_usage || !self.domains().is_empty();
                let old = replace(&mut w.omits_usage, omits_usage);
                w.end_point("SOURCECRS", self.source_crs())?;
                w.end_point("TARGETCRS", self.target_crs())?;
                w.omits_usage = old;
            }
            w.method(self.method())?;
            for value in self.values() {
                w.parameter_value(value, None)?;
            }
            if is_abridged {
                let crs = self.interpolation_crs().map(Arc::as_ref);
                if let Some(value) = self.operation().interpolation_parameter(crs) {
                    w.parameter_value(&value, None)?;
                }
            } else {
                if let Some(crs) = self.interpolation_crs() {
                    w.node("INTERPOLATIONCRS", false, |w| crs.write_wkt(w))?;
                }
                if let Some(accuracy) = self.accuracies().first() {
                    w.node("OPERATIONACCURACY", false, |w| {
                        w.raw(accuracy.value());
                        Ok(())
                    })?;
                }
            }
            w.ending(properties, self.domains())
        })
    }
}

impl WktExport for CoordinateOperation {
    fn write_wkt(&self, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
        match self {
            Self::Conversion(operation) => operation.conversion().write_wkt(w),
            Self::Transformation(operation) => operation.write_wkt(w),
            // Upstream: `PointMotionOperation::_exportToWKT`.
            Self::PointMotion(operation) => write_point_motion(operation, w),
            _ => Err(ExportProblem::UnsupportedConversion.into()),
        }
    }
}

/// Writes a point motion, as upstream's `PointMotionOperation::_exportToWKT`
/// does: only WKT 2 from 2019, with one source CRS and no interpolation CRS.
fn write_point_motion(motion: &Transformation, w: &mut WktWriter<'_>) -> Result<(), CoreError> {
    if !w.is_wkt2() || !w.is_2019() {
        return Err(ExportProblem::NeedsWkt2_2019.into());
    }
    let properties = motion.properties();
    w.node(
        "POINTMOTIONOPERATION",
        !properties.identifiers().is_empty(),
        |w| {
            w.quoted(properties.name());
            if let Some(version) = motion.version() {
                w.text_node("VERSION", version)?;
            }
            let omits_usage = w.omits_usage || !motion.domains().is_empty();
            let old = replace(&mut w.omits_usage, omits_usage);
            w.end_point("SOURCECRS", motion.source_crs())?;
            w.omits_usage = old;
            w.method(motion.method())?;
            for value in motion.values() {
                w.parameter_value(value, None)?;
            }
            if let Some(accuracy) = motion.accuracies().first() {
                w.node("OPERATIONACCURACY", false, |w| {
                    w.raw(accuracy.value());
                    Ok(())
                })?;
            }
            w.ending(properties, motion.domains())
        },
    )
}
