// Upstream: PROJ/src/iso19111/factory.cpp
//
//! Object insertion statements.

use projrs_core::datum::EllipsoidDefinition;
use projrs_core::datum::PrimeMeridian;

use crate::DatabaseError;
use crate::row::{Row, RowSource, TableId, Value};
use crate::values::{code_value, is_set, number, row_text, text};

use super::InsertObject;
use super::codes::has_row;
use super::compound::get_insert_statements_for_compound_crs;
use super::crs::{get_insert_statements_for_geodetic_crs, get_insert_statements_for_projected_crs};
use super::datum::{
    get_insert_statements_for_datum_ensemble, get_insert_statements_for_geodetic_datum,
    get_insert_statements_for_vertical_datum,
};
use super::format::{SqlArg, format_number, format_statement};
use super::identify::{has_crs_under, identify_ellipsoid, identify_prime_meridian};
use super::session::InsertSession;
use super::units_cs::identify_or_insert_unit;
use super::vertical::get_insert_statements_for_vertical_crs;

fn allowed(auth_name: &str, allowed_authorities: &[String], object_auth_name: &str) -> bool {
    auth_name == object_auth_name || allowed_authorities.iter().any(|a| a == auth_name)
}

fn find_scope<R: RowSource>(
    session: &InsertSession<'_, R>,
    scope: &str,
    allowed_authorities: &[String],
    object_auth_name: &str,
) -> Result<Option<(String, String)>, DatabaseError> {
    let mut candidates = Vec::new();
    for row in session.scan(TableId::Scope)? {
        if text(row.value(2)) != scope || is_set(row.value(3)) {
            continue;
        }
        let auth = text(row.value(0));
        if !allowed(auth, allowed_authorities, object_auth_name) {
            continue;
        }
        candidates.push((auth.to_owned(), row_text(row.value(1))));
    }
    candidates.sort_by(|a, b| {
        let oa = if a.0 == "EPSG" { 0 } else { 1 };
        let ob = if b.0 == "EPSG" { 0 } else { 1 };
        oa.cmp(&ob)
            .then_with(|| a.0.cmp(&b.0))
            .then_with(|| a.1.cmp(&b.1))
    });
    Ok(candidates.into_iter().next())
}

fn find_extent<R: RowSource>(
    session: &InsertSession<'_, R>,
    bbox: &projrs_core::metadata::GeographicBoundingBox,
    allowed_authorities: &[String],
    object_auth_name: &str,
) -> Result<Option<(String, String)>, DatabaseError> {
    let mut candidates = Vec::new();
    for row in session.scan(TableId::Extent)? {
        if is_set(row.value(9)) {
            continue;
        }
        let south = number(row.value(4)).unwrap_or(f64::NAN);
        let north = number(row.value(5)).unwrap_or(f64::NAN);
        let west = number(row.value(6)).unwrap_or(f64::NAN);
        let east = number(row.value(7)).unwrap_or(f64::NAN);
        if south != bbox.south()
            || north != bbox.north()
            || west != bbox.west()
            || east != bbox.east()
        {
            continue;
        }
        let auth = text(row.value(0));
        if !allowed(auth, allowed_authorities, object_auth_name) {
            continue;
        }
        candidates.push((auth.to_owned(), row_text(row.value(1))));
    }
    candidates.sort_by(|a, b| {
        let oa = if a.0 == "EPSG" { 0 } else { 1 };
        let ob = if b.0 == "EPSG" { 0 } else { 1 };
        oa.cmp(&ob)
            .then_with(|| a.0.cmp(&b.0))
            .then_with(|| a.1.cmp(&b.1))
    });
    Ok(candidates.into_iter().next())
}

/// Identifies or inserts usage rows for an object.
///
/// Returns the new statements.
///
/// # Errors
/// Returns an error if reading fails.
pub fn identify_or_insert_usages<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    object_auth_name: &str,
    object_code: &str,
    table_name: &str,
    allowed_authorities: &[String],
    domains: &[projrs_core::object::ObjectDomain],
) -> Result<Vec<String>, DatabaseError> {
    let mut sql = Vec::new();
    let mut usage_code = "USAGE_".to_owned();
    let upper_table_name = table_name.to_uppercase();
    if !object_code.starts_with(&upper_table_name) {
        usage_code.push_str(&upper_table_name);
        usage_code.push('_');
    }
    usage_code.push_str(object_code);

    if domains.is_empty() {
        sql.push(format_statement(
            "INSERT INTO usage VALUES('%q','%q','%q','%q','%q','PROJ','EXTENT_UNKNOWN','PROJ','SCOPE_UNKNOWN');",
            &[
                SqlArg::Text(object_auth_name),
                SqlArg::Text(&usage_code),
                SqlArg::Text(table_name),
                SqlArg::Text(object_auth_name),
                SqlArg::Text(object_code),
            ],
        )?);
        session.push_row(
            TableId::Usage,
            Row::from_iter([
                Value::text(object_auth_name),
                Value::text(&usage_code),
                Value::text(table_name),
                Value::text(object_auth_name),
                code_value(object_code),
                Value::text("PROJ"),
                Value::text("EXTENT_UNKNOWN"),
                Value::text("PROJ"),
                Value::text("SCOPE_UNKNOWN"),
            ]),
        );
        return Ok(sql);
    }

    for (usage_counter, domain) in (1_i64..).zip(domains) {
        let (scope_auth_name, scope_code) = if let Some(scope) = domain.scope() {
            if let Some((auth, code)) =
                find_scope(session, scope, allowed_authorities, object_auth_name)?
            {
                (auth, code)
            } else {
                let scope_auth_name = object_auth_name.to_owned();
                let scope_code = format!("SCOPE_{table_name}_{object_code}");
                sql.push(format_statement(
                    "INSERT INTO scope VALUES('%q','%q','%q',0);",
                    &[
                        SqlArg::Text(&scope_auth_name),
                        SqlArg::Text(&scope_code),
                        SqlArg::Text(scope),
                    ],
                )?);
                session.push_row(
                    TableId::Scope,
                    Row::from_iter([
                        Value::text(&scope_auth_name),
                        code_value(&scope_code),
                        Value::text(scope),
                        Value::Integer(0),
                    ]),
                );
                (scope_auth_name, scope_code)
            }
        } else {
            ("PROJ".to_owned(), "SCOPE_UNKNOWN".to_owned())
        };

        let mut extent_auth_name = "PROJ".to_owned();
        let mut extent_code = "EXTENT_UNKNOWN".to_owned();
        if let Some(extent) = domain.domain_of_validity()
            && let Some(bbox) = extent.geographic_elements().first()
        {
            if let Some((auth, code)) =
                find_extent(session, bbox, allowed_authorities, object_auth_name)?
            {
                extent_auth_name = auth;
                extent_code = code;
            } else {
                extent_auth_name = object_auth_name.to_owned();
                extent_code = format!("EXTENT_{table_name}_{object_code}");
                let description = extent.description().unwrap_or("unknown");
                let description = if description.is_empty() {
                    "unknown"
                } else {
                    description
                };
                sql.push(format_statement(
                    "INSERT INTO extent VALUES('%q','%q','%q','%q',%f,%f,%f,%f,0);",
                    &[
                        SqlArg::Text(&extent_auth_name),
                        SqlArg::Text(&extent_code),
                        SqlArg::Text(description),
                        SqlArg::Text(description),
                        SqlArg::Float(bbox.south()),
                        SqlArg::Float(bbox.north()),
                        SqlArg::Float(bbox.west()),
                        SqlArg::Float(bbox.east()),
                    ],
                )?);
                session.push_row(
                    TableId::Extent,
                    Row::from_iter([
                        Value::text(&extent_auth_name),
                        code_value(&extent_code),
                        Value::text(description),
                        Value::text(description),
                        Value::Real(bbox.south()),
                        Value::Real(bbox.north()),
                        Value::Real(bbox.west()),
                        Value::Real(bbox.east()),
                        Value::Null,
                        Value::Integer(0),
                    ]),
                );
            }
        }

        if domains.len() > 1 {
            usage_code.push('_');
            usage_code.push_str(&usage_counter.to_string());
        }
        sql.push(format_statement(
            "INSERT INTO usage VALUES('%q','%q','%q','%q','%q','%q','%q','%q','%q');",
            &[
                SqlArg::Text(object_auth_name),
                SqlArg::Text(&usage_code),
                SqlArg::Text(table_name),
                SqlArg::Text(object_auth_name),
                SqlArg::Text(object_code),
                SqlArg::Text(&extent_auth_name),
                SqlArg::Text(&extent_code),
                SqlArg::Text(&scope_auth_name),
                SqlArg::Text(&scope_code),
            ],
        )?);
        session.push_row(
            TableId::Usage,
            Row::from_iter([
                Value::text(object_auth_name),
                Value::text(&usage_code),
                Value::text(table_name),
                Value::text(object_auth_name),
                code_value(object_code),
                Value::text(&extent_auth_name),
                code_value(&extent_code),
                Value::text(&scope_auth_name),
                code_value(&scope_code),
            ]),
        );
    }
    Ok(sql)
}

/// Returns insert statements for a prime meridian.
///
/// # Errors
/// Returns an error if reading fails.
pub fn get_insert_statements_for_prime_meridian<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    pm: &PrimeMeridian,
    auth_name: &str,
    code: &str,
    allowed_authorities: &[String],
) -> Result<Vec<String>, DatabaseError> {
    if identify_prime_meridian(session, pm, allowed_authorities, auth_name)?
        == Some((auth_name.to_owned(), code.to_owned()))
    {
        return Ok(Vec::new());
    }
    if has_row(session, TableId::PrimeMeridian, auth_name, code)? {
        return Ok(Vec::new());
    }

    let mut sql = Vec::new();
    let (uom_auth_name, uom_code, mut unit_sql) =
        identify_or_insert_unit(session, pm.longitude().unit(), auth_name)?;
    sql.append(&mut unit_sql);
    sql.push(format_statement(
        "INSERT INTO prime_meridian VALUES('%q','%q','%q',%f,'%q','%q',0);",
        &[
            SqlArg::Text(auth_name),
            SqlArg::Text(code),
            SqlArg::Text(pm.properties().name()),
            SqlArg::Float(pm.longitude().value()),
            SqlArg::Text(&uom_auth_name),
            SqlArg::Text(&uom_code),
        ],
    )?);
    session.push_row(
        TableId::PrimeMeridian,
        Row::from_iter([
            Value::text(auth_name),
            code_value(code),
            Value::text(pm.properties().name()),
            Value::Real(pm.longitude().value()),
            Value::text(&uom_auth_name),
            code_value(&uom_code),
            Value::Integer(0),
        ]),
    );
    Ok(sql)
}

/// Returns insert statements for an ellipsoid.
///
/// # Errors
/// Returns an error if reading fails.
pub fn get_insert_statements_for_ellipsoid<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    ellipsoid: &EllipsoidDefinition,
    auth_name: &str,
    code: &str,
    allowed_authorities: &[String],
) -> Result<Vec<String>, DatabaseError> {
    if identify_ellipsoid(session, ellipsoid, allowed_authorities, auth_name)?
        == Some((auth_name.to_owned(), code.to_owned()))
    {
        return Ok(Vec::new());
    }
    if has_row(session, TableId::Ellipsoid, auth_name, code)? {
        return Ok(Vec::new());
    }

    let mut sql = Vec::new();

    let semi_major = ellipsoid.semi_major_axis();
    let semi_major_metre = semi_major.si_value();
    let tolerance = 0.005f64;
    let mut body_auth_name = None;
    let mut body_code = None;
    for row in session.scan(TableId::CelestialBody)? {
        let Some(value) = number(row.value(3)) else {
            continue;
        };
        let rel_error = ((value - semi_major_metre) / value).abs();
        if rel_error <= tolerance {
            body_auth_name = Some(text(row.value(0)).to_owned());
            body_code = Some(row_text(row.value(1)));
            break;
        }
    }
    let (body_auth_name, body_code) = if let (Some(auth), Some(code)) = (body_auth_name, body_code)
    {
        (auth, code)
    } else {
        let body_auth_name = auth_name.to_owned();
        let body_code = format!("BODY_{code}");
        let body_name = format!("Body of {}", ellipsoid.properties().name());
        sql.push(format_statement(
            "INSERT INTO celestial_body VALUES('%q','%q','%q',%f);",
            &[
                SqlArg::Text(&body_auth_name),
                SqlArg::Text(&body_code),
                SqlArg::Text(&body_name),
                SqlArg::Float(semi_major_metre),
            ],
        )?);
        session.push_row(
            TableId::CelestialBody,
            Row::from_iter([
                Value::text(&body_auth_name),
                code_value(&body_code),
                Value::text(&body_name),
                Value::Real(semi_major_metre),
            ]),
        );
        (body_auth_name, body_code)
    };

    let (uom_auth_name, uom_code, mut unit_sql) =
        identify_or_insert_unit(session, semi_major.unit(), auth_name)?;
    sql.append(&mut unit_sql);
    let (inv_flattening, semi_minor_axis) =
        if ellipsoid.is_sphere() || ellipsoid.semi_minor_axis().is_some() {
            (
                None::<f64>,
                Some(ellipsoid.computed_semi_minor_axis().value()),
            )
        } else {
            (Some(ellipsoid.computed_inverse_flattening()), None::<f64>)
        };
    let inv_flattening_text = inv_flattening.map_or_else(|| "NULL".to_owned(), format_number);
    let semi_minor_axis_text = semi_minor_axis.map_or_else(|| "NULL".to_owned(), format_number);
    // The row holds the same numbers: real values, or NULL.
    let (inv_flattening_row, semi_minor_axis_row) = (
        inv_flattening.map(Value::Real).unwrap_or(Value::Null),
        semi_minor_axis.map(Value::Real).unwrap_or(Value::Null),
    );
    sql.push(format_statement(
        "INSERT INTO ellipsoid VALUES('%q','%q','%q','%q','%q','%q',%f,'%q','%q',%s,%s,0);",
        &[
            SqlArg::Text(auth_name),
            SqlArg::Text(code),
            SqlArg::Text(ellipsoid.properties().name()),
            SqlArg::Text(""),
            SqlArg::Text(&body_auth_name),
            SqlArg::Text(&body_code),
            SqlArg::Float(semi_major.value()),
            SqlArg::Text(&uom_auth_name),
            SqlArg::Text(&uom_code),
            SqlArg::Text(&inv_flattening_text),
            SqlArg::Text(&semi_minor_axis_text),
        ],
    )?);
    session.push_row(
        TableId::Ellipsoid,
        Row::from_iter([
            Value::text(auth_name),
            code_value(code),
            Value::text(ellipsoid.properties().name()),
            Value::text(""),
            Value::text(&body_auth_name),
            code_value(&body_code),
            Value::Real(semi_major.value()),
            Value::text(&uom_auth_name),
            code_value(&uom_code),
            inv_flattening_row,
            semi_minor_axis_row,
            Value::Integer(0),
        ]),
    );
    Ok(sql)
}

/// Top-level insert statement generation.
///
/// Nothing is returned for a CRS that is already known under the code.
///
/// # Errors
/// Returns an error if reading fails or the object kind is unsupported.
pub fn get_insert_statements_for<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    object: &InsertObject<'_>,
    auth_name: &str,
    code: &str,
    numeric_code: bool,
    allowed_authorities: &[String],
) -> Result<Vec<String>, DatabaseError> {
    let is_known = match object {
        InsertObject::GeodeticCrs(crs) => has_crs_under(
            session,
            |catalog| crs.identify(catalog),
            allowed_authorities,
            auth_name,
            code,
        )?,
        InsertObject::ProjectedCrs(crs) => has_crs_under(
            session,
            |catalog| crs.identify(catalog),
            allowed_authorities,
            auth_name,
            code,
        )?,
        InsertObject::VerticalCrs(crs) => has_crs_under(
            session,
            |catalog| crs.identify(catalog),
            allowed_authorities,
            auth_name,
            code,
        )?,
        InsertObject::CompoundCrs(crs) => has_crs_under(
            session,
            |catalog| crs.identify(catalog),
            allowed_authorities,
            auth_name,
            code,
        )?,
        _ => false,
    };
    if is_known {
        return Ok(Vec::new());
    }
    match object {
        InsertObject::PrimeMeridian(pm) => get_insert_statements_for_prime_meridian(
            session,
            pm,
            auth_name,
            code,
            allowed_authorities,
        ),
        InsertObject::Ellipsoid(ell) => {
            get_insert_statements_for_ellipsoid(session, ell, auth_name, code, allowed_authorities)
        }
        InsertObject::GeodeticDatum(datum) => get_insert_statements_for_geodetic_datum(
            session,
            datum,
            auth_name,
            code,
            numeric_code,
            allowed_authorities,
        ),
        InsertObject::VerticalDatum(datum) => get_insert_statements_for_vertical_datum(
            session,
            datum,
            auth_name,
            code,
            allowed_authorities,
        ),
        InsertObject::DatumEnsemble(ensemble) => get_insert_statements_for_datum_ensemble(
            session,
            ensemble,
            auth_name,
            code,
            numeric_code,
            allowed_authorities,
        ),
        InsertObject::GeodeticCrs(crs) => get_insert_statements_for_geodetic_crs(
            session,
            crs,
            auth_name,
            code,
            numeric_code,
            allowed_authorities,
        ),
        InsertObject::ProjectedCrs(crs) => get_insert_statements_for_projected_crs(
            session,
            crs,
            auth_name,
            code,
            numeric_code,
            allowed_authorities,
        ),
        InsertObject::VerticalCrs(crs) => get_insert_statements_for_vertical_crs(
            session,
            crs,
            auth_name,
            code,
            numeric_code,
            allowed_authorities,
        ),
        InsertObject::CompoundCrs(crs) => get_insert_statements_for_compound_crs(
            session,
            crs,
            auth_name,
            code,
            numeric_code,
            allowed_authorities,
        ),
        _ => Err(DatabaseError::Invalid {
            reason: "getInsertStatementsFor(): unhandled type of object".to_owned(),
        }),
    }
}
