// Upstream: PROJ/src/iso19111/factory.cpp
//
//! Datum insertion statements.

use projrs_core::datum::{Datum, DatumEnsemble, GeodeticDatum, VerticalDatum};
use projrs_core::object::DateTime;
use projrs_core::unit::{Measure, UnitOfMeasure};

use crate::DatabaseError;
use crate::object_builder::ObjectCatalog;
use crate::row::{Row, RowSource, TableId, Value};
use crate::values::code_value;

use super::ObjectKind;
use super::codes::suggests_code_for;
use super::format::{SqlArg, format_number, format_statement};
use super::identify::{
    identify_datum, identify_ellipsoid, identify_ensemble, identify_geodetic_datum,
    identify_prime_meridian, identify_vertical_datum,
};
use super::objects::{
    get_insert_statements_for_ellipsoid, get_insert_statements_for_prime_meridian,
    identify_or_insert_usages,
};
use super::session::InsertSession;

/// Formats an anchor epoch as upstream `anchorEpochToStr` does.
fn anchor_epoch_to_str(val: f64) -> String {
    format!("{val:.3}")
}

/// A date as SQL text and as a row value: quoted text, or NULL.
fn date_parts(date: Option<&DateTime>) -> (String, Value) {
    match date {
        Some(date) => {
            let sql = format!("'{}'", date.as_str().replace('\'', "''"));
            (sql, Value::text(date.as_str()))
        }
        None => ("NULL".to_owned(), Value::Null),
    }
}

/// A frame reference epoch as SQL text and as a row value.
fn frame_epoch_parts(epoch: Option<&Measure>) -> (String, Value) {
    match epoch {
        Some(epoch) => (format_number(epoch.value()), Value::Real(epoch.value())),
        None => ("NULL".to_owned(), Value::Null),
    }
}

/// An anchor epoch in years as SQL text and as a row value.
fn anchor_epoch_parts(epoch: Option<&Measure>) -> (String, Value) {
    match epoch {
        Some(epoch) => {
            let years = epoch.convert_to(&UnitOfMeasure::YEAR);
            (anchor_epoch_to_str(years), Value::Real(years))
        }
        None => ("NULL".to_owned(), Value::Null),
    }
}

fn anchor_arg(anchor: &str) -> Option<&str> {
    if anchor.is_empty() {
        None
    } else {
        Some(anchor)
    }
}

/// Returns insert statements for a geodetic reference frame/datum.
///
/// # Errors
/// Returns an error if reading fails.
pub fn get_insert_statements_for_geodetic_datum<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    datum: &GeodeticDatum,
    auth_name: &str,
    code: &str,
    numeric_code: bool,
    allowed_authorities: &[String],
) -> Result<Vec<String>, DatabaseError> {
    if identify_geodetic_datum(session, datum, allowed_authorities, auth_name)?
        == Some((auth_name.to_owned(), code.to_owned()))
    {
        return Ok(Vec::new());
    }
    let mut sql = Vec::new();

    let ellipsoid = datum.ellipsoid();
    let (ellipsoid_auth_name, ellipsoid_code) = if let Some(found) =
        identify_ellipsoid(session, ellipsoid, allowed_authorities, auth_name)?
    {
        found
    } else {
        let ellipsoid_auth_name = auth_name.to_owned();
        let ellipsoid_code = if numeric_code {
            suggests_code_for(
                session,
                ObjectKind::Ellipsoid,
                ellipsoid.properties().name(),
                &ellipsoid_auth_name,
                true,
            )?
        } else {
            format!("ELLPS_{code}")
        };
        sql.extend(get_insert_statements_for_ellipsoid(
            session,
            ellipsoid,
            &ellipsoid_auth_name,
            &ellipsoid_code,
            allowed_authorities,
        )?);
        (ellipsoid_auth_name, ellipsoid_code)
    };

    let pm = datum.prime_meridian();
    let (pm_auth_name, pm_code) = if let Some(found) =
        identify_prime_meridian(session, pm, allowed_authorities, auth_name)?
    {
        found
    } else {
        let pm_auth_name = auth_name.to_owned();
        let pm_code = if numeric_code {
            suggests_code_for(
                session,
                ObjectKind::PrimeMeridian,
                pm.properties().name(),
                &pm_auth_name,
                true,
            )?
        } else {
            format!("PM_{code}")
        };
        sql.extend(get_insert_statements_for_prime_meridian(
            session,
            pm,
            &pm_auth_name,
            &pm_code,
            allowed_authorities,
        )?);
        (pm_auth_name, pm_code)
    };

    let (publication_date_sql, publication_date_row) = date_parts(datum.publication_date());
    let (frame_epoch_sql, frame_epoch_row) = frame_epoch_parts(datum.frame_reference_epoch());
    let anchor = datum.anchor().unwrap_or("");
    let (anchor_epoch_sql, anchor_epoch_row) = anchor_epoch_parts(datum.anchor_epoch());
    sql.push(format_statement(
        "INSERT INTO geodetic_datum VALUES('%q','%q','%q','%q','%q','%q','%q','%q',%s,%s,NULL,%Q,%s,0);",
        &[
            SqlArg::Text(auth_name),
            SqlArg::Text(code),
            SqlArg::Text(datum.properties().name()),
            SqlArg::Text(""),
            SqlArg::Text(&ellipsoid_auth_name),
            SqlArg::Text(&ellipsoid_code),
            SqlArg::Text(&pm_auth_name),
            SqlArg::Text(&pm_code),
            SqlArg::Text(&publication_date_sql),
            SqlArg::Text(&frame_epoch_sql),
            SqlArg::OptionalText(anchor_arg(anchor)),
            SqlArg::Text(&anchor_epoch_sql),
        ],
    )?);
    session.push_row(
        TableId::GeodeticDatum,
        Row::from_iter([
            Value::text(auth_name),
            code_value(code),
            Value::text(datum.properties().name()),
            Value::text(""),
            Value::text(&ellipsoid_auth_name),
            code_value(&ellipsoid_code),
            Value::text(&pm_auth_name),
            code_value(&pm_code),
            publication_date_row,
            frame_epoch_row,
            Value::Null,
            if anchor.is_empty() {
                Value::Null
            } else {
                Value::text(anchor)
            },
            anchor_epoch_row,
            Value::Integer(0),
        ]),
    );

    sql.extend(identify_or_insert_usages(
        session,
        auth_name,
        code,
        "geodetic_datum",
        allowed_authorities,
        datum.domains(),
    )?);

    Ok(sql)
}

/// Returns insert statements for a vertical reference frame/datum.
///
/// # Errors
/// Returns an error if reading fails.
pub fn get_insert_statements_for_vertical_datum<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    datum: &VerticalDatum,
    auth_name: &str,
    code: &str,
    allowed_authorities: &[String],
) -> Result<Vec<String>, DatabaseError> {
    if identify_vertical_datum(session, datum, allowed_authorities, auth_name)?
        == Some((auth_name.to_owned(), code.to_owned()))
    {
        return Ok(Vec::new());
    }
    let mut sql = Vec::new();

    let (publication_date_sql, publication_date_row) = date_parts(datum.publication_date());
    let (frame_epoch_sql, frame_epoch_row) = frame_epoch_parts(datum.frame_reference_epoch());
    let anchor = datum.anchor().unwrap_or("");
    let (anchor_epoch_sql, anchor_epoch_row) = anchor_epoch_parts(datum.anchor_epoch());
    sql.push(format_statement(
        "INSERT INTO vertical_datum VALUES('%q','%q','%q','%q',%s,%s,NULL,%Q,%s,0);",
        &[
            SqlArg::Text(auth_name),
            SqlArg::Text(code),
            SqlArg::Text(datum.properties().name()),
            SqlArg::Text(""),
            SqlArg::Text(&publication_date_sql),
            SqlArg::Text(&frame_epoch_sql),
            SqlArg::OptionalText(anchor_arg(anchor)),
            SqlArg::Text(&anchor_epoch_sql),
        ],
    )?);
    session.push_row(
        TableId::VerticalDatum,
        Row::from_iter([
            Value::text(auth_name),
            code_value(code),
            Value::text(datum.properties().name()),
            Value::text(""),
            publication_date_row,
            frame_epoch_row,
            Value::Null,
            if anchor.is_empty() {
                Value::Null
            } else {
                Value::text(anchor)
            },
            anchor_epoch_row,
            Value::Integer(0),
        ]),
    );

    sql.extend(identify_or_insert_usages(
        session,
        auth_name,
        code,
        "vertical_datum",
        allowed_authorities,
        datum.domains(),
    )?);

    Ok(sql)
}

/// Returns the table of a datum ensemble from its first member.
fn ensemble_table(ensemble: &DatumEnsemble) -> Result<(&'static str, TableId), DatabaseError> {
    match ensemble.members().first() {
        Some(Datum::Geodetic(_)) => Ok(("geodetic_datum", TableId::GeodeticDatum)),
        Some(Datum::Vertical(_)) => Ok(("vertical_datum", TableId::VerticalDatum)),
        _ => Err(DatabaseError::Invalid {
            reason: "datum ensemble has no supported members".to_owned(),
        }),
    }
}

/// Returns insert statements for a datum of either kind.
///
/// # Errors
/// Returns an error if reading fails or the kind is not supported.
pub fn get_insert_statements_for_datum<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    datum: &Datum,
    auth_name: &str,
    code: &str,
    numeric_code: bool,
    allowed_authorities: &[String],
) -> Result<Vec<String>, DatabaseError> {
    match datum {
        Datum::Geodetic(datum) => get_insert_statements_for_geodetic_datum(
            session,
            datum,
            auth_name,
            code,
            numeric_code,
            allowed_authorities,
        ),
        Datum::Vertical(datum) => {
            let _ = numeric_code;
            get_insert_statements_for_vertical_datum(
                session,
                datum,
                auth_name,
                code,
                allowed_authorities,
            )
        }
        _ => Err(DatabaseError::Invalid {
            reason: "unhandled type of datum".to_owned(),
        }),
    }
}

/// Returns insert statements for a datum ensemble.
///
/// # Errors
/// Returns an error if reading fails or the accuracy is not a number.
pub fn get_insert_statements_for_datum_ensemble<R: RowSource>(
    session: &mut InsertSession<'_, R>,
    ensemble: &DatumEnsemble,
    auth_name: &str,
    code: &str,
    numeric_code: bool,
    allowed_authorities: &[String],
) -> Result<Vec<String>, DatabaseError> {
    let (table_name, table) = ensemble_table(ensemble)?;
    let is_geodetic = table == TableId::GeodeticDatum;
    if identify_ensemble(
        session,
        ensemble,
        table_name,
        allowed_authorities,
        auth_name,
    )? == Some((auth_name.to_owned(), code.to_owned()))
    {
        return Ok(Vec::new());
    }

    let mut sql = Vec::new();
    let members = ensemble.members();
    let mut members_id: Vec<(String, String)> = Vec::new();
    for (counter, member) in (1_i64..).zip(members) {
        let member_kind = match member {
            Datum::Geodetic(_) => ObjectKind::GeodeticDatum,
            Datum::Vertical(_) => ObjectKind::VerticalDatum,
            _ => {
                return Err(DatabaseError::Invalid {
                    reason: "unhandled type of datum".to_owned(),
                });
            }
        };
        let (member_auth_name, member_code) =
            if let Some(found) = identify_datum(session, member, allowed_authorities, auth_name)? {
                found
            } else {
                let member_auth_name = auth_name.to_owned();
                let member_code = if numeric_code {
                    suggests_code_for(
                        session,
                        member_kind,
                        member.properties().name(),
                        &member_auth_name,
                        true,
                    )?
                } else {
                    format!("MEMBER_{counter}_OF_{code}")
                };
                sql.extend(get_insert_statements_for_datum(
                    session,
                    member,
                    &member_auth_name,
                    &member_code,
                    numeric_code,
                    allowed_authorities,
                )?);
                (member_auth_name, member_code)
            };
        members_id.push((member_auth_name, member_code));
    }

    let accuracy: f64 = ensemble
        .positional_accuracy()
        .value()
        .parse()
        .map_err(|_| DatabaseError::Invalid {
            reason: "positional accuracy is not a number".to_owned(),
        })?;

    // The ellipsoid and prime meridian come from the first member read back
    // from the rows, as upstream reads them through the session.
    let catalog = ObjectCatalog::new(&*session);
    if is_geodetic {
        let (member_auth, member_code) = &members_id[0];
        let first = catalog
            .geodetic_datum(member_auth, member_code)
            .map_err(|_| DatabaseError::Invalid {
                reason: "cannot read back datum member".to_owned(),
            })?;
        let (ellipsoid_auth_name, ellipsoid_code) =
            member_identifiers(first.ellipsoid().properties().identifiers())?;
        let (pm_auth_name, pm_code) =
            member_identifiers(first.prime_meridian().properties().identifiers())?;
        let anchor = first.anchor().unwrap_or("").to_owned();
        let (anchor_epoch_sql, anchor_epoch_row) = anchor_epoch_parts(first.anchor_epoch());
        sql.push(format_statement(
            "INSERT INTO geodetic_datum VALUES('%q','%q','%q','%q','%q','%q','%q','%q',NULL,NULL,%f,%Q,%s,0);",
            &[
                SqlArg::Text(auth_name),
                SqlArg::Text(code),
                SqlArg::Text(ensemble.properties().name()),
                SqlArg::Text(""),
                SqlArg::Text(&ellipsoid_auth_name),
                SqlArg::Text(&ellipsoid_code),
                SqlArg::Text(&pm_auth_name),
                SqlArg::Text(&pm_code),
                SqlArg::Float(accuracy),
                SqlArg::OptionalText(anchor_arg(&anchor)),
                SqlArg::Text(&anchor_epoch_sql),
            ],
        )?);
        session.push_row(
            TableId::GeodeticDatum,
            Row::from_iter([
                Value::text(auth_name),
                code_value(code),
                Value::text(ensemble.properties().name()),
                Value::text(""),
                Value::text(&ellipsoid_auth_name),
                code_value(&ellipsoid_code),
                Value::text(&pm_auth_name),
                code_value(&pm_code),
                Value::Null,
                Value::Null,
                Value::Real(accuracy),
                if anchor.is_empty() {
                    Value::Null
                } else {
                    Value::text(&anchor)
                },
                anchor_epoch_row,
                Value::Integer(0),
            ]),
        );
    } else {
        let (member_auth, member_code) = &members_id[0];
        let first = catalog
            .vertical_datum(member_auth, member_code)
            .map_err(|_| DatabaseError::Invalid {
                reason: "cannot read back datum member".to_owned(),
            })?;
        let anchor = first.anchor().unwrap_or("").to_owned();
        let (anchor_epoch_sql, anchor_epoch_row) = anchor_epoch_parts(first.anchor_epoch());
        sql.push(format_statement(
            "INSERT INTO vertical_datum VALUES('%q','%q','%q','%q',NULL,NULL,%f,%Q,%s,0);",
            &[
                SqlArg::Text(auth_name),
                SqlArg::Text(code),
                SqlArg::Text(ensemble.properties().name()),
                SqlArg::Text(""),
                SqlArg::Float(accuracy),
                SqlArg::OptionalText(anchor_arg(&anchor)),
                SqlArg::Text(&anchor_epoch_sql),
            ],
        )?);
        session.push_row(
            TableId::VerticalDatum,
            Row::from_iter([
                Value::text(auth_name),
                code_value(code),
                Value::text(ensemble.properties().name()),
                Value::text(""),
                Value::Null,
                Value::Null,
                Value::Real(accuracy),
                if anchor.is_empty() {
                    Value::Null
                } else {
                    Value::text(&anchor)
                },
                anchor_epoch_row,
                Value::Integer(0),
            ]),
        );
    }

    sql.extend(identify_or_insert_usages(
        session,
        auth_name,
        code,
        table_name,
        allowed_authorities,
        ensemble.domains(),
    )?);

    let member_table = if is_geodetic {
        "geodetic_datum_ensemble_member"
    } else {
        "vertical_datum_ensemble_member"
    };
    let member_table_id = if is_geodetic {
        TableId::GeodeticDatumEnsembleMember
    } else {
        TableId::VerticalDatumEnsembleMember
    };
    for (member_counter, (member_auth, member_code)) in (1_i64..).zip(members_id) {
        sql.push(format_statement(
            "INSERT INTO %s VALUES('%q','%q','%q','%q',%d);",
            &[
                SqlArg::Text(member_table),
                SqlArg::Text(auth_name),
                SqlArg::Text(code),
                SqlArg::Text(&member_auth),
                SqlArg::Text(&member_code),
                SqlArg::Int(member_counter),
            ],
        )?);
        session.push_row(
            member_table_id,
            Row::from_iter([
                Value::text(auth_name),
                code_value(code),
                Value::text(&member_auth),
                code_value(&member_code),
                Value::Integer(member_counter),
            ]),
        );
    }

    Ok(sql)
}

/// The authority and code of the first identifier of a member read back.
fn member_identifiers(
    identifiers: &[projrs_core::metadata::Identifier],
) -> Result<(String, String), DatabaseError> {
    identifiers
        .first()
        .and_then(|id| {
            id.code_space()
                .map(|space| (space.to_owned(), id.code().to_owned()))
        })
        .ok_or_else(|| DatabaseError::Invalid {
            reason: "datum member has no identifier".to_owned(),
        })
}
