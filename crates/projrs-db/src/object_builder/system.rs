// Upstream: PROJ/src/iso19111/factory.cpp lines 5261-5480

//! Coordinate systems and conversions.

use std::sync::Arc;

use projrs_core::catalog::CatalogError;
use projrs_core::conversion::{
    Conversion, OperationMethod, OperationParameter, OperationParameterValue, ParameterValue,
};
use projrs_core::coordinate_system::{Axis, AxisDirection, CoordinateSystem, CoordinateSystemKind};
use projrs_core::metadata::Identifier;
use projrs_core::object::ObjectProperties;
use projrs_core::unit::{Measure, UnitOfMeasure};

use crate::row::{IndexId, Row, RowSource, TableId, Value};

use super::base::normalize_measure;
use super::{Builder, code_value, is_set, source, text};
use crate::values::row_text;

impl<R: RowSource> Builder<'_, R> {
    /// A coordinate system in this authority.
    pub(super) fn coordinate_system(&self, code: &str) -> Result<CoordinateSystem, CatalogError> {
        const KIND: &str = "coordinate system";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.system,
            || {
                let row = self.need(TableId::CoordinateSystem, code, KIND)?;
                let kind_name = text(row.value(2));
                let key = [Value::text(self.authority), code_value(code)];
                let mut rows = self
                    .rows
                    .rows_by(IndexId::AxisByCoordinateSystem, &key)
                    .map_err(source)?;
                if rows.is_empty() {
                    return Err(self.missing(code, KIND));
                }
                rows.sort_by(|a, b| a.value(7).compare(b.value(7)));
                let kind = CoordinateSystemKind::from_name(kind_name)
                    .ok_or_else(|| self.invalid(code, KIND, format!("unknown kind {kind_name}")))?;
                let axes = rows
                    .iter()
                    .map(|row| self.axis(row, kind, code))
                    .collect::<Result<Vec<_>, _>>()?;
                let properties =
                    ObjectProperties::new("").with_id(Identifier::new(self.authority, code));
                if kind == CoordinateSystemKind::Cartesian {
                    CoordinateSystem::with_any_units(kind, properties, axes)
                } else {
                    CoordinateSystem::new(kind, properties, axes)
                }
                .map_err(|problem| self.invalid(code, KIND, problem))
            },
        )
    }

    /// One axis of the coordinate system with a code.
    fn axis(
        &self,
        row: &Row,
        kind: CoordinateSystemKind,
        code: &str,
    ) -> Result<Axis, CatalogError> {
        let failed = |reason: String| self.invalid(code, "coordinate system", reason);
        let unit = match text(row.value(8)) {
            "" if kind == CoordinateSystemKind::Ordinal => UnitOfMeasure::NONE,
            "" => return Err(failed("an axis has no unit".to_owned())),
            authority => self.at(authority).unit(&row_text(row.value(9)))?,
        };
        let orientation = text(row.value(4));
        let (direction, meridian) = axis_direction(orientation)
            .ok_or_else(|| failed(format!("unknown axis direction: {orientation}")))?;
        let axis = Axis::new(
            ObjectProperties::new(text(row.value(2))),
            text(row.value(3)),
            direction,
            unit,
        );
        Ok(match meridian {
            Some(longitude) => axis.with_meridian(longitude),
            None => axis,
        })
    }

    /// A conversion in this authority.
    pub(super) fn conversion(&self, code: &str) -> Result<Arc<Conversion>, CatalogError> {
        const KIND: &str = "conversion";
        self.cached(
            code,
            KIND,
            |cache| &mut cache.conversion,
            || {
                let Some(row) = self.find(TableId::ConversionTable, code)? else {
                    // Conversions with the methods Change of Vertical Unit and
                    // Height Depth Reversal are in `other_transformation`.
                    return self.conversion_from_other(code);
                };
                // The names are in two other tables. The SQL view `conversion`
                // joins them.
                let method = (text(row.value(4)), row_text(row.value(5)));
                let method_name = self.name(TableId::ConversionMethod, method.0, &method.1)?;
                let mut values = Vec::new();
                for slot in row_slots(&row, 6, 5, 7) {
                    let id = (text(&slot[0]), row_text(&slot[1]));
                    let name = self.name(TableId::ConversionParam, id.0, &id.1)?;
                    values.push(self.parameter(code, id, &name, &slot[2..])?);
                }
                let properties = self.properties(
                    code,
                    text(row.value(2)),
                    is_set(row.value(41)),
                    Some(text(row.value(3))),
                );
                self.conversion_of(
                    "conversion",
                    code,
                    properties,
                    (method, &method_name),
                    values,
                )
            },
        )
    }

    /// A conversion from `other_transformation`. The other rows of that table
    /// are transformations, which come in Phase 2.
    fn conversion_from_other(&self, code: &str) -> Result<Arc<Conversion>, CatalogError> {
        const KIND: &str = "conversion";
        let row = self.need(TableId::OtherTransformation, code, KIND)?;
        let method = (text(row.value(4)), row_text(row.value(5)));
        // Height Depth Reversal, and Change of Vertical Unit with and without
        // a factor.
        if method.0 != "EPSG" || !matches!(method.1.as_str(), "1068" | "1069" | "1104") {
            return Err(self.missing(code, KIND));
        }
        let mut values = Vec::new();
        for slot in row_slots(&row, 12, 6, 9) {
            let id = (text(&slot[0]), row_text(&slot[1]));
            values.push(self.parameter(code, id, text(&slot[2]), &slot[3..])?);
        }
        let properties = self.properties(
            code,
            text(row.value(2)),
            is_set(row.value(73)),
            Some(text(row.value(3))),
        );
        let method = (method, text(row.value(6)));
        self.conversion_of("other_transformation", code, properties, method, values)
    }

    fn conversion_of(
        &self,
        table: &str,
        code: &str,
        properties: ObjectProperties,
        ((authority, method), name): ((&str, String), &str),
        values: Vec<OperationParameterValue>,
    ) -> Result<Arc<Conversion>, CatalogError> {
        let mut method_properties = ObjectProperties::new(name);
        if !authority.is_empty() {
            method_properties = method_properties.with_id(Identifier::new(authority, &method));
        }
        let method = OperationMethod::new(method_properties);
        let mut conversion = Conversion::new(properties, method, values);
        for domain in self.usages(table, code)? {
            conversion = conversion.with_domain(domain);
        }
        Ok(Arc::new(conversion))
    }

    /// The name of a method or parameter, or empty if it has no row.
    pub(super) fn name(
        &self,
        table: TableId,
        authority: &str,
        code: &str,
    ) -> Result<String, CatalogError> {
        let row = self.at(authority).find(table, code)?;
        Ok(row.map_or_else(String::new, |row| text(row.value(2)).to_owned()))
    }

    /// A parameter from the columns value, unit authority, and unit code.
    pub(super) fn parameter(
        &self,
        code: &str,
        (authority, parameter): (&str, String),
        name: &str,
        columns: &[Value],
    ) -> Result<OperationParameterValue, CatalogError> {
        let (value, unit) = normalize_measure(&row_text(&columns[0]), &row_text(&columns[2]))
            .ok_or_else(|| {
                let reason = format!("bad value of parameter {name}");
                self.invalid(code, "conversion", reason)
            })?;
        let unit = self.at(text(&columns[1])).unit(&unit)?;
        Ok(OperationParameterValue {
            parameter: OperationParameter::new(
                ObjectProperties::new(name).with_id(Identifier::new(authority, &parameter)),
            ),
            value: ParameterValue::Measure(Measure::new(value, unit)),
        })
    }
}

/// The columns of the parameters in a row, up to the first empty one.
pub(super) fn row_slots(row: &Row, start: usize, width: usize, count: usize) -> Vec<Vec<Value>> {
    (0..count)
        .map(|slot| start + slot * width)
        .take_while(|&first| !text(row.value(first)).is_empty())
        .map(|first| {
            (first..first + width)
                .map(|i| row.value(i).clone())
                .collect()
        })
        .collect()
}

/// An axis direction and an optional meridian for pole axes.
fn axis_direction(orientation: &str) -> Option<(AxisDirection, Option<Measure>)> {
    if let Some(direction) = AxisDirection::from_name(orientation) {
        return Some((direction, None));
    }
    if orientation == "Geocentre > equator/0\u{b0}E" {
        return Some((AxisDirection::GeocentricX, None));
    }
    if orientation == "Geocentre > equator/90\u{b0}E" {
        return Some((AxisDirection::GeocentricY, None));
    }
    if orientation == "Geocentre > north pole" {
        return Some((AxisDirection::GeocentricZ, None));
    }
    if let Some(rest) = orientation.strip_prefix("North along ") {
        let direction = AxisDirection::North;
        return Some((direction, meridian_of(rest)));
    }
    if let Some(rest) = orientation.strip_prefix("South along ") {
        let direction = AxisDirection::South;
        return Some((direction, meridian_of(rest)));
    }
    None
}

/// A meridian written like `90°E`.
///
/// A number that cannot be read gives no meridian, like upstream's
/// `createMeridian`, which returns null then.
fn meridian_of(text: &str) -> Option<Measure> {
    let degree = "\u{b0}";
    text.strip_suffix(&format!("{degree}W"))
        .and_then(|value| value.parse::<f64>().ok())
        .map(|value| Measure::new(-value, UnitOfMeasure::DEGREE))
        .or_else(|| {
            text.strip_suffix(&format!("{degree}E"))
                .and_then(|value| value.parse::<f64>().ok())
                .map(|value| Measure::new(value, UnitOfMeasure::DEGREE))
        })
}
