// Upstream: PROJ/src/iso19111/factory.cpp
//
//! Finds an object that is already in the database before inserting a new one.
//!
//! This ports `identifyFromNameOrCode`: first each identifier of the object
//! whose authority is allowed is built from the rows and kept when it is
//! equivalent; then each allowed authority in order is searched by name and
//! the first built candidate with identifiers that is equivalent wins.
//! Errors while building are ignored, as upstream's catch.

use std::sync::Arc;

use projrs_core::catalog::CatalogError;
use projrs_core::datum::{
    Datum, DatumEnsemble, EllipsoidDefinition, GeodeticDatum, PrimeMeridian, VerticalDatum,
};
use projrs_core::identification::{Found, IdentifyCatalog};
use projrs_core::object::{Criterion, ObjectProperties};

use crate::DatabaseError;
use crate::identify::AuthorityCatalog;
use crate::object_builder::ObjectCatalog;
use crate::row::RowSource;
use crate::search::{NameQuery, ObjectType, Search};

use super::session::InsertSession;

/// The confidence of a sure match.
const SURE: u8 = 100;

/// Runs `identify` of a CRS with the objects of each authority in turn, and
/// gives the results to `check` until it returns `true`.
fn identify_in<R: RowSource>(
    session: &InsertSession<'_, R>,
    crs: &impl Fn(Option<&dyn IdentifyCatalog>) -> Result<Vec<Found>, CatalogError>,
    allowed_authorities: &[String],
    parent_auth_name: &str,
    mut check: impl FnMut(Vec<Found>) -> bool,
) -> Result<(), DatabaseError> {
    let catalog = ObjectCatalog::new(session);
    let authorities = allowed_authorities.iter().map(String::as_str);
    for authority in authorities.chain([parent_auth_name]) {
        let view = AuthorityCatalog::new(&catalog, authority);
        if check(crs(Some(&view)).map_err(database_error)?) {
            break;
        }
    }
    Ok(())
}

fn database_error(error: CatalogError) -> DatabaseError {
    match error {
        CatalogError::Source(error) => match error.downcast::<DatabaseError>() {
            Ok(error) => *error,
            Err(error) => DatabaseError::Invalid {
                reason: error.to_string(),
            },
        },
        error => DatabaseError::Invalid {
            reason: error.to_string(),
        },
    }
}

/// Finds a CRS that is already in the database. `crs` is its `identify`.
///
/// As in upstream, the last authority with a sure match wins, and once there
/// is a match, only the first result of each later authority counts.
pub(crate) fn identify_crs<R: RowSource>(
    session: &InsertSession<'_, R>,
    crs: impl Fn(Option<&dyn IdentifyCatalog>) -> Result<Vec<Found>, CatalogError>,
    allowed_authorities: &[String],
    parent_auth_name: &str,
) -> Result<Option<(String, String)>, DatabaseError> {
    let mut known = None;
    identify_in(
        session,
        &crs,
        allowed_authorities,
        parent_auth_name,
        |results| {
            for found in results {
                if found.confidence == SURE
                    && let Some(id) = found.crs.properties().identifiers().first()
                {
                    let authority = id.code_space().unwrap_or_default();
                    known = Some((authority.to_owned(), id.code().to_owned()));
                    break;
                }
                if known.is_some() {
                    break;
                }
            }
            false
        },
    )?;
    Ok(known)
}

/// Whether the database has the CRS under this code. `crs` is its `identify`.
pub(crate) fn has_crs_under<R: RowSource>(
    session: &InsertSession<'_, R>,
    crs: impl Fn(Option<&dyn IdentifyCatalog>) -> Result<Vec<Found>, CatalogError>,
    allowed_authorities: &[String],
    auth_name: &str,
    code: &str,
) -> Result<bool, DatabaseError> {
    let mut is_known = false;
    identify_in(session, &crs, allowed_authorities, auth_name, |results| {
        is_known = results.iter().any(|found| {
            let mut ids = found.crs.properties().identifiers().iter();
            found.confidence == SURE
                && ids.any(|id| id.code_space() == Some(auth_name) && id.code() == code)
        });
        is_known
    })?;
    Ok(is_known)
}

/// What to look for.
pub(crate) struct Lookup<'a> {
    /// The name and identifiers of the object.
    pub(crate) properties: &'a ObjectProperties,
    /// The authorities whose objects may be used.
    pub(crate) allowed_authorities: &'a [String],
    /// The authority of the object that needs this one. It is always allowed.
    pub(crate) parent_auth_name: &'a str,
    /// The type of object that a search by name finds.
    pub(crate) search_type: ObjectType,
}

/// Finds an object that is already in the database.
///
/// Returns the authority and code of the match, or `None` when the object is
/// new. `build` reads an object back from the rows; `is_same` compares it
/// with the object to insert.
pub(crate) fn identify_from_name_or_code<R, Built, Object>(
    session: &InsertSession<'_, R>,
    object: &Object,
    lookup: &Lookup<'_>,
    has_identifiers: impl Fn(&Built) -> bool,
    build: impl Fn(&ObjectCatalog<&InsertSession<'_, R>>, &str, &str) -> Result<Built, CatalogError>,
    is_same: impl Fn(&Built, &Object) -> bool,
) -> Result<Option<(String, String)>, DatabaseError>
where
    R: RowSource,
{
    let mut allowed = lookup.allowed_authorities.to_vec();
    allowed.push(lookup.parent_auth_name.to_owned());
    let catalog = ObjectCatalog::new(session);
    for id in lookup.properties.identifiers() {
        let (Some(space), code) = (id.code_space(), id.code()) else {
            continue;
        };
        if !allowed.iter().any(|allowed| allowed == space) {
            continue;
        }
        if let Ok(built) = build(&catalog, space, code)
            && is_same(&built, object)
        {
            return Ok(Some((space.to_owned(), code.to_owned())));
        }
    }
    for authority in &allowed {
        let matches = Search::new(session, authority).objects_by_name(
            lookup.properties.name(),
            &NameQuery {
                types: &[lookup.search_type],
                approximate: false,
                ..NameQuery::default()
            },
        )?;
        for found in matches {
            let (auth, code) = (found.id.authority(), found.id.code());
            let Ok(built) = build(&catalog, auth, code) else {
                continue;
            };
            if has_identifiers(&built) && is_same(&built, object) {
                return Ok(Some((auth.to_owned(), code.to_owned())));
            }
        }
    }
    Ok(None)
}

/// Finds an existing prime meridian.
pub(crate) fn identify_prime_meridian<R: RowSource>(
    session: &InsertSession<'_, R>,
    pm: &PrimeMeridian,
    allowed_authorities: &[String],
    parent_auth_name: &str,
) -> Result<Option<(String, String)>, DatabaseError> {
    identify_from_name_or_code(
        session,
        pm,
        &Lookup {
            properties: pm.properties(),
            allowed_authorities,
            parent_auth_name,
            search_type: ObjectType::PrimeMeridian,
        },
        |built: &PrimeMeridian| !built.properties().identifiers().is_empty(),
        |catalog, auth, code| catalog.prime_meridian(auth, code),
        |built, object| built.is_equivalent_to(object, Criterion::Equivalent),
    )
}

/// Finds an existing ellipsoid.
pub(crate) fn identify_ellipsoid<R: RowSource>(
    session: &InsertSession<'_, R>,
    ellipsoid: &EllipsoidDefinition,
    allowed_authorities: &[String],
    parent_auth_name: &str,
) -> Result<Option<(String, String)>, DatabaseError> {
    identify_from_name_or_code(
        session,
        ellipsoid,
        &Lookup {
            properties: ellipsoid.properties(),
            allowed_authorities,
            parent_auth_name,
            search_type: ObjectType::Ellipsoid,
        },
        |built: &EllipsoidDefinition| !built.properties().identifiers().is_empty(),
        |catalog, auth, code| catalog.ellipsoid(auth, code),
        |built, object| built.is_equivalent_to(object, Criterion::Equivalent),
    )
}

/// Finds an existing geodetic datum.
pub(crate) fn identify_geodetic_datum<R: RowSource>(
    session: &InsertSession<'_, R>,
    datum: &GeodeticDatum,
    allowed_authorities: &[String],
    parent_auth_name: &str,
) -> Result<Option<(String, String)>, DatabaseError> {
    identify_from_name_or_code(
        session,
        datum,
        &Lookup {
            properties: datum.properties(),
            allowed_authorities,
            parent_auth_name,
            search_type: ObjectType::GeodeticDatum,
        },
        |built: &Arc<GeodeticDatum>| !built.properties().identifiers().is_empty(),
        |catalog, auth, code| catalog.geodetic_datum(auth, code),
        |built, object| built.is_equivalent_to(object, Criterion::Equivalent, None),
    )
}

/// Finds an existing vertical datum.
pub(crate) fn identify_vertical_datum<R: RowSource>(
    session: &InsertSession<'_, R>,
    datum: &VerticalDatum,
    allowed_authorities: &[String],
    parent_auth_name: &str,
) -> Result<Option<(String, String)>, DatabaseError> {
    identify_from_name_or_code(
        session,
        datum,
        &Lookup {
            properties: datum.properties(),
            allowed_authorities,
            parent_auth_name,
            search_type: ObjectType::VerticalDatum,
        },
        |built: &Arc<VerticalDatum>| !built.properties().identifiers().is_empty(),
        |catalog, auth, code| catalog.vertical_datum(auth, code),
        |built, object| built.is_equivalent_to(object, Criterion::Equivalent),
    )
}

/// Finds an existing datum of either kind.
pub(crate) fn identify_datum<R: RowSource>(
    session: &InsertSession<'_, R>,
    datum: &Datum,
    allowed_authorities: &[String],
    parent_auth_name: &str,
) -> Result<Option<(String, String)>, DatabaseError> {
    let search_type = match datum {
        Datum::Geodetic(_) => ObjectType::GeodeticDatum,
        Datum::Vertical(_) => ObjectType::VerticalDatum,
        _ => {
            return Err(DatabaseError::Invalid {
                reason: "unhandled type of datum".to_owned(),
            });
        }
    };
    identify_from_name_or_code(
        session,
        datum,
        &Lookup {
            properties: datum.properties(),
            allowed_authorities,
            parent_auth_name,
            search_type,
        },
        |built: &Datum| !built.properties().identifiers().is_empty(),
        |catalog, auth, code| match datum {
            Datum::Geodetic(_) => catalog
                .geodetic_datum(auth, code)
                .map(|datum| Datum::Geodetic((*datum).clone())),
            Datum::Vertical(_) => catalog
                .vertical_datum(auth, code)
                .map(|datum| Datum::Vertical((*datum).clone())),
            _ => Err(CatalogError::NotFound {
                id: projrs_core::catalog::AuthorityCode::new(auth, code),
                kind: "datum",
            }),
        },
        |built, object| built.is_equivalent_to(object, Criterion::Equivalent, None),
    )
}

/// Finds an existing datum ensemble.
pub(crate) fn identify_ensemble<R: RowSource>(
    session: &InsertSession<'_, R>,
    ensemble: &DatumEnsemble,
    table: &str,
    allowed_authorities: &[String],
    parent_auth_name: &str,
) -> Result<Option<(String, String)>, DatabaseError> {
    identify_from_name_or_code(
        session,
        ensemble,
        &Lookup {
            properties: ensemble.properties(),
            allowed_authorities,
            parent_auth_name,
            search_type: ObjectType::DatumEnsemble,
        },
        |built: &Arc<DatumEnsemble>| !built.properties().identifiers().is_empty(),
        |catalog, auth, code| catalog.datum_ensemble(auth, code, table),
        |built, object| built.is_equivalent_to(object, Criterion::Equivalent),
    )
}
