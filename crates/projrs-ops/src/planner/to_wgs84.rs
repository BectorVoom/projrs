// Upstream: PROJ/src/iso19111/crs.cpp

//! Finds the transformation of a CRS to WGS 84.

use std::sync::Arc;

use projrs_core::conversion::{CoordinateOperation, Transformation, codes};
use projrs_core::crs::{BoundCrs, CompoundCrs, Crs, GeodeticCrs};
use projrs_core::metadata::{Extent, Identifier};
use projrs_core::object::{AliasSource, Criterion, ObjectProperties};

use super::combine::as_transformation;
use super::dispatch::derivation;
use super::filter::grid_state;
use super::measures::{grid_names, steps};
use super::settings::Settings;
use super::{Operations, PlannerError, arc, resolve};

fn is_same(crs: &Crs, other: GeodeticCrs, aliases: Option<&dyn AliasSource>) -> bool {
    crs.is_equivalent_to(&Crs::Geodetic(other), Criterion::Equivalent, aliases)
}

/// The area that all uses of the CRS have. The outer `None` means that no
/// single transformation can fit.
fn area(crs: &Crs) -> Option<Option<Extent>> {
    let mut areas = crs
        .domains()
        .iter()
        .map(|domain| domain.domain_of_validity());
    match (areas.next(), areas.next(), areas.next()) {
        (None, ..) => Some(None),
        (Some(only), None, _) => Some(only.cloned()),
        // Some CRSs have two uses, and the area of one is a part of the other.
        (Some(Some(a)), Some(Some(b)), None) if a.contains(b) => Some(Some(a.clone())),
        (Some(Some(a)), Some(Some(b)), None) if b.contains(a) => Some(Some(b.clone())),
        _ => None,
    }
}

fn is_guess(operation: &CoordinateOperation) -> bool {
    operation.properties().name().starts_with("Ballpark geo")
}

/// Leaves out errors of a single search, but not those of the catalog.
fn or_none(found: Operations) -> Operations {
    match found {
        Err(problem @ PlannerError::Catalog(_)) => Err(problem),
        found => Ok(found.unwrap_or_default()),
    }
}

/// Upstream's `CRS::createBoundCRSToWGS84IfPossible`.
pub(super) fn bound(settings: &Settings, crs: &Crs) -> Result<Crs, PlannerError> {
    let aliases = settings.catalog.as_deref();
    let aliases = aliases.map(|catalog| catalog as &dyn AliasSource);
    let known = match crs {
        Crs::Bound(bound) => Some(bound),
        _ => crs.canonical_bound_crs().map(|bound| &**bound),
    };
    if let Some(known) = known
        && is_same(known.hub(), GeodeticCrs::epsg_4326(), aliases)
    {
        return Ok(Crs::Bound(known.clone()));
    }
    if let Crs::Compound(compound) = crs {
        return bound_parts(settings, crs, compound);
    }
    let (Some(catalog), Some(area)) = (settings.catalog.as_deref(), area(crs)) else {
        return Ok(crs.clone());
    };
    // Operations of another authority can be of low quality.
    let authority = crs.properties().identifiers().first();
    let authority = authority.and_then(Identifier::code_space).unwrap_or("");
    let mut authorities = catalog.allowed_authorities(authority, Identifier::EPSG)?;
    if authorities.is_empty() {
        authorities.push(String::new());
    }
    for authority in authorities {
        let settings = Settings {
            catalog: settings.catalog.clone(),
            grid_available: settings.grid_available.clone(),
            intermediate_use: settings.intermediate_use,
            authority: if authority == "any" {
                String::new()
            } else {
                authority
            },
            area_of_interest: area.clone(),
            ..Settings::default()
        };
        let found = match crs {
            Crs::Vertical(_) => over_geoid_grid(&settings, crs)?,
            _ => match geodetic_ends(crs, aliases) {
                Some((source, hub)) => over_helmert(settings, crs, &source, hub)?,
                None => None,
            },
        };
        if let Some(found) = found {
            return Ok(found);
        }
    }
    Ok(crs.clone())
}

fn bound_parts(
    settings: &Settings,
    crs: &Crs,
    compound: &CompoundCrs,
) -> Result<Crs, PlannerError> {
    let [horizontal, vertical] = compound.components() else {
        return Ok(crs.clone());
    };
    let parts = [bound(settings, horizontal)?, bound(settings, vertical)?];
    if parts[0] == **horizontal && parts[1] == **vertical {
        return Ok(crs.clone());
    }
    // As upstream, the result has neither an identifier nor a use.
    let old = compound.properties();
    let properties = ObjectProperties::new(old.name()).with_deprecated(old.is_deprecated());
    let parts = parts.map(Arc::new).to_vec();
    Ok(CompoundCrs::new(properties, parts)?.into())
}

/// The geodetic CRS from which to search, and WGS 84 of the same kind. `None`
/// if the CRS already is WGS 84, or has no geodetic CRS.
fn geodetic_ends(
    crs: &Crs,
    aliases: Option<&dyn AliasSource>,
) -> Option<(GeodeticCrs, GeodeticCrs)> {
    let has_known_datum = |crs: &GeodeticCrs| crs.single_datum().properties().name() != "unknown";
    let is_wgs84 = |crs: &GeodeticCrs, hub: GeodeticCrs| {
        has_known_datum(crs) && is_same(&Crs::Geodetic(crs.clone()), hub, aliases)
    };
    let (own, hub): (_, fn() -> GeodeticCrs) = match (crs, crs.geographic_crs()) {
        (_, Some(own)) => (own, GeodeticCrs::epsg_4326),
        (Crs::Geodetic(own), None) => (own, GeodeticCrs::epsg_4978),
        _ => return None,
    };
    (!is_wgs84(own, hub())).then(|| (own.clone(), hub()))
}

fn over_geoid_grid(settings: &Settings, crs: &Crs) -> Result<Option<Crs>, PlannerError> {
    let hub = Crs::Geodetic(GeodeticCrs::epsg_4979());
    let mut result = None;
    for operation in or_none(resolve::operations(settings, &hub, crs))? {
        if as_transformation(&operation).is_none() || operation.has_ballpark_transformation() {
            continue;
        }
        let grids = grid_names(&operation);
        let mut has_known_grids = !grids.is_empty();
        for name in &grids {
            has_known_grids &= grid_state(settings, name, true)?.is_known;
        }
        if !has_known_grids {
            continue;
        }
        if result.is_some() {
            return Ok(None);
        }
        result = operation.bound_transformation().map(|transformation| {
            let properties = ObjectProperties::default();
            BoundCrs::new(properties, crs.clone(), hub.clone(), transformation).into()
        });
    }
    Ok(result)
}

/// The transformation of an operation that `TOWGS84` can hold.
fn helmert(operation: &CoordinateOperation, is_derived: bool) -> Option<Transformation> {
    let with_parameters = |operation: &CoordinateOperation| {
        let transformation = operation.bound_transformation()?;
        transformation.towgs84_parameters()?;
        Some(transformation)
    };
    if as_transformation(operation).is_some() && !is_guess(operation) {
        return with_parameters(operation);
    }
    with_parameters(after_rotation(operation, is_derived)?)
}

/// The second of two steps, if the first one only changes the prime meridian or
/// undoes a projection. For `NTF (Paris)`, a longitude rotation comes first. The
/// prime meridian is written elsewhere.
pub(super) fn after_rotation(
    operation: &CoordinateOperation,
    is_derived: bool,
) -> Option<&CoordinateOperation> {
    let [first, second] = steps(operation)? else {
        return None;
    };
    let is_rotation = as_transformation(first)
        .is_some_and(|first| first.method().epsg_code() == Some(codes::METHOD_LONGITUDE_ROTATION));
    let is_conversion = is_derived && first.as_conversion().is_some();
    let is_usable = as_transformation(second).is_some() && !is_guess(second);
    ((is_rotation || is_conversion) && is_usable).then_some(second)
}

fn over_helmert(
    mut settings: Settings,
    crs: &Crs,
    source: &GeodeticCrs,
    hub: GeodeticCrs,
) -> Result<Option<Crs>, PlannerError> {
    if settings.area_of_interest.is_none() {
        settings.area_of_interest = resolve::resolve(&settings, &arc(crs.clone()))?.1;
    }
    let hub = Crs::Geodetic(hub);
    let source = Crs::Geodetic(source.clone());
    let is_derived = derivation(crs).is_some();
    let operations = or_none(resolve::operations(&settings, &source, &hub))?;
    let mut found = operations
        .iter()
        .filter_map(|operation| helmert(operation, is_derived));
    Ok(match (found.next(), found.next()) {
        (Some(only), None) => {
            let properties = ObjectProperties::default();
            Some(BoundCrs::new(properties, crs.clone(), hub, only).into())
        }
        _ => None,
    })
}
