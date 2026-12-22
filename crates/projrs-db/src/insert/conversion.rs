// Upstream: PROJ/src/iso19111/factory.cpp
//
//! Conversion insertion statements.

use projrs_core::conversion::{Conversion, MethodMapping, ParameterValue};
use projrs_core::object::ObjectDomain;

use crate::DatabaseError;
use crate::row::{Row, RowSource, TableId, Value};
use crate::values::code_value;

use super::codes::has_row;
use super::format::{SqlArg, format_statement};
use super::objects::identify_or_insert_usages;
use super::session::InsertSession;
use super::units_cs::identify_or_insert_unit;

/// The most parameters a conversion insert holds.
const MAX_PARAMS: usize = 7;

/// Returns insert statements for the conversion of a projected CRS.
///
/// Returns the authority, the code, and the new statements.
///
/// # Errors
/// Returns an error if reading fails or the method cannot be inserted.
pub(crate) fn get_insert_statements_for_conversion<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    conversion: &Conversion,
    auth_name: &str,
    code: &str,
    domains: &[ObjectDomain],
    allowed_authorities: &[String],
) -> Result<(String, String, Vec<String>), DatabaseError> {
    let mut sql = Vec::new();
    let method = conversion.method();
    let (method_auth_name, method_code, mut mapping) = if let Some(id) =
        method.properties().identifiers().first()
    {
        (
            id.code_space().unwrap_or("").to_owned(),
            id.code().to_owned(),
            None,
        )
    } else if let Some(epsg_code) = method.epsg_code().filter(|epsg_code| *epsg_code > 0) {
        ("EPSG".to_owned(), epsg_code.to_string(), None)
    } else {
        match MethodMapping::of(method).filter(|mapping| mapping.proj_name.is_some()) {
            Some(mapping) => {
                let mut method_code = mapping.proj_name.unwrap_or_default().to_owned();
                if let Some(extra) = mapping.proj_extra {
                    method_code.push(' ');
                    method_code.push_str(extra);
                }
                ("PROJ".to_owned(), method_code, Some(mapping))
            }
            None => {
                return Err(DatabaseError::Invalid {
                    reason: "Cannot insert projection with method without identifier".to_owned(),
                });
            }
        }
    };
    if mapping.is_none() {
        mapping = if method_auth_name == "EPSG" {
            method_code
                .parse::<i32>()
                .ok()
                .and_then(MethodMapping::from_code)
        } else {
            MethodMapping::from_wkt2_name(method.properties().name())
        };
    }

    let src_values = conversion.values();
    if src_values.len() > MAX_PARAMS {
        return Err(DatabaseError::Invalid {
            reason: "Cannot insert projection with more than 7 parameters".to_owned(),
        });
    }
    // Put the parameters in the reference order of the method.
    let mut ordered: Vec<&projrs_core::conversion::OperationParameterValue> = Vec::new();
    if let Some(mapping) = mapping {
        for param_mapping in mapping.parameters {
            for value in src_values {
                if value.parameter.properties().name() == param_mapping.wkt2_name {
                    ordered.push(value);
                }
            }
        }
    }
    let ordered: Vec<&projrs_core::conversion::OperationParameterValue> =
        if ordered.len() != src_values.len() {
            src_values.iter().collect()
        } else {
            ordered
        };

    sql.push(format_statement(
        "INSERT INTO conversion VALUES('%q','%q','%q','','%q','%q','%q'",
        &[
            SqlArg::Text(auth_name),
            SqlArg::Text(code),
            SqlArg::Text(conversion.properties().name()),
            SqlArg::Text(&method_auth_name),
            SqlArg::Text(&method_code),
            SqlArg::Text(method.properties().name()),
        ],
    )?);
    let mut tail = String::new();
    let mut param_rows: Vec<[Value; 5]> = Vec::new();
    for value in &ordered {
        let param = &value.parameter;
        let (param_auth_name, param_code) =
            if let Some(id) = param.properties().identifiers().first() {
                (
                    id.code_space().unwrap_or("").to_owned(),
                    id.code().to_owned(),
                )
            } else if let Some(epsg_code) = param.epsg_code().filter(|epsg_code| *epsg_code > 0) {
                ("EPSG".to_owned(), epsg_code.to_string())
            } else {
                return Err(DatabaseError::Invalid {
                    reason: "Cannot insert projection with method parameter without identifier"
                        .to_owned(),
                });
            };
        let (param_value, param_unit) = match &value.value {
            ParameterValue::Measure(measure) => (measure.value(), measure.unit()),
            _ => {
                return Err(DatabaseError::Invalid {
                    reason: "Cannot insert projection with non-OperationParameterValue".to_owned(),
                });
            }
        };
        let (uom_auth_name, uom_code, mut unit_sql) =
            identify_or_insert_unit(session, param_unit, auth_name)?;
        sql.append(&mut unit_sql);
        tail.push_str(&format_statement(
            ",'%q','%q','%q',%f,'%q','%q'",
            &[
                SqlArg::Text(&param_auth_name),
                SqlArg::Text(&param_code),
                SqlArg::Text(param.properties().name()),
                SqlArg::Float(param_value),
                SqlArg::Text(&uom_auth_name),
                SqlArg::Text(&uom_code),
            ],
        )?);
        param_rows.push([
            Value::text(&param_auth_name),
            code_value(&param_code),
            Value::Real(param_value),
            Value::text(&uom_auth_name),
            code_value(&uom_code),
        ]);
    }
    for _ in ordered.len()..MAX_PARAMS {
        tail.push_str(",NULL,NULL,NULL,NULL,NULL,NULL");
        param_rows.push([
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
            Value::Null,
        ]);
    }
    tail.push_str(",0);");
    let last = sql.len() - 1;
    sql[last].push_str(&tail);

    sql.extend(identify_or_insert_usages(
        session,
        auth_name,
        code,
        "conversion",
        allowed_authorities,
        domains,
    )?);

    // The rows mirror the INSTEAD OF triggers of the `conversion` view: new
    // methods and parameters get their own rows, and the table row holds the
    // values without the names.
    if !has_row(
        session,
        TableId::ConversionMethod,
        &method_auth_name,
        &method_code,
    )? {
        session.push_row(
            TableId::ConversionMethod,
            Row::from_iter([
                Value::text(&method_auth_name),
                code_value(&method_code),
                Value::text(method.properties().name()),
            ]),
        );
    }
    for (value, row) in ordered.iter().zip(param_rows.iter()) {
        let (param_auth_text, param_code_text) = (value_text(&row[0]), value_text(&row[1]));
        if !has_row(
            session,
            TableId::ConversionParam,
            &param_auth_text,
            &param_code_text,
        )? {
            session.push_row(
                TableId::ConversionParam,
                Row::from_iter([
                    row[0].clone(),
                    row[1].clone(),
                    Value::text(value.parameter.properties().name()),
                ]),
            );
        }
    }
    let mut row_values = vec![
        Value::text(auth_name),
        code_value(code),
        Value::text(conversion.properties().name()),
        Value::text(""),
        Value::text(&method_auth_name),
        code_value(&method_code),
    ];
    for slot in param_rows {
        row_values.extend(slot);
    }
    row_values.push(Value::Integer(0));
    session.push_row(TableId::ConversionTable, Row::from_iter(row_values));

    Ok((auth_name.to_owned(), code.to_owned(), sql))
}

/// The text of a row value that holds an authority or a code.
fn value_text(value: &Value) -> String {
    match value {
        Value::Text(text) => text.to_string(),
        Value::Integer(number) => number.to_string(),
        Value::Real(number) => number.to_string(),
        Value::Null => String::new(),
    }
}
