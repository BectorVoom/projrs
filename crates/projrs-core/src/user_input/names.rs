// Upstream: PROJ/src/iso19111/io.cpp

//! Names of objects, such as `WGS 84` or `WGS 84 + EGM96 height`.

use std::sync::Arc;

use super::{Read, UserInputError, UserObject};
use crate::catalog::{NameCatalog, NameHit, NameSearch, NameType, ObjectKind};
use crate::crs::{CompoundCrs, Crs};
use crate::metadata::{is_closely_equivalent_name, is_equivalent_name};
use crate::object::ObjectProperties;

const CRS_TYPES: [NameType; 1] = [NameType::Crs];
const OTHER_TYPES: [NameType; 4] = [
    NameType::Ellipsoid,
    NameType::Datum,
    NameType::DatumEnsemble,
    NameType::CoordinateOperation,
];

fn object(catalog: &dyn NameCatalog, hit: &NameHit) -> Read {
    let id = &hit.id;
    Ok(match hit.kind {
        None => catalog.coordinate_operation(id, false)?.into(),
        Some(ObjectKind::Conversion) => UserObject::Conversion((*catalog.conversion(id)?).clone()),
        Some(ObjectKind::Ellipsoid) => UserObject::Ellipsoid(catalog.ellipsoid(id)?),
        Some(ObjectKind::PrimeMeridian) => UserObject::PrimeMeridian(catalog.prime_meridian(id)?),
        Some(
            ObjectKind::GeodeticDatum | ObjectKind::VerticalDatum | ObjectKind::EngineeringDatum,
        ) => UserObject::Datum(catalog.datum(id)?),
        Some(ObjectKind::DatumEnsemble) => {
            UserObject::DatumEnsemble((*catalog.datum_ensemble(id)?).clone())
        }
        Some(_) => UserObject::Crs(catalog.crs(id)?),
    })
}

/// The object with a name, if one can be told from the others.
fn find(
    catalog: &dyn NameCatalog,
    name: &str,
    is_approximate: bool,
    types: &[NameType],
) -> Read<Option<UserObject>> {
    let search = NameSearch {
        name,
        types,
        is_approximate,
        limit: Some(10),
    };
    let hits = catalog.find_by_name("", &search)?;
    match hits.as_slice() {
        [] => return Ok(None),
        [hit] => return object(catalog, hit).map(Some),
        _ => {}
    }
    if types == CRS_TYPES {
        for axes in 2..=3 {
            for hit in &hits {
                if hit.kind != Some(ObjectKind::GeodeticCrs) {
                    continue;
                }
                let crs = catalog.crs(&hit.id)?;
                if let Crs::Geodetic(geodetic) = &crs
                    && geodetic.is_geographic()
                    && geodetic.coordinate_system().axes().len() == axes
                {
                    return Ok(Some(UserObject::Crs(crs)));
                }
            }
        }
    }
    // The only object with an equivalent name.
    for is_equivalent in [is_closely_equivalent_name, is_equivalent_name] {
        let mut equivalent = hits.iter().filter(|hit| is_equivalent(&hit.name, name));
        if let (Some(hit), None) = (equivalent.next(), equivalent.next()) {
            return object(catalog, hit).map(Some);
        }
    }
    let mut names = String::new();
    for hit in &hits {
        // Upstream counts the start of its message.
        if names.len() > 160 {
            names.push_str(", ...");
            break;
        }
        if !names.is_empty() {
            names.push_str(", ");
        }
        names.push_str(&hit.name);
    }
    Err(UserInputError::SeveralMatches(names))
}

fn find_crs(catalog: &dyn NameCatalog, name: &str) -> Read<Option<Crs>> {
    let found = match find(catalog, name, false, &CRS_TYPES)? {
        Some(found) => Some(found),
        None => find(catalog, name, true, &CRS_TYPES)?,
    };
    Ok(match found {
        Some(UserObject::Crs(crs)) => Some(crs),
        _ => None,
    })
}

/// The compound CRS of two names joined by ` + `, if both are found.
fn compound(catalog: &dyn NameCatalog, text: &str) -> Read<Option<Crs>> {
    let Some((first, second)) = text.split_once(" + ") else {
        return Ok(None);
    };
    if second.contains(" + ") {
        return Ok(None);
    }
    let read = || -> Read<Option<Crs>> {
        let (Some(first), Some(second)) = (find_crs(catalog, first)?, find_crs(catalog, second)?)
        else {
            return Ok(None);
        };
        let name = format!(
            "{} + {}",
            first.properties().name(),
            second.properties().name()
        );
        let components = vec![Arc::new(first), Arc::new(second)];
        let crs = CompoundCrs::new(ObjectProperties::new(name), components)?;
        Ok(Some(crs.into()))
    };
    match read() {
        Err(error) if !error.is_database_failure() => Ok(None),
        answer => answer,
    }
}

pub(super) fn search(catalog: &dyn NameCatalog, text: &str) -> Read {
    let compound = compound(catalog, text)?;
    // Exact CRSs, other exact objects, then the same approximately. A short
    // text matches too much approximately, and so does a short part of a long
    // name.
    let passes = if text.len() <= 4 { 2 } else { 4 };
    for pass in 0..passes {
        let is_approximate = pass >= 2;
        let types: &[NameType] = if pass % 2 == 0 {
            &CRS_TYPES
        } else {
            &OTHER_TYPES
        };
        let is_close = |name: &str| !is_approximate || name.len() < 2 * text.len();
        if let Some(found) = find(catalog, text, is_approximate, types)?
            && is_close(&name_of(&found))
        {
            return Ok(found);
        }
        if let Some(crs) = &compound
            && is_close(crs.properties().name())
        {
            return Ok(UserObject::Crs(crs.clone()));
        }
    }
    Err(UserInputError::Unrecognized)
}

fn name_of(object: &UserObject) -> String {
    if let UserObject::Operation(operation) = object {
        return operation.properties().name().to_owned();
    }
    let name = match object {
        UserObject::Crs(crs) => crs.properties().name(),
        UserObject::Datum(datum) => datum.properties().name(),
        UserObject::DatumEnsemble(ensemble) => ensemble.properties().name(),
        UserObject::Ellipsoid(ellipsoid) => ellipsoid.properties().name(),
        UserObject::PrimeMeridian(meridian) => meridian.properties().name(),
        UserObject::Conversion(conversion) => conversion.properties().name(),
        UserObject::Transformation(transformation) => transformation.properties().name(),
        _ => "",
    };
    name.to_owned()
}
