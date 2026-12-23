// Upstream: PROJ/src/iso19111/io.cpp

//! OGC URNs and URLs.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::codes::{crs, first_of, single_crs};
use super::{Read, UserInputError, UserObject, wms};
use crate::catalog::{AuthorityCode, CatalogError, NameCatalog};
use crate::conversion::join::join_operations;
use crate::conversion::{Conversion, CoordinateOperation, codes};
use crate::coordinate_system::{CoordinateSystem, CoordinateSystemKind};
use crate::crs::{CompoundCrs, Crs, DerivedProjectedCrs, GeodeticCrs, ProjectedCrs, VerticalCrs};
use crate::object::ObjectProperties;
use crate::unit::UnitOfMeasure;

const URL_PREFIXES: [&str; 5] = [
    "http://www.opengis.net/def/crs",
    "https://www.opengis.net/def/crs",
    "http://opengis.net/def/crs",
    "https://opengis.net/def/crs",
    "www.opengis.net/def/crs",
];

/// The text after the start of an OGC CRS URL.
pub(super) fn url_path(text: &str) -> Option<&str> {
    URL_PREFIXES
        .iter()
        .find_map(|prefix| text.strip_prefix(prefix))
}

pub(super) fn from_url(catalog: &dyn NameCatalog, text: &str, path: &str) -> Read<Crs> {
    let parts: Vec<&str> = path.split('/').collect();
    // Such as `crs-compound?1=<URL>&2=<URL>`.
    if parts
        .first()
        .is_some_and(|start| start.starts_with("-compound?"))
    {
        let query = text.split_once('?').map_or("", |(_, query)| query);
        let mut numbered = BTreeMap::new();
        for part in query.split('&') {
            let (number, url) = part.split_once('=').ok_or(UserInputError::BadUrl)?;
            let number: usize = number.parse().map_err(|_| UserInputError::BadUrl)?;
            if url.contains('=') {
                return Err(UserInputError::BadUrl);
            }
            numbered.insert(number, url);
        }
        let mut components = Vec::new();
        let mut names = Vec::new();
        for number in 1..=numbered.len() {
            let url = numbered.get(&number).ok_or(UserInputError::BadUrl)?;
            let path = url_path(url).ok_or(UserInputError::BadUrl)?;
            let component = from_url(catalog, url, path)?;
            names.push(component.properties().name().to_owned());
            components.push(Arc::new(component));
        }
        let properties = ObjectProperties::new(names.join(" + "));
        return Ok(CompoundCrs::new(properties, components)?.into());
    }
    let [_, authority, version, code, ..] = parts[..] else {
        return Err(UserInputError::BadUrl);
    };
    let version = if version == "0" { "" } else { version };
    versioned(catalog, authority, version, |authority| {
        crs(catalog, authority, code)
    })
}

/// The answer of an authority, or else of its versions.
fn versioned<T>(
    catalog: &dyn NameCatalog,
    authority: &str,
    version: &str,
    read: impl Fn(&str) -> Read<T>,
) -> Read<T> {
    let failure = match read(authority) {
        Err(failure) if !failure.is_database_failure() => failure,
        answer => return answer,
    };
    if version.is_empty() {
        let others = catalog.versioned_authorities_from_name(authority)?;
        return first_of(others, read)?.ok_or(failure);
    }
    match catalog.versioned_authority(authority, version)? {
        Some(other) => read(&other),
        None => Err(failure),
    }
}

fn operation(catalog: &dyn NameCatalog, authority: &str, code: &str) -> Read<CoordinateOperation> {
    let id = AuthorityCode::new(authority, code);
    Ok(catalog.coordinate_operation(&id, true)?)
}

/// An operation that must be a conversion.
fn conversion(catalog: &dyn NameCatalog, authority: &str, code: &str) -> Read<Conversion> {
    match operation(catalog, authority, code)? {
        CoordinateOperation::Conversion(operation) => Ok(operation.conversion().clone()),
        _ => Err(CatalogError::WrongKind {
            id: AuthorityCode::new(authority, code),
            expected: "conversion",
        }
        .into()),
    }
}

fn object(catalog: &dyn NameCatalog, kind: &str, authority: &str, code: &str) -> Read<UserObject> {
    let id = AuthorityCode::new(authority, code);
    Ok(match kind {
        "crs" => UserObject::Crs(catalog.crs(&id)?),
        "coordinateOperation" => operation(catalog, authority, code)?.into(),
        "datum" => UserObject::Datum(catalog.datum(&id)?),
        "ensemble" => UserObject::DatumEnsemble((*catalog.datum_ensemble(&id)?).clone()),
        "ellipsoid" => UserObject::Ellipsoid(catalog.ellipsoid(&id)?),
        "meridian" => UserObject::PrimeMeridian(catalog.prime_meridian(&id)?),
        // An extension of the OGC syntax.
        "coordinateMetadata" => UserObject::CoordinateMetadata(catalog.coordinate_metadata(&id)?),
        _ => return Err(UserInputError::ObjectType(kind.to_owned())),
    })
}

/// A URN of one object, or `None` if `tokens` are none.
pub(super) fn single(
    catalog: Option<&dyn NameCatalog>,
    text: &str,
    tokens: &[&str],
) -> Read<Option<UserObject>> {
    let is_urn = tokens.first() == Some(&"urn");
    let (kind, authority, version, code) = match *tokens {
        // urn:ogc:def:crs:EPSG::4326
        [urn, _, _, kind, authority, version, code] if urn.eq_ignore_ascii_case("urn") => {
            let kind = if kind == "CRS" { "crs" } else { kind };
            (kind, authority, version, code)
        }
        // urn:ogc:def:crs:OGC::AUTO42001:-117:33
        [_, _, _, _, ogc, _, auto, _, ..]
            if is_urn
                && ogc == "OGC"
                && auto
                    .get(..4)
                    .is_some_and(|start| start.eq_ignore_ascii_case("AUTO")) =>
        {
            let text = text.split_once(":AUTO").map_or("", |(_, rest)| rest);
            let crs = wms::auto_crs(&text.replace(':', ","))?;
            return Ok(Some(UserObject::Crs(crs)));
        }
        // The legacy urn:opengis:crs:EPSG:0:4326, without `def`.
        [_, _, kind, authority, version, code] if is_urn && kind != "def" => {
            (kind, authority, version, code)
        }
        // The legacy urn:x-ogc:def:crs:EPSG:4326, without a version.
        [_, _, _, kind, authority, code] if is_urn => (kind, authority, "", code),
        _ => return Ok(None),
    };
    let catalog = catalog.ok_or(UserInputError::NoCatalog)?;
    versioned(catalog, authority, version, |authority| {
        object(catalog, kind, authority, code)
    })
    .map(Some)
}

/// The four parts of a component such as `crs:EPSG::4326`.
fn component<'a>(kind: &'static str, text: &'a str) -> Read<[&'a str; 4]> {
    let tokens: Vec<&str> = text.split(':').collect();
    tokens.try_into().map_err(|_| UserInputError::BadComponent {
        kind,
        text: text.to_owned(),
    })
}

/// `urn:ogc:def:crs,...`: a compound CRS, or a projected or derived CRS
/// (OGC 07-092r2, 7.5.2 and 7.5.4).
pub(super) fn combined_crs(catalog: &dyn NameCatalog, text: &str) -> Read<UserObject> {
    let parts: Vec<&str> = text.split(',').collect();
    if let [_, base, system, operation] = parts[..]
        && base.starts_with("crs:")
        && system.starts_with("cs:")
        && operation.starts_with("coordinateOperation:")
    {
        return derived_crs(catalog, base, system, operation).map(UserObject::Crs);
    }
    let mut components = Vec::new();
    let mut names = Vec::new();
    for part in parts.iter().skip(1) {
        let [kind, authority, _, code] = component("crs", part)?;
        if kind != "crs" {
            return Err(UserInputError::ObjectType(kind.to_owned()));
        }
        let component = single_crs(catalog, authority, code)?;
        names.push(component.properties().name().to_owned());
        components.push(Arc::new(component));
    }
    let properties = ObjectProperties::new(names.join(" + "));
    let crs = CompoundCrs::new(properties, components)?;
    Ok(UserObject::Crs(crs.into()))
}

fn derived_crs(
    catalog: &dyn NameCatalog,
    base: &str,
    system: &str,
    operation_text: &str,
) -> Read<Crs> {
    let [_, authority, _, code] = component("crs", base)?;
    let base = crs(catalog, authority, code)?;
    let [_, authority, _, code] = component("cs", system)?;
    let system = catalog.coordinate_system(&AuthorityCode::new(authority, code))?;
    let [_, authority, _, code] = component("coordinateOperation", operation_text)?;
    let conversion = conversion(catalog, authority, code)?;

    let base_name = base.properties().name().to_owned();
    let mut name = base_name.clone();
    if let Crs::Geodetic(crs) = &base
        && crs.is_geographic()
        && crs.coordinate_system().axes().len() == 3
        && !base_name.contains("3D")
    {
        name.push_str(" (3D)");
    }
    name = format!("{name} / {}", conversion.properties().name());
    let properties = ObjectProperties::new(name);
    let kind = system.kind();
    Ok(match base {
        Crs::Geodetic(base) if base.is_geographic() => match kind {
            CoordinateSystemKind::Cartesian => projected(properties, base, conversion, system)?,
            CoordinateSystemKind::Ellipsoidal => {
                GeodeticCrs::derived(properties, base, conversion, system)?.into()
            }
            _ => return Err(UserInputError::DerivedCrs),
        },
        Crs::Geodetic(base) if kind == CoordinateSystemKind::Cartesian => {
            GeodeticCrs::derived(properties, base, conversion, system)?.into()
        }
        Crs::Projected(base) => {
            DerivedProjectedCrs::new(properties, base, conversion, system).into()
        }
        Crs::Vertical(base) if kind == CoordinateSystemKind::Vertical => {
            let properties = match vertical_name(&base_name, &conversion, &system) {
                Some(name) => ObjectProperties::new(name),
                None => properties,
            };
            VerticalCrs::derived(properties, base, conversion, system)?.into()
        }
        _ => return Err(UserInputError::DerivedCrs),
    })
}

fn projected(
    properties: ObjectProperties,
    base: GeodeticCrs,
    conversion: Conversion,
    system: CoordinateSystem,
) -> Read<Crs> {
    Ok(ProjectedCrs::new(properties, Arc::new(base), Arc::new(conversion), system)?.into())
}

/// The name of a vertical CRS that only changes the unit or the direction.
fn vertical_name(base: &str, conversion: &Conversion, system: &CoordinateSystem) -> Option<String> {
    let mut name = base;
    let mut suffix = "";
    for end in [" (ft)", " (ftUS)"] {
        if let Some(rest) = name.strip_suffix(end) {
            suffix = end;
            name = rest;
            break;
        }
    }
    match conversion.method().epsg_code()? {
        codes::METHOD_CHANGE_VERTICAL_UNIT_NO_CONV_FACTOR | codes::METHOD_CHANGE_VERTICAL_UNIT => {
            let unit = system.axes().first()?.unit().name();
            let suffix = [
                (UnitOfMeasure::METRE, ""),
                (UnitOfMeasure::FOOT, " (ft)"),
                (UnitOfMeasure::US_FOOT, " (ftUS)"),
            ]
            .iter()
            .find(|(other, _)| other.name() == unit)?
            .1;
            Some(format!("{name}{suffix}"))
        }
        codes::METHOD_HEIGHT_DEPTH_REVERSAL => {
            if let Some(name) = name.strip_suffix(" height") {
                Some(format!("{name} depth{suffix}"))
            } else {
                let name = name.strip_suffix(" depth")?;
                Some(format!("{name} height{suffix}"))
            }
        }
        _ => None,
    }
}

/// `urn:ogc:def:coordinateOperation,...` (OGC 07-092r2, 7.5.3): the
/// operations one after the other.
pub(super) fn concatenated(catalog: &dyn NameCatalog, text: &str) -> Read<UserObject> {
    let mut parts = Vec::new();
    for part in text.split(',').skip(1) {
        let [kind, authority, _, code] = component("coordinateOperation", part)?;
        if kind != "coordinateOperation" {
            return Err(UserInputError::ObjectType(kind.to_owned()));
        }
        parts.push(catalog.coordinate_operation(&AuthorityCode::new(authority, code), false)?);
    }
    Ok(join_operations(parts, true)?.into())
}
