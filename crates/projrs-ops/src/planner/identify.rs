// Upstream: PROJ/src/iso19111/crs.cpp

//! Finds catalog entries for a bound CRS, with the transformations of the
//! catalog.

use projrs_core::conversion::{CoordinateOperation, Transformation};
use projrs_core::crs::{BoundCrs, Crs, GeodeticCrs};
use projrs_core::identification::{Found, IdentifyCatalog};
use projrs_core::object::{AliasSource, Criterion, ObjectProperties};
use projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions};

use super::dispatch::derivation;
use super::make::{BALLPARK_GEOCENTRIC, NULL_GEOGRAPHIC};
use super::settings::Settings;
use super::to_wgs84::after_rotation;
use super::{PlannerError, SpatialCriterion, resolve};

/// The confidence of an entry whose transformation is another one.
const OTHER_TRANSFORMATION: u8 = 70;

/// The operation in the order of longitude and latitude, and its PROJ string
/// without parameters that change nothing.
fn normalized(operation: &CoordinateOperation) -> Option<(CoordinateOperation, Option<String>)> {
    let operation = operation.normalize_axis_order().ok()?;
    let text = operation.to_proj_string(&ProjStringOptions::new()).ok();
    let nothing = " +rx=0 +ry=0 +rz=0 +s=0 +convention=position_vector";
    let text = text.map(|text| text.replace(nothing, ""));
    Some((operation, text))
}

/// Upstream's `BoundCRS::_identify`.
pub(super) fn identify(
    settings: &Settings,
    crs: &BoundCrs,
    catalog: &dyn IdentifyCatalog,
) -> Result<Vec<Found>, PlannerError> {
    let hub = Crs::Geodetic(GeodeticCrs::epsg_4326());
    let aliases = catalog as &dyn AliasSource;
    if !crs
        .hub()
        .is_equivalent_to(&hub, Criterion::Equivalent, Some(aliases))
    {
        return Ok(Vec::new());
    }
    let settings = Settings {
        catalog: settings.catalog.clone(),
        authority: settings.authority.clone(),
        grid_available: settings.grid_available.clone(),
        spatial_criterion: SpatialCriterion::PartialIntersection,
        ..Settings::default()
    };
    let own = CoordinateOperation::Transformation((**crs.transformation()).clone());
    let own = normalized(&own);
    let is_null = crs.transformation().towgs84_parameters() == Some([0.0; 7]);
    let is_same = |operation: &CoordinateOperation| {
        let (Some((own, own_text)), Some((other, other_text))) = (&own, normalized(operation))
        else {
            return false;
        };
        (own_text.is_some() && *own_text == other_text)
            || other.is_equivalent_to(own, Criterion::Equivalent)
    };
    let bound = |base: &Crs, transformation: Transformation, confidence| {
        let properties = ObjectProperties::default();
        let hub = (**crs.hub()).clone();
        let bound = BoundCrs::new(properties, base.clone(), hub, transformation);
        Found::new(bound, confidence)
    };

    let mut with_catalog = Vec::new();
    let mut with_own = Vec::new();
    for found in crs.base().identify(Some(catalog))? {
        let base = &found.crs;
        let geodetic = match base {
            Crs::Projected(projected) => (**projected.base()).clone(),
            Crs::Geodetic(geodetic) => geodetic.clone(),
            _ => continue,
        };
        let is_derived = derivation(base).is_some();
        let mut result = None;
        for operation in resolve::operations(&settings, &geodetic.into(), &hub)? {
            let name = operation.properties();
            if [BALLPARK_GEOCENTRIC, NULL_GEOGRAPHIC]
                .iter()
                .any(|start| name.name().starts_with(start))
            {
                if is_null {
                    result = Some((None, found.confidence));
                    break;
                }
                continue;
            }
            if !is_same(&operation) {
                continue;
            }
            let transformation = operation
                .bound_transformation()
                .or_else(|| after_rotation(&operation, is_derived)?.bound_transformation());
            if transformation.is_some() {
                result = Some((transformation, found.confidence));
                break;
            }
        }
        match result {
            Some((Some(transformation), confidence)) => {
                with_catalog.push(bound(base, transformation, confidence));
            }
            other => {
                let limit = found.confidence.min(OTHER_TRANSFORMATION);
                let confidence = other.map_or(limit, |(_, confidence)| confidence);
                with_own.push(bound(base, (**crs.transformation()).clone(), confidence));
            }
        }
    }
    Ok(if with_catalog.is_empty() {
        with_own
    } else {
        with_catalog
    })
}
