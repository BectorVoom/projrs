// Upstream: PROJ/src/iso19111/factory.cpp

//! Compound CRS insertion statements.

use projrs_core::crs::{CompoundCrs, Crs};

use crate::DatabaseError;
use crate::row::{Row, RowSource, TableId, Value};
use crate::values::code_value;

use super::codes::suggests_code_for;
use super::format::{SqlArg, format_statement};
use super::identify::identify_crs;
use super::objects::get_insert_statements_for;
use super::objects::identify_or_insert_usages;
use super::session::InsertSession;
use super::{InsertObject, ObjectKind};

fn component_object<'a>(crs: &'a Crs) -> Result<(ObjectKind, InsertObject<'a>), DatabaseError> {
    match crs {
        Crs::Geodetic(crs) => Ok((ObjectKind::GeodeticCrs, InsertObject::GeodeticCrs(crs))),
        Crs::Projected(crs) => Ok((ObjectKind::ProjectedCrs, InsertObject::ProjectedCrs(crs))),
        Crs::Vertical(crs) => Ok((ObjectKind::VerticalCrs, InsertObject::VerticalCrs(crs))),
        Crs::Compound(crs) => Ok((ObjectKind::CompoundCrs, InsertObject::CompoundCrs(crs))),
        _ => Err(DatabaseError::Invalid {
            reason: "getInsertStatementsFor(): unhandled type of object".to_owned(),
        }),
    }
}

/// Returns insert statements for a compound CRS.
///
/// # Errors
/// Returns an error if reading fails or there are not two components.
pub fn get_insert_statements_for_compound_crs<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    crs: &CompoundCrs,
    auth_name: &str,
    code: &str,
    numeric_code: bool,
    allowed_authorities: &[String],
) -> Result<Vec<String>, DatabaseError> {
    let components = crs.components();
    if components.len() != 2 {
        return Err(DatabaseError::Invalid {
            reason: "Cannot insert compound CRS with number of components != 2".to_owned(),
        });
    }
    let mut sql = Vec::new();
    let mut components_id: Vec<(String, String)> = Vec::new();
    for (counter, component) in (1_i64..).zip(components) {
        let found = identify_crs(
            session,
            |catalog| component.identify(catalog),
            allowed_authorities,
            auth_name,
        )?;
        // A bound component counts as its base, as upstream inserts the base.
        let owned_base;
        let component = match component.as_ref() {
            Crs::Bound(bound) => {
                owned_base = bound.base_with_bound_crs();
                &owned_base
            }
            other => other,
        };
        let (kind, object) = component_object(component)?;
        let (comp_auth_name, comp_code) = match found {
            Some(found) => found,
            None => {
                let comp_auth_name = auth_name.to_owned();
                let comp_code = if numeric_code {
                    suggests_code_for(
                        session,
                        kind,
                        component.properties().name(),
                        &comp_auth_name,
                        true,
                    )?
                } else {
                    format!("COMPONENT_{code}_{counter}")
                };
                sql.extend(get_insert_statements_for(
                    session,
                    &object,
                    &comp_auth_name,
                    &comp_code,
                    numeric_code,
                    allowed_authorities,
                )?);
                (comp_auth_name, comp_code)
            }
        };
        components_id.push((comp_auth_name, comp_code));
    }

    sql.push(format_statement(
        "INSERT INTO compound_crs VALUES('%q','%q','%q','%q','%q','%q','%q','%q',0);",
        &[
            SqlArg::Text(auth_name),
            SqlArg::Text(code),
            SqlArg::Text(crs.properties().name()),
            SqlArg::Text(""),
            SqlArg::Text(&components_id[0].0),
            SqlArg::Text(&components_id[0].1),
            SqlArg::Text(&components_id[1].0),
            SqlArg::Text(&components_id[1].1),
        ],
    )?);
    session.push_row(
        TableId::CompoundCrs,
        Row::from_iter([
            Value::text(auth_name),
            code_value(code),
            Value::text(crs.properties().name()),
            Value::text(""),
            Value::text(&components_id[0].0),
            code_value(&components_id[0].1),
            Value::text(&components_id[1].0),
            code_value(&components_id[1].1),
            Value::Integer(0),
        ]),
    );

    sql.extend(identify_or_insert_usages(
        session,
        auth_name,
        code,
        "compound_crs",
        allowed_authorities,
        crs.domains(),
    )?);

    Ok(sql)
}
