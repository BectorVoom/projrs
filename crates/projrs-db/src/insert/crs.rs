// Upstream: PROJ/src/iso19111/factory.cpp
//
//! CRS insertion statements.

use projrs_core::crs::{Crs, DatumRef, GeodeticCrs, ProjectedCrs};

use crate::DatabaseError;
use crate::row::{Row, RowSource, TableId, Value};
use crate::values::code_value;

use super::codes::suggests_code_for;
use super::conversion::get_insert_statements_for_conversion;
use super::datum::{
    get_insert_statements_for_datum_ensemble, get_insert_statements_for_geodetic_datum,
};
use super::format::{SqlArg, format_statement};
use super::identify::{identify_crs, identify_ensemble, identify_geodetic_datum};
use super::objects::{get_insert_statements_for, identify_or_insert_usages};
use super::session::InsertSession;
use super::units_cs::identify_or_insert_coordinate_system;
use super::{InsertObject, ObjectKind};

/// Returns insert statements for a geodetic CRS.
///
/// # Errors
/// Returns an error if reading fails.
pub fn get_insert_statements_for_geodetic_crs<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    crs: &GeodeticCrs,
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
                "geodetic_datum",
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
                        ObjectKind::GeodeticDatum,
                        ensemble.properties().name(),
                        &datum_auth_name,
                        true,
                    )?
                } else {
                    format!("GEODETIC_DATUM_{code}")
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
            let found = identify_geodetic_datum(session, datum, allowed_authorities, auth_name)?;
            if let Some(found) = found {
                found
            } else {
                let datum_auth_name = auth_name.to_owned();
                let datum_code = if numeric_code {
                    suggests_code_for(
                        session,
                        ObjectKind::GeodeticDatum,
                        datum.properties().name(),
                        &datum_auth_name,
                        true,
                    )?
                } else {
                    format!("GEODETIC_DATUM_{code}")
                };
                sql.extend(get_insert_statements_for_geodetic_datum(
                    session,
                    datum,
                    &datum_auth_name,
                    &datum_code,
                    numeric_code,
                    allowed_authorities,
                )?);
                (datum_auth_name, datum_code)
            }
        }
    };

    let (cs_auth_name, cs_code, mut cs_sql) = identify_or_insert_coordinate_system(
        session,
        crs.coordinate_system(),
        "GEODETIC_CRS",
        auth_name,
        code,
    )?;
    sql.append(&mut cs_sql);

    let crs_type = if crs.coordinate_system().axes().len() == 3 {
        if crs.is_geographic() {
            "geographic 3D"
        } else {
            "geocentric"
        }
    } else {
        "geographic 2D"
    };
    sql.push(format_statement(
        "INSERT INTO geodetic_crs VALUES('%q','%q','%q','%q','%q','%q','%q','%q','%q',NULL,0);",
        &[
            SqlArg::Text(auth_name),
            SqlArg::Text(code),
            SqlArg::Text(crs.properties().name()),
            SqlArg::Text(""),
            SqlArg::Text(crs_type),
            SqlArg::Text(&cs_auth_name),
            SqlArg::Text(&cs_code),
            SqlArg::Text(&datum_auth_name),
            SqlArg::Text(&datum_code),
        ],
    )?);
    session.push_row(
        TableId::GeodeticCrs,
        Row::from_iter([
            Value::text(auth_name),
            code_value(code),
            Value::text(crs.properties().name()),
            Value::text(""),
            Value::text(crs_type),
            Value::text(&cs_auth_name),
            code_value(&cs_code),
            Value::text(&datum_auth_name),
            code_value(&datum_code),
            Value::Null,
            Value::Integer(0),
        ]),
    );

    sql.extend(identify_or_insert_usages(
        session,
        auth_name,
        code,
        "geodetic_crs",
        allowed_authorities,
        crs.domains(),
    )?);

    Ok(sql)
}

/// Returns insert statements for a projected CRS.
///
/// # Errors
/// Returns an error if reading fails or the conversion cannot be inserted.
pub fn get_insert_statements_for_projected_crs<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    crs: &ProjectedCrs,
    auth_name: &str,
    code: &str,
    numeric_code: bool,
    allowed_authorities: &[String],
) -> Result<Vec<String>, DatabaseError> {
    let mut sql = Vec::new();

    let base = crs.base();
    let geod_found = identify_crs(
        session,
        |catalog| base.identify(catalog),
        allowed_authorities,
        auth_name,
    )?;
    let (geod_auth_name, geod_code) = match geod_found {
        Some(found) => found,
        None => {
            let geod_auth_name = auth_name.to_owned();
            let geod_code = format!("GEODETIC_CRS_{code}");
            sql.extend(get_insert_statements_for(
                session,
                &InsertObject::GeodeticCrs(base),
                &geod_auth_name,
                &geod_code,
                numeric_code,
                allowed_authorities,
            )?);
            (geod_auth_name, geod_code)
        }
    };

    let conversion = crs.conversion();
    let conv_auth_name = auth_name.to_owned();
    let conv_code = if numeric_code {
        suggests_code_for(
            session,
            ObjectKind::Conversion,
            conversion.properties().name(),
            &conv_auth_name,
            true,
        )?
    } else {
        format!("CONVERSION_{code}")
    };
    let (_, _, mut conv_sql) = get_insert_statements_for_conversion(
        session,
        conversion,
        &conv_auth_name,
        &conv_code,
        crs.domains(),
        allowed_authorities,
    )?;
    sql.append(&mut conv_sql);

    let (cs_auth_name, cs_code, mut cs_sql) = identify_or_insert_coordinate_system(
        session,
        crs.coordinate_system(),
        "PROJECTED_CRS",
        auth_name,
        code,
    )?;
    sql.append(&mut cs_sql);

    sql.push(format_statement(
        "INSERT INTO projected_crs VALUES('%q','%q','%q','%q','%q','%q','%q','%q','%q','%q',NULL,0);",
        &[
            SqlArg::Text(auth_name),
            SqlArg::Text(code),
            SqlArg::Text(crs.properties().name()),
            SqlArg::Text(""),
            SqlArg::Text(&cs_auth_name),
            SqlArg::Text(&cs_code),
            SqlArg::Text(&geod_auth_name),
            SqlArg::Text(&geod_code),
            SqlArg::Text(&conv_auth_name),
            SqlArg::Text(&conv_code),
        ],
    )?);
    session.push_row(
        TableId::ProjectedCrs,
        Row::from_iter([
            Value::text(auth_name),
            code_value(code),
            Value::text(crs.properties().name()),
            Value::text(""),
            Value::text(&cs_auth_name),
            code_value(&cs_code),
            Value::text(&geod_auth_name),
            code_value(&geod_code),
            Value::text(&conv_auth_name),
            code_value(&conv_code),
            Value::Null,
            Value::Integer(0),
        ]),
    );

    sql.extend(identify_or_insert_usages(
        session,
        auth_name,
        code,
        "projected_crs",
        allowed_authorities,
        crs.domains(),
    )?);

    Ok(sql)
}

/// Returns insert statements for any supported CRS.
///
/// A bound CRS counts as its base, as upstream inserts the base.
///
/// # Errors
/// Returns an error if reading fails or the kind is not supported.
pub fn get_insert_statements_for_crs<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    crs: &Crs,
    auth_name: &str,
    code: &str,
    numeric_code: bool,
    allowed_authorities: &[String],
) -> Result<Vec<String>, DatabaseError> {
    let object = match crs {
        Crs::Geodetic(crs) => InsertObject::GeodeticCrs(crs),
        Crs::Projected(crs) => InsertObject::ProjectedCrs(crs),
        Crs::Vertical(crs) => InsertObject::VerticalCrs(crs),
        Crs::Compound(crs) => InsertObject::CompoundCrs(crs),
        Crs::Bound(bound) => {
            return get_insert_statements_for_crs(
                session,
                bound.base(),
                auth_name,
                code,
                numeric_code,
                allowed_authorities,
            );
        }
        _ => {
            return Err(DatabaseError::Invalid {
                reason: "getInsertStatementsFor(): unhandled type of object".to_owned(),
            });
        }
    };
    get_insert_statements_for(
        session,
        &object,
        auth_name,
        code,
        numeric_code,
        allowed_authorities,
    )
}
