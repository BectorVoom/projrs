// Upstream: PROJ/src/iso19111/factory.cpp lines 10158-10499

//! Projected candidates for identification, read from rows.
//!
//! The first query mirrors the SQL over the conversion parameters, with an
//! extra name check. The second mirrors the text search with ordered
//! substring checks instead of `LIKE`, which ignores the case of ASCII.

use std::collections::HashSet;

use projrs_core::catalog::AuthorityCode;
use projrs_core::conversion::codes;
use projrs_core::conversion::{MethodMapping, ParameterValue};
use projrs_core::crs::ProjectedCrs;
use projrs_core::metadata::is_equivalent_name;
use projrs_core::number_format::format_number_with;
use projrs_core::unit::UnitOfMeasure;

use crate::DatabaseError;
use crate::row::{Row, RowSource, TableId, Value};
use crate::values::{code_value, is_set, number, row_text, text};

use super::{Search, id_at};

/// The degree parameters of a conversion, and the two standard parallels of a
/// Lambert conic, each with its position and value.
type Degrees = (Vec<DegreeParam>, Option<(usize, f64)>, Option<(usize, f64)>);

/// A degree parameter of a conversion.
struct DegreeParam {
    /// The position in the conversion, from 1.
    position: usize,
    /// The EPSG code.
    code: i32,
    /// The value in degrees.
    value: f64,
}
impl<R: RowSource + ?Sized> Search<'_, R> {
    /// The projected CRSs with the same method and nearly the same shape.
    ///
    /// `base` holds the identifiers of the base CRS found by `identify`.
    /// Upstream: `createProjectedCRSFromExisting(crs)`.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn projected_ids_from_existing(
        &self,
        crs: &ProjectedCrs,
        base: &[AuthorityCode],
    ) -> Result<Vec<AuthorityCode>, DatabaseError> {
        let conversion = crs.conversion();
        let method_code = conversion.method().epsg_code().unwrap_or(0);
        if method_code == 0 {
            return Ok(Vec::new());
        }
        let semi_major = crs.base().ellipsoid().semi_major_axis().value();
        let (degree, lat_first, lat_second) = degree_params(crs);
        let base_set: HashSet<(String, String)> = base
            .iter()
            .map(|id| (id.authority().to_owned(), id.code().to_owned()))
            .collect();
        let mut rows: Vec<Row> = Vec::new();
        for row in self.rows.scan(TableId::ProjectedCrs)? {
            if is_set(row.value(11))
                || !self.allows(text(row.value(0)))
                || *row.value(8) == Value::Null
            {
                continue;
            }
            if !base_set.is_empty()
                && !base_set.contains(&(text(row.value(6)).to_owned(), row_text(row.value(7))))
            {
                continue;
            }
            let key = [
                Value::text(text(row.value(8))),
                code_value(&row_text(row.value(9))),
            ];
            let conv_row = match self.rows.row(TableId::ConversionTable, &key)? {
                Some(conv_row) => conv_row,
                None => continue,
            };
            if text(conv_row.value(4)) != "EPSG"
                || row_text(conv_row.value(5)) != method_code.to_string()
            {
                continue;
            }
            let Some(ellipsoid_major) = self.ellipsoid_major_of(&row)? else {
                continue;
            };
            if (ellipsoid_major - semi_major).abs() > 1e-4 * ellipsoid_major.abs() {
                continue;
            }
            if !params_match(&conv_row, &degree, lat_first, lat_second) {
                continue;
            }
            rows.push(row);
        }
        let mut found = Vec::new();
        for row in &rows {
            if is_equivalent_name(crs.properties().name(), text(row.value(2))) {
                found.push(id_at(row, 0));
            }
        }
        if !found.is_empty() {
            return Ok(found);
        }
        let mut out: Vec<AuthorityCode> = Vec::new();
        if rows.len() <= 200 {
            out.extend(rows.iter().map(|row| id_at(row, 0)));
        }
        let text_rows = self.projected_ids_by_text(crs, &base_set, method_code)?;
        if text_rows.len() <= 200 {
            out.extend(text_rows);
        }
        Ok(out)
    }

    /// The semi-major axis of the ellipsoid of a projected CRS row.
    fn ellipsoid_major_of(&self, row: &Row) -> Result<Option<f64>, DatabaseError> {
        let key = [
            Value::text(text(row.value(6))),
            code_value(&row_text(row.value(7))),
        ];
        let geodetic = match self.rows.row(TableId::GeodeticCrs, &key)? {
            Some(geodetic) => geodetic,
            None => return Ok(None),
        };
        let key = [
            Value::text(text(geodetic.value(7))),
            code_value(&row_text(geodetic.value(8))),
        ];
        let datum = match self.rows.row(TableId::GeodeticDatum, &key)? {
            Some(datum) => datum,
            None => return Ok(None),
        };
        let key = [
            Value::text(text(datum.value(4))),
            code_value(&row_text(datum.value(5))),
        ];
        let ellipsoid = match self.rows.row(TableId::Ellipsoid, &key)? {
            Some(ellipsoid) => ellipsoid,
            None => return Ok(None),
        };
        Ok(number(ellipsoid.value(6)))
    }

    /// The projected CRSs whose stored text holds the shape of a CRS.
    ///
    /// This mirrors the second query of `createProjectedCRSFromExisting`,
    /// with ordered substring checks instead of `LIKE`.
    fn projected_ids_by_text(
        &self,
        crs: &ProjectedCrs,
        base: &HashSet<(String, String)>,
        method_code: i32,
    ) -> Result<Vec<AuthorityCode>, DatabaseError> {
        let conversion = crs.conversion();
        let method_name = conversion.method().properties().name().to_owned();
        let mapping = MethodMapping::from_code(method_code);
        let semi_major = crs.base().ellipsoid().semi_major_axis().si_value();
        let semi_text = format_number_with(semi_major, 10);
        let projected_unit = crs
            .coordinate_system()
            .axes()
            .first()
            .map_or(UnitOfMeasure::METRE, |axis| axis.unit().clone());
        let angular_unit = if crs.base().is_geographic() {
            crs.base()
                .coordinate_system()
                .axes()
                .first()
                .map_or(UnitOfMeasure::DEGREE, |axis| axis.unit().clone())
        } else {
            UnitOfMeasure::DEGREE
        };
        let false_easting = conversion
            .measure(codes::PARAMETER_FALSE_EASTING)
            .or_else(|| conversion.measure(codes::PARAMETER_EASTING_FALSE_ORIGIN))
            .map(|measure| format_number_with(measure.convert_to(&projected_unit), 10));
        let latitude = conversion
            .measure(codes::PARAMETER_LATITUDE_OF_NATURAL_ORIGIN)
            .or_else(|| conversion.measure(codes::PARAMETER_LATITUDE_FALSE_ORIGIN))
            .map(|measure| format_number_with(measure.convert_to(&angular_unit), 10));
        // The patterns, each as parts that must appear in this order.
        let semi_part = format!(",{semi_text}");
        let wkt2 = vec![semi_part.clone(), method_name];
        // Upstream writes the pseudo Mercator as a Mercator in WKT 1.
        let wkt1 = if method_code == codes::METHOD_POPULAR_VISUALISATION_PSEUDO_MERCATOR {
            Some("Mercator_1SP")
        } else {
            mapping.and_then(|mapping| mapping.wkt1_name)
        }
        .map(|name| vec![semi_part.clone(), name.to_owned()]);
        let esri = conversion.esri_method_name(Some(crs)).map(|name| {
            let mut parts = vec![semi_part.clone(), name.to_owned()];
            parts.extend(false_easting.map(|value| format!("PARAMETER[\"False_Easting\",{value}")));
            parts.extend(latitude.map(|value| format!("PARAMETER[\"Latitude_Of_Origin\",{value}")));
            parts
        });
        let patterns: Vec<Vec<String>> = [Some(wkt2), wkt1, esri]
            .into_iter()
            .flatten()
            .map(|parts| parts.iter().map(|part| part.to_ascii_lowercase()).collect())
            .collect();
        // For a PROJ string: the projection, and the size or the name of the
        // ellipsoid.
        let proj = mapping.and_then(|mapping| mapping.proj_name).map(|name| {
            let ellipsoid = crs.base().ellipsoid().proj_name();
            let mut sizes = vec![format!("={semi_text}")];
            sizes.extend(ellipsoid.map(|(id, _)| format!("={id}").to_ascii_lowercase()));
            (format!("proj={name}").to_ascii_lowercase(), sizes)
        });
        let mut out = Vec::new();
        for row in self.rows.scan(TableId::ProjectedCrs)? {
            if is_set(row.value(11))
                || !self.allows(text(row.value(0)))
                || *row.value(8) != Value::Null
            {
                continue;
            }
            if !base.is_empty()
                && !base.contains(&(text(row.value(6)).to_owned(), row_text(row.value(7))))
            {
                continue;
            }
            let definition = text(row.value(10)).to_ascii_lowercase();
            let has_proj = proj.as_ref().is_some_and(|(name, sizes)| {
                definition.contains(name) && sizes.iter().any(|size| definition.contains(size))
            });
            if has_proj
                || patterns
                    .iter()
                    .any(|parts| contains_in_order(&definition, parts))
            {
                out.push(id_at(&row, 0));
            }
        }
        Ok(out)
    }
}

/// The degree parameters of a conversion, with the standard parallels aside.
///
/// Stops at the first parameter without an EPSG code or a number, as upstream
/// does.
fn degree_params(crs: &ProjectedCrs) -> Degrees {
    let mut degree = Vec::new();
    let mut lat_first = None;
    let mut lat_second = None;
    let base_unit = crs
        .base()
        .coordinate_system()
        .axes()
        .first()
        .map(|axis| axis.unit());
    let method_code = crs.conversion().method().epsg_code().unwrap_or(0);
    for (index, value) in crs.conversion().values().iter().enumerate() {
        let position = index + 1;
        let Some(code) = value.parameter.epsg_code().filter(|code| *code > 0) else {
            break;
        };
        let ParameterValue::Measure(measure) = &value.value else {
            break;
        };
        if measure.unit() == &UnitOfMeasure::DEGREE && base_unit == Some(measure.unit()) {
            if method_code == codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP
                && code == codes::PARAMETER_LATITUDE_1ST_STD_PARALLEL
            {
                lat_first = Some((position, measure.value()));
            } else if method_code == codes::METHOD_LAMBERT_CONIC_CONFORMAL_2SP
                && code == codes::PARAMETER_LATITUDE_2ND_STD_PARALLEL
            {
                lat_second = Some((position, measure.value()));
            } else {
                degree.push(DegreeParam {
                    position,
                    code,
                    value: measure.value(),
                });
            }
        }
    }
    (degree, lat_first, lat_second)
}

/// Returns whether a stored conversion holds the degree parameters.
fn params_match(
    row: &Row,
    degree: &[DegreeParam],
    lat_first: Option<(usize, f64)>,
    lat_second: Option<(usize, f64)>,
) -> bool {
    for param in degree {
        if param_text(row, param.position, "auth_name") != "EPSG"
            || param_text(row, param.position, "code") != param.code.to_string()
            || !in_range(param_number(row, param.position), param.value)
        {
            return false;
        }
    }
    if let (Some((first, first_value)), Some((second, second_value))) = (lat_first, lat_second) {
        if param_text(row, first, "auth_name") != "EPSG"
            || param_text(row, first, "code")
                != codes::PARAMETER_LATITUDE_1ST_STD_PARALLEL.to_string()
            || param_text(row, second, "auth_name") != "EPSG"
            || param_text(row, second, "code")
                != codes::PARAMETER_LATITUDE_2ND_STD_PARALLEL.to_string()
        {
            return false;
        }
        let first_stored = param_number(row, first);
        let second_stored = param_number(row, second);
        let direct = in_range(first_stored, first_value) && in_range(second_stored, second_value);
        let swapped = in_range(first_stored, second_value) && in_range(second_stored, first_value);
        if !(direct || swapped) {
            return false;
        }
    }
    true
}

/// The text of a stored conversion parameter column.
fn param_text(row: &Row, position: usize, column: &str) -> String {
    let columns = TableId::ConversionTable.columns();
    let name = format!("param{position}_{column}");
    columns
        .iter()
        .position(|column| *column == name)
        .map_or_else(String::new, |index| row_text(row.value(index)))
}

/// The stored value of a conversion parameter.
fn param_number(row: &Row, position: usize) -> Option<f64> {
    let columns = TableId::ConversionTable.columns();
    let name = format!("param{position}_value");
    columns
        .iter()
        .position(|column| *column == name)
        .and_then(|index| number(row.value(index)))
}

/// Returns whether a stored value is within one of the wanted value.
fn in_range(stored: Option<f64>, wanted: f64) -> bool {
    stored.is_some_and(|stored| (stored - wanted).abs() <= 1.0)
}

/// Returns whether the parts appear in the text in order.
fn contains_in_order(text: &str, parts: &[String]) -> bool {
    let mut rest = text;
    for part in parts {
        let Some(index) = rest.find(part.as_str()) else {
            return false;
        };
        rest = &rest[index + part.len()..];
    }
    true
}
