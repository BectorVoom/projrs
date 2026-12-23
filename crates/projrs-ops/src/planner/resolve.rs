// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! The entry of a search: finds the catalog's version of each CRS, then
//! searches, filters, and sorts.

use std::sync::Arc;

use projrs_core::catalog::{AuthorityCode, CatalogError, NameSearch, NameType, OperationCatalog};
use projrs_core::crs::Crs;
use projrs_core::metadata::Extent;

use super::dispatch::{Session, is_equivalent};
use super::filter::Filtered;
use super::measures::{crs_extent, crs_extent_or_parts};
use super::settings::{ExtentUse, Settings};
use super::{Operations, PlannerError};

/// A CRS and its area of use.
pub(super) type Resolved = (Arc<Crs>, Option<Extent>);

fn found(result: Result<Crs, CatalogError>) -> Result<Option<Crs>, PlannerError> {
    match result {
        Ok(crs) => Ok(Some(crs)),
        Err(problem @ CatalogError::Source(_)) => Err(problem.into()),
        Err(_) => Ok(None),
    }
}

/// Upstream's `CRS::getResolvedCRS`: the catalog object that a CRS is, which
/// can know its area of use.
pub(super) fn resolve(settings: &Settings, crs: &Arc<Crs>) -> Result<Resolved, PlannerError> {
    let has_over = match &**crs {
        Crs::Geodetic(crs) => crs.has_over(),
        Crs::Projected(crs) => crs.has_over(),
        _ => false,
    };
    if has_over {
        return Ok((Arc::clone(crs), None));
    }
    let (mut extent, is_approximate) = crs_extent_or_parts(crs);
    let Some(catalog) = settings.catalog.as_deref() else {
        return Ok((Arc::clone(crs), extent));
    };
    let is_supported = match &**crs {
        Crs::Geodetic(crs) => crs.is_geographic(),
        Crs::Projected(_) | Crs::Compound(_) => true,
        _ => false,
    };
    if !is_supported {
        return Ok((Arc::clone(crs), extent));
    }
    let known = match crs.properties().identifiers().first() {
        Some(id) => {
            let id = AuthorityCode::new(id.code_space().unwrap_or(""), id.code());
            found(catalog.crs(&id))?
        }
        None => by_name(settings, catalog, crs)?,
    };
    if let Some(known) = known {
        if is_approximate || extent.is_none() {
            extent = crs_extent(&known);
        }
        // A known compound CRS would lose the geoid model of the given one.
        let keeps_geoid_model = crs.properties().identifiers().is_empty() && has_geoid_model(crs);
        if is_equivalent(&known, crs) && !keeps_geoid_model {
            return Ok((Arc::new(known), extent));
        }
    }
    if let Crs::Compound(compound) = &**crs
        && crs.properties().identifiers().is_empty()
        && (is_approximate || extent.is_none())
    {
        // The common area of what the parts are in the catalog.
        extent = None;
        for component in compound.components() {
            if let (_, Some(part)) = resolve(settings, component)? {
                extent = match extent {
                    Some(common) => common.intersection(&part),
                    None => Some(part),
                };
            }
        }
    }
    Ok((Arc::clone(crs), extent))
}

fn has_geoid_model(crs: &Crs) -> bool {
    let Crs::Compound(compound) = crs else {
        return false;
    };
    matches!(compound.components(), [_, height]
        if matches!(&**height, Crs::Vertical(height) if !height.geoid_models().is_empty()))
}

/// The only CRS of the same kind with the name of `crs`.
fn by_name(
    settings: &Settings,
    catalog: &dyn OperationCatalog,
    crs: &Crs,
) -> Result<Option<Crs>, PlannerError> {
    let name = crs.properties().name();
    if name == "unknown" || name == "unnamed" {
        return Ok(None);
    }
    let name_type = match crs {
        Crs::Projected(_) => NameType::ProjectedCrs,
        _ => NameType::Crs,
    };
    let search = NameSearch {
        name,
        types: &[name_type],
        is_approximate: false,
        limit: None,
    };
    let authority = match settings.authority.as_str() {
        "any" => "",
        authority => authority,
    };
    let mut matches = Vec::new();
    for hit in catalog.find_by_name(authority, &search)? {
        let Some(other) = found(catalog.crs(&hit.id))? else {
            continue;
        };
        let same_kind = match (&other, crs) {
            (Crs::Geodetic(other), Crs::Geodetic(crs)) => {
                other.is_geographic()
                    && other.coordinate_system().axes().len()
                        == crs.coordinate_system().axes().len()
            }
            _ => other.kind() == crs.kind(),
        };
        if same_kind {
            matches.push(other);
        }
    }
    Ok(match matches.len() {
        1 => matches.pop(),
        _ => None,
    })
}

/// Upstream's `CoordinateOperationFactory::createOperations`.
pub(super) fn operations(settings: &Settings, source: &Crs, target: &Crs) -> Operations {
    let canonical = |crs: &Crs| {
        Arc::new(
            crs.canonical_bound_crs()
                .map_or_else(|| crs.clone(), |bound| Crs::Bound((**bound).clone())),
        )
    };
    let (source, mut source_extent) = resolve(settings, &canonical(source))?;
    let (target, mut target_extent) = resolve(settings, &canonical(target))?;
    if settings.extent_use == ExtentUse::None {
        source_extent = None;
        target_extent = None;
    }
    if settings.extent_use == ExtentUse::Intersection
        && let (Some(a), Some(b)) = (&source_extent, &target_extent)
        && !a.intersects(b)
    {
        return Ok(Vec::new());
    }
    let extents = [source_extent, target_extent];
    let mut session = Session::new(settings, extents.clone());
    let found = session.create(&source, &target)?;
    let mut operations = Filtered::new(settings, &extents, &found, false).and_sort()?;
    let (from, to) = (settings.source_epoch, settings.target_epoch);
    if from.is_some() || to.is_some() {
        for operation in &mut operations {
            operation.set_epochs(from, to);
        }
    }
    Ok(operations)
}
