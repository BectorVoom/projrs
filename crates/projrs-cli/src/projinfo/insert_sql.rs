// Upstream: PROJ/src/apps/projinfo_lib.cpp
// Upstream: PROJ/src/iso19111/factory.cpp

//! The statements that add an object to the database.

use projrs::projrs_core::crs::Crs;
use projrs::projrs_core::datum::Datum;
use projrs::projrs_core::user_input::UserObject;
use projrs::projrs_db::insert::{InsertObject, InsertSession, get_insert_statements_for};

use super::database::Session;
use super::options::Output;
use super::report::{Done, Report};

fn crs_object(crs: &Crs) -> Option<InsertObject<'_>> {
    Some(match crs {
        Crs::Geodetic(crs) => InsertObject::GeodeticCrs(crs),
        Crs::Projected(crs) => InsertObject::ProjectedCrs(crs),
        Crs::Vertical(crs) => InsertObject::VerticalCrs(crs),
        Crs::Compound(crs) => InsertObject::CompoundCrs(crs),
        Crs::Bound(bound) => return crs_object(bound.base()),
        _ => return None,
    })
}

fn insert_object(object: &UserObject) -> Option<InsertObject<'_>> {
    Some(match object {
        UserObject::Crs(crs) => return crs_object(crs),
        UserObject::PrimeMeridian(meridian) => InsertObject::PrimeMeridian(meridian),
        UserObject::Ellipsoid(ellipsoid) => InsertObject::Ellipsoid(ellipsoid),
        UserObject::Datum(Datum::Geodetic(datum)) => InsertObject::GeodeticDatum(datum),
        UserObject::Datum(Datum::Vertical(datum)) => InsertObject::VerticalDatum(datum),
        UserObject::DatumEnsemble(ensemble) => InsertObject::DatumEnsemble(ensemble),
        _ => return None,
    })
}

pub(super) fn output(
    session: &Session,
    output: &Output,
    object: &UserObject,
    report: &mut Report<'_, '_>,
) -> Result<(), Done> {
    match statements(session, output, object) {
        Ok(statements) => {
            for statement in statements {
                writeln!(report.out(), "{statement}")?;
            }
        }
        Err(error) => {
            session.has_open_sql_session.set(true);
            report.warn(format_args!("Error when exporting to SQL: {error}"))?;
        }
    }
    Ok(())
}

fn statements(
    session: &Session,
    output: &Output,
    object: &UserObject,
) -> Result<Vec<String>, String> {
    if session.has_open_sql_session.get() {
        return Err("startInsertStatementsSession() cannot be invoked until \
                    stopInsertStatementsSession() is."
            .to_owned());
    }
    let Some(object) = insert_object(object) else {
        return Err("getInsertStatementsFor(): unhandled type of object".to_owned());
    };
    let rows = session.context.rows().map_err(|error| error.to_string())?;
    let allowed = if output.allowed_authorities.is_empty() {
        vec!["EPSG".to_owned(), "PROJ".to_owned()]
    } else {
        output.allowed_authorities.clone()
    };
    let (authority, code) = output.id.clone().unwrap_or_default();
    let mut inserts = InsertSession::new(&rows);
    get_insert_statements_for(&mut inserts, &object, &authority, &code, false, &allowed)
        .map_err(|error| error.to_string())
}
