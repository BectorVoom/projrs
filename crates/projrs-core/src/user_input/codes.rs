// Upstream: PROJ/src/iso19111/io.cpp

//! Codes such as `EPSG:4326` and `EPSG:4326+3855`.

use std::sync::Arc;

use super::{Read, UserInputError};
use crate::catalog::lookup::Lookup;
use crate::catalog::{AuthorityCode, CatalogError, NameCatalog};
use crate::crs::{CompoundCrs, Crs};
use crate::metadata::Identifier;
use crate::object::ObjectProperties;

pub(super) fn crs(catalog: &dyn NameCatalog, authority: &str, code: &str) -> Read<Crs> {
    Ok(catalog.crs(&AuthorityCode::new(authority, code))?)
}

/// A CRS that can be a part of a compound CRS.
pub(super) fn single_crs(catalog: &dyn NameCatalog, authority: &str, code: &str) -> Read<Crs> {
    match crs(catalog, authority, code)? {
        Crs::Compound(_) => Err(CatalogError::WrongKind {
            id: AuthorityCode::new(authority, code),
            expected: "single CRS",
        }
        .into()),
        single => Ok(single),
    }
}

/// The answer of the first of `authorities` that has one.
pub(super) fn first_of<T>(
    authorities: Vec<String>,
    read: impl Fn(&str) -> Read<T>,
) -> Read<Option<T>> {
    for authority in authorities {
        match read(&authority) {
            Ok(found) => return Ok(Some(found)),
            Err(error) if error.is_database_failure() => return Err(error),
            Err(_) => {}
        }
    }
    Ok(None)
}

/// A CRS by its code, with the help upstream gives for wrong authorities.
pub(super) fn from_code(catalog: &dyn NameCatalog, authority: &str, code: &str) -> Read<Crs> {
    let failure = match crs(catalog, authority, code) {
        Err(failure) if !failure.is_database_failure() => failure,
        answer => return answer,
    };
    // A well-known misused code.
    if authority.eq_ignore_ascii_case(Identifier::EPSG) && code == "102100" {
        return crs(catalog, "ESRI", code);
    }
    // Such as IAU for IAU_2015.
    let versioned = catalog.versioned_authorities_from_name(authority)?;
    if let Some(found) = first_of(versioned, |other| crs(catalog, other, code))? {
        return Ok(found);
    }
    for candidate in catalog.authorities()? {
        if !candidate.eq_ignore_ascii_case(authority) {
            continue;
        }
        return match crs(catalog, &candidate, code) {
            Err(error) if !error.is_database_failure() => match code.split_once('+') {
                Some((first, second)) if !second.contains('+') => {
                    compound(catalog, (&candidate, first), (&candidate, second))
                }
                _ => Err(error),
            },
            answer => answer,
        };
    }
    Err(failure)
}

/// The compound of two CRSs, which may become a 3D CRS.
pub(super) fn compound(
    catalog: &dyn NameCatalog,
    first: (&str, &str),
    second: (&str, &str),
) -> Read<Crs> {
    let first = single_crs(catalog, first.0, first.1)?;
    let second = single_crs(catalog, second.0, second.1)?;
    let name = format!(
        "{} + {}",
        first.properties().name(),
        second.properties().name()
    );
    let lookup = Lookup::new(catalog);
    let components = vec![Arc::new(first), Arc::new(second)];
    let crs = CompoundCrs::new_or_3d(ObjectProperties::new(name), components, Some(&lookup));
    match lookup.into_failure() {
        Some(failure) => Err(UserInputError::Catalog(failure)),
        None => Ok(crs?),
    }
}
