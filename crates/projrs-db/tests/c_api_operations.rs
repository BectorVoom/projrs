//! Coordinate operations from the catalog, from upstream's C API tests.

// Upstream: PROJ/test/unit/test_c_api.cpp

#![allow(clippy::unwrap_used, clippy::panic)]

mod planner;
mod proj_db;

use std::sync::Arc;

use planner::{catalogs, crs, name};
use projrs_core::catalog::AuthorityCode;
use projrs_core::conversion::CoordinateOperation;
use projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions};
use projrs_core::user_input::{UserInputReader, UserObject};
use projrs_ops::planner::{GridUse, OperationPlanner, SpatialCriterion};

/// The planner with upstream's factory context of the operations test: the
/// operations must only touch the area, whatever their grids.
fn ignoring_grids(catalog: &Arc<dyn projrs_core::catalog::OperationCatalog>) -> OperationPlanner {
    OperationPlanner::builder()
        .catalog(Arc::clone(catalog))
        .spatial_criterion(SpatialCriterion::PartialIntersection)
        .grid_use(GridUse::Ignore)
        .build()
}

fn steps(operation: &CoordinateOperation) -> &[CoordinateOperation] {
    match operation {
        CoordinateOperation::Concatenated(chain) => chain.operations(),
        _ => &[],
    }
}

// Upstream: test_c_api.cpp CApi.proj_create_operations
#[test]
fn operations_between_nad27_and_nad83() {
    for catalog in catalogs() {
        let source = crs(&catalog, "EPSG:4267");
        let target = crs(&catalog, "EPSG:4269");
        let list = ignoring_grids(&catalog)
            .operations(&source, &target)
            .unwrap();
        assert_eq!(list.len(), 10);
        // An index past the end gives nothing, as upstream answers null.
        // A negative index has no Rust form.
        assert!(list.get(10).is_none());
        let first = &list[0];
        assert!(!first.has_ballpark_transformation());
        assert_eq!(name(first), "NAD27 to NAD83 (4)");
    }
}

// Upstream: test_c_api.cpp CApi.proj_concatoperation_get_step
#[test]
fn steps_of_a_concatenated_operation() {
    for catalog in catalogs() {
        let id = AuthorityCode::new("EPSG", "8048");
        let single = catalog.coordinate_operation(&id, false).unwrap();
        assert!(!matches!(single, CoordinateOperation::Concatenated(_)));
        assert!(steps(&single).is_empty());

        let source = crs(&catalog, "EPSG:28356");
        let target = crs(&catalog, "EPSG:7856");
        let list = ignoring_grids(&catalog)
            .operations(&source, &target)
            .unwrap();
        assert!(!list.is_empty());
        let CoordinateOperation::Concatenated(chain) = &list[0] else {
            panic!("not concatenated: {}", name(&list[0]));
        };
        let chained = chain.operations();
        assert_eq!(chained.len(), 3);
        // Upstream indexes -1 and 3 give null; only the latter exists in Rust.
        assert!(chained.get(3).is_none());
        let domains = chained[1].domains();
        assert!(domains[0].scope().is_some_and(|scope| !scope.is_empty()));
        assert!(!chained[1].properties().remarks().is_empty());
    }
}

// Upstream: test_c_api.cpp CApi.proj_coordoperation_get_accuracy
// A CRS has no accuracy in Rust: accuracies live on operations, so the call
// that upstream makes with EPSG:4326 is rejected by the compiler.
#[test]
fn accuracies_of_operations() {
    for catalog in catalogs() {
        let id = AuthorityCode::new("EPSG", "1170");
        let operation = catalog.coordinate_operation(&id, false).unwrap();
        let value = operation.accuracies().first().unwrap().value();
        assert_eq!(value.parse::<f64>().unwrap(), 16.0);

        let read = UserInputReader::new().read("+proj=helmert").unwrap();
        let accuracies = match &read {
            UserObject::Operation(operation) => operation.accuracies(),
            UserObject::Transformation(transformation) => transformation.accuracies(),
            _ => panic!("not an operation: {read:?}"),
        };
        assert!(accuracies.is_empty());
    }
}

// Upstream: test_c_api.cpp CApi.proj_create_from_database_grid_alternative_null_old_proj_grid_name
#[test]
fn a_grid_name_from_the_catalog() {
    for catalog in catalogs() {
        // Upstream reads without the names that PROJ uses then substitutes on
        // export through the open database. Rust substitutes on reading, so
        // this reads with the names that PROJ uses.
        let id = AuthorityCode::new("EPSG", "9484");
        let operation = catalog.coordinate_operation(&id, true).unwrap();
        let text = operation.to_proj_string(&ProjStringOptions::new()).unwrap();
        assert!(text.contains("no_kv_href2008a.tif"), "{text}");
    }
}
