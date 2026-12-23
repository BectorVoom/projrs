// Upstream: PROJ/src/iso19111/factory.cpp lines 6347-7100

//! Coordinate operations.

use std::sync::Arc;

use projrs_core::CoreError;
use projrs_core::catalog::CatalogError;
use projrs_core::conversion::{
    ConcatenatedOperation, Conversion, ConversionOperation, CoordinateOperation, GridAlternative,
    OperationMethod, OperationParameter, OperationParameterValue, ParameterValue,
    ProjBasedOperation, Transformation, fix_steps, substitute_grid_names, substitute_velocity_grid,
};
use projrs_core::crs::Crs;
use projrs_core::metadata::{Identifier, PositionalAccuracy};
use projrs_core::number_format::format_number;
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::unit::Measure;
use projrs_core::wkt::{WktObject, WktReader};

use crate::row::{Row, RowSource, TableId, Value};
use crate::values::{as_sqlite_text, code_value, row_text};

use super::system::row_slots;
use super::{Builder, is_set, number, opt_string, source, text};

const KIND: &str = "coordinate operation";

/// The tables of the SQL view `coordinate_operation_with_conversion_view`.
const TABLES: [TableId; 5] = [
    TableId::GridTransformation,
    TableId::HelmertTransformationTable,
    TableId::OtherTransformation,
    TableId::ConcatenatedOperation,
    TableId::ConversionTable,
];

/// EPSG methods of `other_transformation` that do not change the datum: axis
/// order reversals, changes of the vertical unit, and height depth reversal.
const CONVERSION_METHODS: [&str; 5] = ["9843", "9844", "1069", "1104", "1068"];

/// Where an operation is used.
#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum Place {
    Alone,
    /// In a concatenated operation, which cannot contain another one.
    Step,
}

impl<R: RowSource> Builder<'_, R> {
    /// An operation in this authority.
    pub(super) fn coordinate_operation(
        &self,
        code: &str,
        place: Place,
        use_proj_names: bool,
    ) -> Result<CoordinateOperation, CatalogError> {
        let mut found = None;
        for table in TABLES {
            if let Some(row) = self.find(table, code)? {
                found = Some((table, row));
                break;
            }
        }
        let Some((table, row)) = found else {
            return Err(self.missing(code, KIND));
        };
        let built = match table {
            TableId::ConversionTable => self.conversion(code).map(|conversion| {
                CoordinateOperation::Conversion(ConversionOperation::new((*conversion).clone()))
            }),
            TableId::HelmertTransformationTable => self.helmert(code, &row),
            TableId::GridTransformation => self.grid_transformation(code, &row, use_proj_names),
            TableId::OtherTransformation => self.other_transformation(code, &row, use_proj_names),
            TableId::ConcatenatedOperation if place == Place::Alone => {
                self.concatenated(code, &row, use_proj_names)
            }
            _ => Err(self.invalid(code, KIND, "a step cannot be a concatenated operation")),
        };
        // A missing part means that the operation is broken, not missing.
        built.map_err(|error| match error {
            CatalogError::NotFound { id, kind } => {
                self.invalid(code, KIND, format!("no {kind} found for {id}"))
            }
            other => other,
        })
    }

    fn helmert(&self, code: &str, row: &Row) -> Result<CoordinateOperation, CatalogError> {
        let method_name = self.name(
            TableId::CoordinateOperationMethod,
            text(row.value(4)),
            &row_text(row.value(5)),
        )?;
        let has = |column: usize| opt_string(row.value(column)).is_some();
        let unit_at = |column: usize| {
            self.at(text(row.value(column)))
                .unit(&row_text(row.value(column + 1)))
        };
        let measure = |column: usize, unit: &_| {
            number(row.value(column))
                .map(as_sqlite_text)
                .map(|value| Measure::new(value, Clone::clone(unit)))
                .ok_or_else(|| self.invalid(code, KIND, "bad value of a parameter"))
        };
        let mut values = Vec::new();
        let mut add = |parameter: i32, value: Measure| {
            if let Some(parameter) = OperationParameter::from_code(parameter) {
                values.push(OperationParameterValue {
                    parameter,
                    value: ParameterValue::Measure(value),
                });
            }
        };

        // Translations, in one unit.
        let unit = unit_at(14)?;
        for (parameter, column) in [(8605, 11), (8606, 12), (8607, 13)] {
            add(parameter, measure(column, &unit)?);
        }
        // Rotations and the scale difference.
        if has(16) {
            let unit = unit_at(19)?;
            for (parameter, column) in [(8608, 16), (8609, 17), (8610, 18)] {
                add(parameter, measure(column, &unit)?);
            }
            add(8611, measure(21, &unit_at(22)?)?);
        }
        if has(24) {
            // Changes over time.
            let unit = unit_at(27)?;
            for (parameter, column) in [(1040, 24), (1041, 25), (1042, 26)] {
                add(parameter, measure(column, &unit)?);
            }
            let unit = unit_at(32)?;
            for (parameter, column) in [(1043, 29), (1044, 30), (1045, 31)] {
                add(parameter, measure(column, &unit)?);
            }
            add(1046, measure(34, &unit_at(35)?)?);
            add(1047, measure(37, &unit_at(38)?)?);
        } else if has(38) {
            add(1049, measure(37, &unit_at(38)?)?);
        } else if has(40) {
            // Molodensky-Badekas: the point about which the rotation turns.
            let unit = unit_at(43)?;
            for (parameter, column) in [(8617, 40), (8618, 41), (8667, 42)] {
                add(parameter, measure(column, &unit)?);
            }
        }

        let (source_crs, target_crs) = self.ends(row, 6)?;
        let properties = self.operation_properties(code, row, is_set(row.value(46)));
        let method = method(
            text(row.value(4)),
            &row_text(row.value(5)),
            method_name.as_str(),
        );
        let mut operation = Transformation::new(properties, source_crs, target_crs, method, values);
        if let Some(accuracy) = accuracy(row.value(10)) {
            operation = operation.with_accuracy(accuracy);
        }
        if let Some(version) = opt_string(row.value(45)) {
            operation = operation.with_version(version);
        }
        for domain in self.usages("helmert_transformation", code)? {
            operation = operation.with_domain(domain);
        }
        Ok(CoordinateOperation::Transformation(operation))
    }

    fn grid_transformation(
        &self,
        code: &str,
        row: &Row,
        use_proj_names: bool,
    ) -> Result<CoordinateOperation, CatalogError> {
        let mut values = vec![file_parameter(row, 12)];
        if !row_text(row.value(19)).is_empty() {
            values.push(file_parameter(row, 16));
        }
        values.extend(self.numeric_parameters(code, row, 20, 2)?);
        let (source_crs, target_crs) = self.ends(row, 7)?;
        let interpolation = self.optional_crs(row, 32)?;
        let properties = self.operation_properties(code, row, is_set(row.value(35)));
        let method_name = text(row.value(6));
        let method = method(text(row.value(4)), &row_text(row.value(5)), method_name);
        let is_point_motion = method_name.starts_with("Point motion");
        if is_point_motion && !source_crs.is_equivalent_to(&target_crs, Criterion::Strict, None) {
            let reason = "a point motion needs the same source and target CRS";
            return Err(self.invalid(code, KIND, reason));
        }
        let mut operation = Transformation::new(properties, source_crs, target_crs, method, values);
        // A point motion has no interpolation CRS.
        if let Some(crs) = interpolation
            && !is_point_motion
        {
            operation = operation.with_interpolation_crs(crs);
        }
        if let Some(accuracy) = accuracy(row.value(11)) {
            operation = operation.with_accuracy(accuracy);
        }
        if let Some(version) = opt_string(row.value(34)) {
            operation = operation.with_version(version);
        }
        for domain in self.usages("grid_transformation", code)? {
            operation = operation.with_domain(domain);
        }
        if !use_proj_names {
            return Ok(if is_point_motion {
                CoordinateOperation::PointMotion(operation)
            } else {
                CoordinateOperation::Transformation(operation)
            });
        }
        let find = |name: &str| self.grid_alternative(name);
        if is_point_motion {
            substitute_velocity_grid(operation, &find)
                .map_err(|error: Failure| error.into_catalog(self, code))
        } else {
            substitute_grid_names(operation, &find)
                .map_err(|error: Failure| error.into_catalog(self, code))
        }
    }

    fn other_transformation(
        &self,
        code: &str,
        row: &Row,
        use_proj_names: bool,
    ) -> Result<CoordinateOperation, CatalogError> {
        let mut values = self.numeric_parameters(code, row, 12, 9)?;
        if !row_text(row.value(69)).is_empty() {
            values.push(file_parameter(row, 66));
        }
        let (source_crs, target_crs) = self.ends(row, 7)?;
        let interpolation = self.optional_crs(row, 70)?;
        let properties = self.operation_properties(code, row, is_set(row.value(73)));
        let version = opt_string(row.value(72));
        let accuracy = accuracy(row.value(11));
        let domains = self.usages("other_transformation", code)?;
        let (authority, method_code) = (text(row.value(4)), row_text(row.value(5)));
        let method_name = text(row.value(6));

        if authority == "PROJ" && method_code == "PROJString" {
            let mut operation =
                ProjBasedOperation::new(properties, method_name, source_crs, target_crs)
                    .map_err(|error| self.invalid(code, KIND, error))?;
            if let Some(crs) = interpolation {
                operation = operation.with_interpolation_crs(crs);
            }
            if let Some(accuracy) = accuracy {
                operation = operation.with_accuracy(accuracy);
            }
            if let Some(version) = version {
                operation = operation.with_version(version);
            }
            for domain in domains {
                operation = operation.with_domain(domain);
            }
            return Ok(CoordinateOperation::ProjBased(operation));
        }
        if authority == "PROJ" && method_code == "WKT" {
            return self.wkt_operation(code, method_name, source_crs, target_crs, interpolation);
        }

        let method = method(authority, &method_code, method_name);
        if authority == "EPSG" && CONVERSION_METHODS.contains(&method_code.as_str()) {
            let mut conversion = Conversion::new(properties, method, values);
            for domain in domains {
                conversion = conversion.with_domain(domain);
            }
            if let Some(crs) = interpolation {
                conversion = conversion.with_interpolation_crs(crs);
            }
            let mut operation =
                ConversionOperation::new(conversion).with_crs(source_crs, target_crs);
            if let Some(version) = version {
                operation = operation.with_version(version);
            }
            return Ok(CoordinateOperation::Conversion(operation));
        }
        let mut operation = Transformation::new(properties, source_crs, target_crs, method, values);
        if let Some(crs) = interpolation {
            operation = operation.with_interpolation_crs(crs);
        }
        if let Some(accuracy) = accuracy {
            operation = operation.with_accuracy(accuracy);
        }
        if let Some(version) = version {
            operation = operation.with_version(version);
        }
        for domain in domains {
            operation = operation.with_domain(domain);
        }
        if !use_proj_names {
            return Ok(CoordinateOperation::Transformation(operation));
        }
        substitute_grid_names(operation, &|name: &str| self.grid_alternative(name))
            .map_err(|error: Failure| error.into_catalog(self, code))
    }

    /// The operation of a WKT text, between the CRSs of its row.
    fn wkt_operation(
        &self,
        code: &str,
        definition: &str,
        source_crs: Arc<Crs>,
        target_crs: Arc<Crs>,
        interpolation: Option<Arc<Crs>>,
    ) -> Result<CoordinateOperation, CatalogError> {
        let parsed = WktReader::new()
            .read(definition)
            .map_err(|error| self.invalid(code, KIND, error))?;
        Ok(match parsed.value {
            WktObject::PointMotion(motion) => {
                // A point motion has no interpolation CRS; the epochs stay
                // those of the text.
                let mut operation = CoordinateOperation::PointMotion(motion);
                operation.set_crs(source_crs, target_crs);
                operation
            }
            WktObject::Transformation(transformation) => {
                let mut operation = Transformation::new(
                    transformation.properties().clone(),
                    source_crs,
                    target_crs,
                    transformation.method().clone(),
                    transformation.values().to_vec(),
                );
                if let Some(crs) = interpolation {
                    operation = operation.with_interpolation_crs(crs);
                }
                for accuracy in transformation.accuracies() {
                    operation = operation.with_accuracy(accuracy.clone());
                }
                if let Some(version) = transformation.version() {
                    operation = operation.with_version(version);
                }
                for domain in transformation.domains() {
                    operation = operation.with_domain(domain.clone());
                }
                CoordinateOperation::Transformation(operation)
            }
            WktObject::Conversion(mut conversion) => {
                if let Some(crs) = interpolation {
                    conversion = conversion.with_interpolation_crs(crs);
                }
                CoordinateOperation::Conversion(
                    ConversionOperation::new(conversion).with_crs(source_crs, target_crs),
                )
            }
            WktObject::InverseConversion(mut operation) => {
                if let Some(crs) = interpolation {
                    operation.set_interpolation_crs(crs);
                }
                operation.set_crs(source_crs, target_crs);
                operation
            }
            WktObject::ConcatenatedOperation(chain) => {
                let mut operation = CoordinateOperation::Concatenated(chain);
                operation.set_crs(source_crs, target_crs);
                operation
            }
            _ => {
                let reason = "WKT string does not express a coordinate operation";
                return Err(self.invalid(code, KIND, reason));
            }
        })
    }

    fn concatenated(
        &self,
        code: &str,
        row: &Row,
        use_proj_names: bool,
    ) -> Result<CoordinateOperation, CatalogError> {
        let key = [Value::text(self.authority), code_value(code)];
        let mut steps: Vec<Row> = self
            .rows
            .scan(TableId::ConcatenatedOperationStep)
            .map_err(source)?
            .into_iter()
            .filter(|step| {
                key.iter()
                    .enumerate()
                    .all(|(column, value)| step.value(column).compare(value).is_eq())
            })
            .collect();
        steps.sort_by(|a, b| a.value(2).compare(b.value(2)));

        let mut operations = Vec::new();
        let mut directions = 0;
        for step in &steps {
            let operation = self.at(text(step.value(3))).coordinate_operation(
                &row_text(step.value(4)),
                Place::Step,
                use_proj_names,
            )?;
            let direction = text(step.value(5));
            if matches!(direction, "forward" | "reverse") {
                directions += 1;
            }
            operations.push(if direction == "reverse" {
                operation
                    .inverse()
                    .map_err(|error| self.invalid(code, KIND, error))?
            } else {
                operation
            });
        }
        if directions > 0 && directions != steps.len() {
            let reason = "not all steps have a defined direction";
            return Err(self.invalid(code, KIND, reason));
        }
        let (source_crs, target_crs) = self.ends(row, 4)?;
        fix_steps(&source_crs, &target_crs, &mut operations, directions == 0)
            .map_err(|error| self.invalid(code, KIND, error))?;

        let properties = self.operation_properties(code, row, is_set(row.value(10)));
        let accuracies = match opt_string(row.value(8)) {
            Some(_) => accuracy(row.value(8)).into_iter().collect(),
            None => summed_accuracy(&operations).into_iter().collect(),
        };
        let mut operation = ConcatenatedOperation::new(properties, operations, accuracies)
            .map_err(|error| self.invalid(code, KIND, error))?;
        if let Some(version) = opt_string(row.value(9)) {
            operation = operation.with_version(version);
        }
        for domain in self.usages("concatenated_operation", code)? {
            operation = operation.with_domain(domain);
        }
        Ok(CoordinateOperation::Concatenated(operation))
    }

    /// The name, identifier, and remarks from the first columns of a row.
    fn operation_properties(&self, code: &str, row: &Row, deprecated: bool) -> ObjectProperties {
        self.properties(
            code,
            text(row.value(2)),
            deprecated,
            Some(text(row.value(3))),
        )
    }

    /// The source and target CRS, from 4 columns.
    fn ends(&self, row: &Row, column: usize) -> Result<(Arc<Crs>, Arc<Crs>), CatalogError> {
        let crs = |column: usize| {
            self.at(text(row.value(column)))
                .crs(&row_text(row.value(column + 1)))
                .map(Arc::new)
        };
        Ok((crs(column)?, crs(column + 2)?))
    }

    fn optional_crs(&self, row: &Row, column: usize) -> Result<Option<Arc<Crs>>, CatalogError> {
        let authority = text(row.value(column));
        if authority.is_empty() {
            return Ok(None);
        }
        let crs = self.at(authority).crs(&row_text(row.value(column + 1)))?;
        Ok(Some(Arc::new(crs)))
    }

    /// Parameters with a number, from groups of 6 columns.
    fn numeric_parameters(
        &self,
        code: &str,
        row: &Row,
        start: usize,
        count: usize,
    ) -> Result<Vec<OperationParameterValue>, CatalogError> {
        row_slots(row, start, 6, count)
            .iter()
            .map(|slot| {
                let id = (text(&slot[0]), row_text(&slot[1]));
                self.parameter(code, id, text(&slot[2]), &slot[3..])
            })
            .collect()
    }

    fn grid_alternative(&self, name: &str) -> Result<Option<GridAlternative>, Failure> {
        let row = self
            .rows
            .row(TableId::GridAlternatives, &[Value::text(name)])
            .map_err(source)
            .map_err(Failure::Catalog)?;
        Ok(row
            .filter(|row| !text(row.value(1)).is_empty())
            .map(|row| GridAlternative {
                name: text(row.value(1)).to_owned(),
                format: text(row.value(3)).to_owned(),
                is_inverse: is_set(row.value(5)),
            }))
    }
}

/// Why grid names could not be replaced.
enum Failure {
    Catalog(CatalogError),
    Core(CoreError),
}

impl From<CoreError> for Failure {
    fn from(error: CoreError) -> Self {
        Self::Core(error)
    }
}

impl Failure {
    fn into_catalog<R: RowSource>(self, builder: &Builder<'_, R>, code: &str) -> CatalogError {
        match self {
            Self::Catalog(error) => error,
            Self::Core(error) => builder.invalid(code, KIND, error),
        }
    }
}

/// The parameter of a grid file, from the columns of authority, code, name, and
/// file name.
fn file_parameter(row: &Row, column: usize) -> OperationParameterValue {
    let properties = ObjectProperties::new(text(row.value(column + 2))).with_id(Identifier::new(
        text(row.value(column)),
        row_text(row.value(column + 1)),
    ));
    OperationParameterValue {
        parameter: OperationParameter::new(properties),
        value: ParameterValue::FileName(row_text(row.value(column + 3))),
    }
}

fn method(authority: &str, code: &str, name: &str) -> OperationMethod {
    OperationMethod::new(ObjectProperties::new(name).with_id(Identifier::new(authority, code)))
}

/// The accuracy of a row. 999 means unknown.
fn accuracy(value: &Value) -> Option<PositionalAccuracy> {
    opt_string(value)
        .filter(|accuracy| accuracy != "999.0")
        .map(PositionalAccuracy::new)
}

/// The sum of the accuracies of the steps, if all are known. A conversion is
/// exact.
fn summed_accuracy(operations: &[CoordinateOperation]) -> Option<PositionalAccuracy> {
    let mut total = None;
    for operation in operations {
        match operation.accuracies() {
            [accuracy] => {
                let value: f64 = accuracy.value().parse().ok()?;
                total = Some(total.map_or(value, |total| total + value));
            }
            _ if operation.as_conversion().is_some() => {
                total = total.or(Some(0.0));
            }
            _ => return None,
        }
    }
    total.map(|total| PositionalAccuracy::new(format_number(total)))
}
