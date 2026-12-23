// Upstream: PROJ/src/crs_to_crs.cpp
// Upstream: PROJ/src/coord_operation.cpp

//! The areas of use of operations, in the coordinates of the two CRSs.

use std::f64::consts::PI;
use std::sync::Arc;

use projrs_core::catalog::OperationCatalog;
use projrs_core::conversion::CoordinateOperation;
use projrs_core::coordinate_system::{AxisDirection, CoordinateSystem};
use projrs_core::crs::{Crs, CrsSource, GeodeticCrs};
use projrs_core::datum::{GeodeticDatum, PrimeMeridian};
use projrs_core::float_math::sin;
use projrs_core::object::ObjectProperties;
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::{Coord, Operation};
use projrs_ops::planner::{GridUse, OperationPlanner, SpatialCriterion, grid_names};

use super::candidates::{Candidate, Extent, LongitudeAxis};
use super::{PlannedOperation, create, grid_check};
use crate::{Context, Error};

/// Steps along one edge of an area of use.
const STEPS: u32 = 20;

/// West, south, east, and north in degrees.
type Degrees = [f64; 4];

const WORLD: Degrees = [-180.0, -90.0, 180.0, 90.0];

/// How areas in degrees get into the coordinates of a CRS.
enum Way {
    /// From longitude and latitude to the CRS.
    ToCrs(Option<Arc<dyn Operation>>),
    /// The CRS is geocentric, so its points are changed to degrees instead.
    ToDegrees(Arc<dyn Operation>),
}

/// The CRS with longitude and latitude in degrees from Greenwich, on the
/// ellipsoid of `crs`.
fn longitude_latitude(crs: &GeodeticCrs) -> Result<GeodeticCrs, Error> {
    let meridian = PrimeMeridian::new(
        ObjectProperties::new("Reference prime meridian"),
        Measure::new(0.0, UnitOfMeasure::DEGREE),
    );
    let datum = GeodeticDatum::new(
        ObjectProperties::new("unnamed datum"),
        crs.ellipsoid().clone(),
        meridian,
    );
    Ok(GeodeticCrs::new(
        ObjectProperties::new("unnamed crs"),
        datum,
        CoordinateSystem::longitude_latitude(UnitOfMeasure::DEGREE),
    )?)
}

impl Way {
    /// Finds the way for one CRS, or `None` if there is none.
    fn find(
        context: &Context,
        catalog: Option<&Arc<dyn OperationCatalog>>,
        crs: &Crs,
    ) -> Result<Option<Self>, Error> {
        let Some(geodetic) = crs.geodetic_crs() else {
            return Ok(None);
        };
        if !geodetic.is_geographic() && !geodetic.is_geocentric() {
            return Ok(None);
        }
        let degrees = Crs::Geodetic(longitude_latitude(geodetic)?);
        let mut planner = OperationPlanner::builder()
            .spatial_criterion(SpatialCriterion::PartialIntersection)
            .grid_use(GridUse::DiscardMissing)
            .grid_available(grid_check(context));
        if let Some(catalog) = catalog {
            planner = planner.catalog(Arc::clone(catalog));
        }
        let planner = planner.build();
        let run = |operation: &CoordinateOperation| create(context, operation, false).1;
        if matches!(crs, Crs::Geodetic(crs) if crs.is_geocentric()) {
            let operations = planner.operations(crs, &degrees)?;
            let [only] = operations.as_slice() else {
                return Ok(None);
            };
            return Ok(run(only).map(|run| Self::ToDegrees(run)));
        }
        let source = catalog.map(|catalog| &**catalog as &dyn CrsSource);
        let flat = crs.demote_to_2d(None, source)?;
        let operations = planner.operations(&degrees, &flat)?;
        let without_grids = operations
            .iter()
            .find(|operation| grid_names(operation).is_empty());
        let best = without_grids.or(operations.first());
        Ok(best.map(|operation| Self::ToCrs(run(operation).map(|run| run as _))))
    }

    /// Upstream's `reproject_bbox`. `None` if no point of the area has
    /// coordinates in the CRS.
    fn extent(&self, area: Degrees, longitude: LongitudeAxis) -> Option<Extent> {
        let [west, south, east, north] = area;
        let run = match self {
            Self::ToDegrees(run) => {
                return Some(Extent {
                    min: [west, south],
                    max: [east, north],
                    longitude,
                    to_degrees: Some(Arc::clone(run)),
                });
            }
            Self::ToCrs(run) => run,
        };
        let (mut min, mut max) = ([-f64::MAX; 2], [f64::MAX; 2]);
        if area != WORLD {
            std::mem::swap(&mut min, &mut max);
            let run = run.as_ref()?;
            let step_x = (east - west) / f64::from(STEPS);
            let step_y = (north - south) / f64::from(STEPS);
            for step in (0..=STEPS).map(f64::from) {
                let (x, y) = (west + step * step_x, south + step * step_y);
                for (x, y) in [(x, south), (x, north), (west, y), (east, y)] {
                    // Upstream uses the time 0 here.
                    let Ok(point) = run.forward(Coord::new(x, y, 0.0, 0.0)) else {
                        continue;
                    };
                    min = [min[0].min(point.x), min[1].min(point.y)];
                    max = [max[0].max(point.x), max[1].max(point.y)];
                }
            }
        }
        (min[0] <= max[0]).then_some(Extent {
            min,
            max,
            longitude,
            to_degrees: None,
        })
    }
}

/// Where a geographic CRS in degrees has its longitude.
pub fn longitude_axis(crs: Option<&Arc<Crs>>) -> LongitudeAxis {
    let Some(Crs::Geodetic(crs)) = crs.map(|crs| &**crs) else {
        return LongitudeAxis::None;
    };
    let [first, second, ..] = crs.coordinate_system().axes() else {
        return LongitudeAxis::None;
    };
    if !crs.is_geographic() {
        return LongitudeAxis::None;
    }
    let (axis, position) = if first.direction() == AxisDirection::East {
        (first, LongitudeAxis::First)
    } else if second.direction() == AxisDirection::East {
        (second, LongitudeAxis::Second)
    } else {
        return LongitudeAxis::None;
    };
    let factor = axis.unit().conversion_to_si();
    if (factor - PI / 180.0).abs() < 1e-14 {
        position
    } else {
        LongitudeAxis::None
    }
}

/// Size of an area on a unit sphere.
fn size([west, south, east, north]: Degrees) -> f64 {
    let radians = |degrees: f64| degrees / 180.0 * PI;
    let (w, s, e, n) = (radians(west), radians(south), radians(east), radians(north));
    let e = if w > e { e + 2.0 * PI } else { e };
    (e - w) * (sin(n) - sin(s))
}

/// An operation and its place in one area of use.
pub type Prepared = (Arc<PlannedOperation>, Candidate);

/// Puts the areas of use of the operations into the coordinates of the CRSs.
///
/// An area over the antimeridian gives two results. An operation is left out if
/// no point of its area has coordinates in both CRSs.
///
/// Upstream: `pj_create_prepared_operations`.
pub fn prepare(
    context: &Context,
    catalog: Option<&Arc<dyn OperationCatalog>>,
    [source, target]: [&Crs; 2],
    operations: &[Arc<PlannedOperation>],
) -> Result<Vec<Prepared>, Error> {
    let Some(from) = Way::find(context, catalog, source)? else {
        return Ok(Vec::new());
    };
    let Some(to) = Way::find(context, catalog, target)? else {
        return Ok(Vec::new());
    };
    let mut prepared = Vec::new();
    for planned in operations {
        let operation = planned.operation();
        let domain = operation.domains().first();
        let validity = domain.and_then(|domain| domain.domain_of_validity());
        let bounds = validity.and_then(|extent| extent.geographic_elements().first());
        let area = bounds.map_or(WORLD, |area| {
            [area.west(), area.south(), area.east(), area.north()]
        });
        let area_name = validity.and_then(|extent| extent.description());
        let [west, south, east, north] = area;
        let parts = if west <= east {
            vec![area]
        } else {
            vec![[west, south, 180.0, north], [-180.0, south, east, north]]
        };
        for part in parts {
            let source = from.extent(part, longitude_axis(operation.source_crs()));
            let target = to.extent(part, longitude_axis(operation.target_crs()));
            let (Some(source), Some(target)) = (source, target) else {
                continue;
            };
            let candidate = Candidate {
                name: planned.name(),
                operation: planned.runnable(),
                needs_grid: !grid_names(operation).is_empty(),
                accuracy: planned.accuracy().unwrap_or(-1.0),
                area_name: area_name.unwrap_or_default().to_owned(),
                area: size(part),
                source,
                target,
            };
            prepared.push((Arc::clone(planned), candidate));
        }
    }
    Ok(prepared)
}
