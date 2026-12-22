// Upstream: PROJ/src/iso19111/io.cpp

//! Reads map projections from WKT 1.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use super::coordinate_system::AxisContext;
use super::operation::DefaultUnits;
use super::{Read, State, checked, error, extension, number, required};
use crate::ParseErrorKind;
use crate::conversion::{
    Conversion, EsriMethod, EsriValue, MethodMapping, OperationMethod, OperationParameter,
    OperationParameterValue, ParameterMapping, ParameterValue, are_equivalent_parameters, codes,
};
use crate::coordinate_system::AxisDirection;
use crate::crs::{Crs, GeodeticCrs};
use crate::metadata::{Identifier, is_equivalent_name};
use crate::number_format::parse_number;
use crate::object::ObjectProperties;
use crate::proj_string::reader::ProjStringReader;
use crate::unit::{Measure, UnitKind, UnitOfMeasure};
use crate::wkt::WktNode;

/// The values by the names that Esri uses, in lower case.
type EsriValues<'a> = BTreeMap<String, &'a str>;

const WEB_MERCATOR_PARTS: [&str; 7] = [
    "+proj=merc",
    "+a=6378137",
    "+b=6378137",
    "+lon_0=0",
    "+x_0=0",
    "+y_0=0",
    "+nadgrids=@null",
];

/// Returns whether a PROJ string in a projected CRS describes Web Mercator.
pub(super) fn is_web_mercator(node: &WktNode) -> Read<bool> {
    let name = projection_name(required(node, &["PROJECTION"])?)?;
    let Some(text) = extension(node, "PROJ4").filter(|_| is_equivalent_name(name, "Mercator_1SP"))
    else {
        return Ok(false);
    };
    let has_default =
        |key: &str, value: &str| !text.contains(key) || text.contains(&format!("{key}{value}"));
    Ok(WEB_MERCATOR_PARTS.iter().all(|part| text.contains(part))
        && has_default("+lat_ts=", "0")
        && has_default("+k=", "1")
        && has_default("+units=", "m"))
}

/// The CRS that GDAL added to WKT 1 as a PROJ string. `None` if it has none.
fn crs_of_proj_string(text: &str) -> Option<Crs> {
    if !text.starts_with("+proj=") {
        return None;
    }
    let text = if text.contains(" +type=crs") {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(format!("{text} +type=crs"))
    };
    Some(ProjStringReader::new().read(&text).ok()?.value)
}

/// The CRS of a node for a projected CRS that really stands for a derived
/// geographic CRS.
pub(super) fn derived_geographic_crs(node: &WktNode) -> Option<Crs> {
    let text = extension(node, "PROJ4")?;
    let operation = text.strip_prefix("+proj=ob_tran +o_proj=")?;
    ["longlat", "lonlat", "latlong", "latlon"]
        .iter()
        .any(|name| operation.starts_with(name))
        .then(|| crs_of_proj_string(text))?
}

fn projection_name(node: &WktNode) -> Read<&str> {
    let name = node.children().first();
    name.map(WktNode::text)
        .ok_or_else(|| error(node, ParseErrorKind::NotEnoughChildren))
}

/// The names and values of the parameters, in order.
fn parameters(node: &WktNode) -> Read<Vec<(&str, &WktNode)>> {
    node.children_named("PARAMETER")
        .map(|parameter| match parameter.children() {
            [name, value, ..] => Ok((name.text(), value)),
            _ => Err(error(parameter, ParseErrorKind::NotEnoughChildren)),
        })
        .collect()
}

fn with_code(name: &str, code: i32) -> ObjectProperties {
    let properties = ObjectProperties::new(name);
    if code == 0 {
        properties
    } else {
        properties.with_id(Identifier::new(Identifier::EPSG, code))
    }
}

fn parameter(mapping: &ParameterMapping) -> OperationParameter {
    OperationParameter::new(with_code(mapping.wkt2_name, mapping.epsg_code))
}

fn known(code: i32, value: f64, unit: UnitOfMeasure) -> Option<OperationParameterValue> {
    Some(OperationParameterValue {
        parameter: OperationParameter::from_code(code)?,
        value: ParameterValue::Measure(Measure::new(value, unit)),
    })
}

fn conversion(
    name: &str,
    method: ObjectProperties,
    values: Vec<OperationParameterValue>,
) -> Conversion {
    Conversion::new(
        ObjectProperties::new(name),
        OperationMethod::new(method),
        values,
    )
    .identify()
}

impl State<'_> {
    pub(super) fn projection(
        &mut self,
        node: &WktNode,
        base: &GeodeticCrs,
        units: &DefaultUnits<'_>,
    ) -> Read<Conversion> {
        let name = projection_name(required(node, &["PROJECTION"])?)?;
        if (self.is_esri || self.may_be_esri)
            && let Some((method, values)) = self.esri_method(node, name)?
        {
            return esri_projection(node, name, base, units, method, values);
        }
        self.standard_projection(node, name, base, units)
    }

    /// Finds the method of Esri that fits the parameters best.
    fn esri_method<'a>(
        &self,
        node: &'a WktNode,
        name: &str,
    ) -> Read<Option<(&'static EsriMethod, EsriValues<'a>)>> {
        let mut candidates = EsriMethod::from_name(name).peekable();
        if candidates.peek().is_none() {
            return Ok(None);
        }
        let mut values: EsriValues<'a> = parameters(node)?
            .into_iter()
            .map(|(name, value)| (name.to_ascii_lowercase(), value.value()))
            .collect();
        let mut best = None;
        let mut best_count = -1;
        for method in candidates {
            let mut found = 0;
            let mut missing = 0;
            for parameter in method.parameters {
                let key = parameter.esri_name.to_ascii_lowercase();
                let Some(value) = values.get(&key) else {
                    if let EsriValue::Fixed(fixed) = parameter.value {
                        values.insert(key, fixed);
                    } else {
                        missing += 1;
                    }
                    continue;
                };
                if parameter.wkt2_name.is_none() {
                    let expected = match parameter.value {
                        EsriValue::Fixed(text) | EsriValue::Default(text) => parse_number(text),
                        EsriValue::Required => None,
                    };
                    if expected.is_none() || expected != parse_number(value) {
                        found = -1;
                        break;
                    }
                }
                found += 1;
            }
            if found > best_count && !(self.may_be_esri && missing >= found) {
                best = Some(method);
                best_count = found;
            }
        }
        Ok(best.map(|method| (method, values)))
    }

    fn standard_projection(
        &mut self,
        node: &WktNode,
        name: &str,
        base: &GeodeticCrs,
        units: &DefaultUnits<'_>,
    ) -> Read<Conversion> {
        let mut name = name;
        let mut values = Vec::new();
        let mut is_known_method = true;
        // Old versions of GDAL wrote Mercator with a standard parallel this way.
        let mut has_misnamed_parallel = false;
        if is_equivalent_name(name, "Mercator_1SP") && raw_value(node, "center_latitude").is_none()
        {
            if raw_value(node, "latitude_of_origin")
                .is_some_and(|text| text != "0" && text != "0.0")
            {
                name = "Mercator_2SP";
                has_misnamed_parallel = true;
            } else {
                values.extend(known(
                    codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN,
                    0.0,
                    UnitOfMeasure::DEGREE,
                ));
            }
        } else if is_equivalent_name(name, "Polar_Stereographic") {
            if let Some(conversion) = polar_stereographic(node, units)? {
                return Ok(conversion);
            }
            is_known_method = false;
        } else if let Some(text) = extension(node, "PROJ4")
            && let Some(Crs::Projected(crs)) = crs_of_proj_string(text)
        {
            return Ok(Arc::unwrap_or_clone(Arc::clone(crs.conversion())));
        }

        let mapping = MethodMapping::from_wkt1_name(name).filter(|_| is_known_method);
        if mapping.is_none()
            && let Some((method, values)) = self.esri_method(node, name)?
        {
            return esri_projection(node, name, base, units, method, values);
        }
        let mut mapping = match mapping {
            Some(mapping) => Some(mapping.for_shape(base.ellipsoid().is_sphere())),
            None if is_equivalent_name(name, "Lambert Conformal Conic") => {
                lambert_conformal_conic(node)?
            }
            None => None,
        };
        if name.eq_ignore_ascii_case("Krovak") && self.has_south_west_axes(node, units)? {
            mapping = MethodMapping::from_code(codes::METHOD_KROVAK);
        }

        let mut found = Vec::new();
        for (wkt1_name, value) in parameters(node)? {
            let mut name = wkt1_name;
            if has_misnamed_parallel {
                if name.eq_ignore_ascii_case("latitude_of_origin") {
                    name = "standard_parallel_1";
                } else if name.eq_ignore_ascii_case("scale_factor") && value.value() == "1" {
                    continue;
                }
            }
            let known = mapping.and_then(|mapping| mapping.parameter_from_wkt1_name(name));
            let is_mercator_b = mapping
                .is_some_and(|mapping| mapping.epsg_code == codes::METHOD_MERCATOR_VARIANT_B);
            let parameter = if is_mercator_b && name.eq_ignore_ascii_case("latitude_of_origin") {
                OperationParameter::from_code(codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN)
            } else {
                found.extend(known.map(|known| known.epsg_code));
                known.map(parameter)
            };
            values.push(OperationParameterValue {
                parameter: parameter
                    .unwrap_or_else(|| OperationParameter::new(ObjectProperties::new(name))),
                value: ParameterValue::Measure(Measure::new(
                    number(value)?,
                    units.guess(wkt1_name),
                )),
            });
        }
        if let Some(mapping) = mapping {
            self.add_missing_values(node, mapping, &found, &mut values)?;
        }
        let method = match mapping {
            Some(mapping) => with_code(mapping.wkt2_name, mapping.epsg_code),
            None => ObjectProperties::new(name),
        };
        Ok(conversion("unknown", method, values))
    }

    /// Adds values that WKT 1 may omit.
    fn add_missing_values(
        &mut self,
        node: &WktNode,
        mapping: &MethodMapping,
        found: &[i32],
        values: &mut Vec<OperationParameterValue>,
    ) -> Read<()> {
        let is_missing = |code| {
            mapping
                .parameters
                .iter()
                .any(|known| known.epsg_code == code)
                && !found.contains(&code)
        };
        let scale = codes::PARAMETER_SCALE_FACTOR_AT_NATURAL_ORIGIN;
        if is_missing(scale) {
            self.warn(node, ParseErrorKind::MissingScaleFactor)?;
            values.extend(known(scale, 1.0, UnitOfMeasure::SCALE_UNITY));
        }
        let is_oblique = matches!(
            mapping.epsg_code,
            codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_A
                | codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_B
        );
        let angle = codes::PARAMETER_ANGLE_RECTIFIED_TO_SKEW_GRID;
        if is_oblique && !found.contains(&angle) {
            let azimuth = values.iter().find_map(|value| {
                let is_azimuth =
                    value.parameter.epsg_code() == Some(codes::PARAMETER_AZIMUTH_PROJECTION_CENTRE);
                value.value.as_measure().filter(|_| is_azimuth).cloned()
            });
            if let Some(azimuth) = azimuth {
                values.extend(known(angle, azimuth.value(), azimuth.unit().clone()));
            }
        }
        Ok(())
    }

    fn has_south_west_axes(&mut self, node: &WktNode, units: &DefaultUnits<'_>) -> Read<bool> {
        let context = AxisContext {
            unit: units.linear,
            unit_kind: UnitKind::Linear,
            is_geocentric: false,
        };
        let mut directions = Vec::new();
        if node.count_children_named("AXIS") == 2 {
            for (index, axis) in node.children_named("AXIS").enumerate() {
                directions.push(self.axis(axis, &context, index + 1)?.direction());
            }
        }
        Ok(directions == [AxisDirection::South, AxisDirection::West])
    }
}

/// The text of a parameter that is not empty.
fn raw_value<'a>(node: &'a WktNode, name: &str) -> Option<&'a str> {
    node.children_named("PARAMETER")
        .find_map(|parameter| match parameter.children() {
            [key, value] if is_equivalent_name(key.text(), name) => Some(value.value()),
            _ => None,
        })
        .filter(|text| !text.is_empty())
}

/// WKT 1 has one name for two variants of this method. Returns `None` if neither
/// fits.
fn polar_stereographic(node: &WktNode, units: &DefaultUnits<'_>) -> Read<Option<Conversion>> {
    let find = |name: &str| {
        node.children_named("PARAMETER")
            .filter_map(|parameter| match parameter.children() {
                [key, value] if key.text().eq_ignore_ascii_case(name) => Some(Measure::new(
                    parse_number(value.value())?,
                    units.guess(name),
                )),
                _ => None,
            })
            .next()
    };
    let or_zero = |name| {
        find(name)
            .unwrap_or_else(|| Measure::new(0.0, UnitOfMeasure::new("", 1.0, UnitKind::Unknown)))
    };
    let has_unit = |measure: &Measure| *measure.unit() != UnitOfMeasure::NONE;
    let Some(latitude) = find("latitude_of_origin").filter(has_unit) else {
        return Ok(None);
    };
    let scale = find("scale_factor")
        .filter(has_unit)
        .unwrap_or_else(|| Measure::new(1.0, UnitOfMeasure::SCALE_UNITY));
    let meridian = or_zero("central_meridian");
    let easting = or_zero("false_easting");
    let northing = or_zero("false_northing");
    let is_pole = (latitude.convert_to(&UnitOfMeasure::DEGREE).abs() - 90.0).abs() < 1e-10;
    #[allow(clippy::float_cmp)] // Upstream allows no other value.
    let (code, values) = if scale.si_value() == 1.0 {
        (
            codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_B,
            vec![latitude, meridian, easting, northing],
        )
    } else if is_pole {
        (
            codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_A,
            vec![latitude, meridian, scale, easting, northing],
        )
    } else {
        return Ok(None);
    };
    let properties = ObjectProperties::new("unknown");
    checked(node, Conversion::from_method_code(properties, code, values)).map(Some)
}

/// Finds the variant of this method from the parameters.
fn lambert_conformal_conic(node: &WktNode) -> Read<Option<&'static MethodMapping>> {
    let parameters = parameters(node)?;
    let has = |name| {
        parameters
            .iter()
            .any(|(other, _)| is_equivalent_name(other, name))
    };
    let code = match (has("standard_parallel_2"), has("scale_factor")) {
        (true, false) => codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP,
        (false, true) => codes::METHOD_LAMBERT_CONIC_CONFORMAL_1SP,
        (true, true) => codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP_MICHIGAN,
        (false, false) => return Ok(None),
    };
    Ok(MethodMapping::from_code(code))
}

#[allow(clippy::needless_pass_by_value)] // The values are changed.
fn esri_projection(
    node: &WktNode,
    name: &str,
    base: &GeodeticCrs,
    units: &DefaultUnits<'_>,
    method: &EsriMethod,
    mut values: EsriValues<'_>,
) -> Read<Conversion> {
    let is_name = |other: &str| name.eq_ignore_ascii_case(other);
    let crs_name = node.children().first().map_or("", WktNode::text);
    let is_at_pole = || {
        let latitude = values.get("latitude_of_origin").copied();
        #[allow(clippy::float_cmp)] // Upstream allows no other value.
        latitude
            .and_then(parse_number)
            .is_some_and(|latitude| latitude.abs() == 90.0)
    };
    let mapping = if is_name("Krovak") && crs_name.contains("_East_North") {
        MethodMapping::from_code(codes::METHOD_KROVAK_NORTH_ORIENTED)
    } else if is_name("Stereographic") && is_at_pole() {
        MethodMapping::from_code(codes::METHOD_POLAR_STEREOGRAPHIC_VARIANT_A)
    } else {
        MethodMapping::from_wkt2_name(method.wkt2_name)
    };
    let mapping = mapping.ok_or_else(|| error(node, ParseErrorKind::UnexpectedContent))?;
    let mapping = mapping.for_shape(base.ellipsoid().is_sphere());

    let mut esri_names: BTreeMap<&str, &str> = method
        .parameters
        .iter()
        .filter_map(|parameter| Some((parameter.wkt2_name?, parameter.esri_name)))
        .collect();
    let mut add_name = |code, esri_name| {
        if let Some(name) = crate::conversion::parameter_name(code) {
            esri_names.insert(name, esri_name);
        }
    };
    if mapping.epsg_code == codes::METHOD_EQUIDISTANT_CYLINDRICAL && is_name("Plate_Carree") {
        add_name(
            codes::PARAMETER_LATITUDE_1ST_STD_PARALLEL,
            "Standard_Parallel_1",
        );
        values.insert("standard_parallel_1".to_owned(), "0");
    } else if matches!(
        mapping.epsg_code,
        codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_A
            | codes::METHOD_HOTINE_OBLIQUE_MERCATOR_VARIANT_B
    ) && !is_name("Rectified_Skew_Orthomorphic_Natural_Origin")
        && !is_name("Rectified_Skew_Orthomorphic_Center")
    {
        add_name(codes::PARAMETER_ANGLE_RECTIFIED_TO_SKEW_GRID, "Azimuth");
    }

    let mut result = Vec::new();
    for known in mapping.parameters {
        let Some(esri_name) = esri_names.get(known.wkt2_name) else {
            continue;
        };
        let value = values
            .get(&esri_name.to_ascii_lowercase())
            .or_else(|| {
                values
                    .iter()
                    .find(|(name, _)| are_equivalent_parameters(name, esri_name))
                    .map(|(_, value)| value)
            })
            .copied();
        let Some(value) = value else {
            continue;
        };
        let value =
            parse_number(value).ok_or_else(|| error(node, ParseErrorKind::InvalidNumber))?;
        result.push(OperationParameterValue {
            parameter: parameter(known),
            value: ParameterValue::Measure(Measure::new(value, units.guess(known.wkt2_name))),
        });
    }
    let conversion_name = if name == "Gauss_Kruger" {
        "unknown (Gauss Kruger)"
    } else {
        "unknown"
    };
    let method = with_code(mapping.wkt2_name, mapping.epsg_code);
    Ok(conversion(conversion_name, method, result))
}
