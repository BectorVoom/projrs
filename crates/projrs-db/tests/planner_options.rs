// Upstream: PROJ/test/unit/test_c_api.cpp

//! The options of the operation planner, as the C API uses them.

#![allow(clippy::unwrap_used)]

mod planner;
mod proj_db;

use std::sync::Arc;

use planner::{between, catalogs, name};
use projrs_core::catalog::OperationCatalog;
use projrs_core::conversion::CoordinateOperation;
use projrs_ops::planner::{
    GridUse, IntermediateUse, OperationPlanner, PlannerBuilder, SpatialCriterion, grid_names,
};

/// `proj_create_operation_factory_context` without an authority.
fn plain(catalog: &Arc<dyn OperationCatalog>) -> PlannerBuilder {
    OperationPlanner::builder().catalog(Arc::clone(catalog))
}

/// All operations that touch the area, whatever their grids.
fn generous(catalog: &Arc<dyn OperationCatalog>) -> PlannerBuilder {
    plain(catalog)
        .spatial_criterion(SpatialCriterion::PartialIntersection)
        .grid_use(GridUse::Ignore)
}

#[test]
fn superseded_operations() {
    for catalog in catalogs() {
        // AGD84 to WGS 84.
        for (discard, count) in [(true, 4), (false, 5)] {
            let planner = generous(&catalog).discard_superseded(discard);
            let found = between(&catalog, planner, "EPSG:4203", "EPSG:4326");
            assert_eq!(found.len(), count);
        }
    }
}

#[test]
fn ballpark_operations() {
    for catalog in catalogs() {
        // NAD27 to ETRS89.
        for (allow, count) in [(true, 1), (false, 0)] {
            let planner = generous(&catalog).allow_ballpark(allow);
            let found = between(&catalog, planner, "EPSG:4267", "EPSG:4258");
            assert_eq!(found.len(), count);
            assert!(
                found
                    .iter()
                    .all(CoordinateOperation::has_ballpark_transformation)
            );
        }
    }
}

#[test]
fn crs_in_the_middle() {
    let over_etrs89 = "ED50 to ETRS89 (10) + ETRS89 to ETRS89-FRA [RGF93 v1]";
    let ballpark = "Ballpark geographic offset from ED50 to ETRS89-FRA [RGF93 v1]";
    for catalog in catalogs() {
        let through = |id: &str| vec![id.parse().unwrap()];
        for (planner, expected) in [
            (plain(&catalog), over_etrs89),
            (
                plain(&catalog).intermediate_use(IntermediateUse::Never),
                ballpark,
            ),
            (
                plain(&catalog).intermediates(through("EPSG:4258")),
                over_etrs89,
            ),
            (
                plain(&catalog)
                    .authority("any")
                    .intermediates(through("EPSG:4267"))
                    .intermediate_use(IntermediateUse::Always),
                ballpark,
            ),
        ] {
            let found = between(&catalog, planner, "EPSG:4230", "EPSG:4171");
            let names: Vec<_> = found.iter().map(name).collect();
            assert_eq!(names, [expected]);
        }
    }
}

#[test]
fn grids_of_a_chain() {
    for catalog in catalogs() {
        let planner = generous(&catalog);
        let found = between(&catalog, planner, "EPSG:9518", "EPSG:4979");
        let with_grid = &found[0];
        let grids = grid_names(with_grid);
        assert_eq!(grids.len(), 1, "{grids:?}");
        assert_eq!(grid_names(&with_grid.inverse().unwrap()), grids);
        assert!(grid_names(found.last().unwrap()).is_empty());
    }
}
