// Upstream: PROJ/src/iso19111/factory.cpp

//! Vertical CRS insertion statements.

use projrs_core::crs::{DatumRef, VerticalCrs};

use crate::DatabaseError;
use crate::row::{Row, RowSource, TableId, Value};
use crate::values::code_value;

use super::ObjectKind;
use super::codes::suggests_code_for;
use super::datum::get_insert_statements_for_datum_ensemble;
use super::format::{SqlArg, format_statement};
use super::identify::{identify_ensemble, identify_vertical_datum};
use super::objects::identify_or_insert_usages;
use super::session::InsertSession;
use super::units_cs::identify_or_insert_coordinate_system;

/// Returns insert statements for a vertical CRS.
///
/// # Errors
/// Returns an error if reading fails.
pub fn get_insert_statements_for_vertical_crs<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    crs: &VerticalCrs,
    auth_name: &str,
    code: &str,
    numeric_code: bool,
    allowed_authorities: &[String],
) -> Result<Vec<String>, DatabaseError> {
    let mut sql = Vec::new();

    let (datum_auth_name, datum_code) = match crs.datum() {
        DatumRef::Ensemble(ensemble) => {
            let found = identify_ensemble(
                session,
                ensemble,
                "vertical_datum",
                allowed_authorities,
                auth_name,
            )?;
            if let Some(found) = found {
                found
            } else {
                let datum_auth_name = auth_name.to_owned();
                let datum_code = if numeric_code {
                    suggests_code_for(
                        session,
                        ObjectKind::VerticalDatum,
                        ensemble.properties().name(),
                        &datum_auth_name,
                        true,
                    )?
                } else {
                    format!("VERTICAL_DATUM_{code}")
                };
                sql.extend(get_insert_statements_for_datum_ensemble(
                    session,
                    ensemble,
                    &datum_auth_name,
                    &datum_code,
                    numeric_code,
                    allowed_authorities,
                )?);
                (datum_auth_name, datum_code)
            }
        }
        DatumRef::Datum(datum) => {
            let found = identify_vertical_datum(session, datum, allowed_authorities, auth_name)?;
            if let Some(found) = found {
                found
            } else {
                let datum_auth_name = auth_name.to_owned();
                let datum_code = if numeric_code {
                    suggests_code_for(
                        session,
                        ObjectKind::VerticalDatum,
                        datum.properties().name(),
                        &datum_auth_name,
                        true,
                    )?
                } else {
                    format!("VERTICAL_DATUM_{code}")
                };
                sql.extend(super::datum::get_insert_statements_for_vertical_datum(
                    session,
                    datum,
                    &datum_auth_name,
                    &datum_code,
                    allowed_authorities,
                )?);
                (datum_auth_name, datum_code)
            }
        }
    };

    let (cs_auth_name, cs_code, mut cs_sql) = identify_or_insert_coordinate_system(
        session,
        crs.coordinate_system(),
        "VERTICAL_CRS",
        auth_name,
        code,
    )?;
    sql.append(&mut cs_sql);

    sql.push(format_statement(
        "INSERT INTO vertical_crs VALUES('%q','%q','%q','%q','%q','%q','%q','%q',0);",
        &[
            SqlArg::Text(auth_name),
            SqlArg::Text(code),
            SqlArg::Text(crs.properties().name()),
            SqlArg::Text(""),
            SqlArg::Text(&cs_auth_name),
            SqlArg::Text(&cs_code),
            SqlArg::Text(&datum_auth_name),
            SqlArg::Text(&datum_code),
        ],
    )?);
    session.push_row(
        TableId::VerticalCrs,
        Row::from_iter([
            Value::text(auth_name),
            code_value(code),
            Value::text(crs.properties().name()),
            Value::text(""),
            Value::text(&cs_auth_name),
            code_value(&cs_code),
            Value::text(&datum_auth_name),
            code_value(&datum_code),
            Value::Integer(0),
        ]),
    );

    sql.extend(identify_or_insert_usages(
        session,
        auth_name,
        code,
        "vertical_crs",
        allowed_authorities,
        crs.domains(),
    )?);

    Ok(sql)
}
