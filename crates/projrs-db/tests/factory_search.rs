// Upstream: PROJ/test/unit/test_factory.cpp

//! The searches for operations between two CRS codes.

#![allow(clippy::unwrap_used, clippy::panic)]

mod proj_db;

use proj_db::{Rows, catalogs};
use projrs_core::catalog::{AuthorityCode, OperationCatalog, OperationQuery};
use projrs_core::conversion::CoordinateOperation;
use projrs_core::object::Criterion;
use projrs_db::object_builder::ObjectCatalog;

fn search(
    catalog: &ObjectCatalog<Rows>,
    source: &str,
    target: &str,
    query: &OperationQuery,
) -> Vec<CoordinateOperation> {
    let source = AuthorityCode::new("EPSG", source);
    let target = AuthorityCode::new("EPSG", target);
    catalog.operations(Some(&source), &target, query).unwrap()
}

fn query(authority: &str) -> OperationQuery {
    OperationQuery {
        authority: authority.to_owned(),
        ..OperationQuery::default()
    }
}

fn codes(operations: &[CoordinateOperation]) -> Vec<String> {
    operations
        .iter()
        .map(|operation| operation.properties().identifiers()[0].code().to_owned())
        .collect()
}

#[track_caller]
fn assert_between_4209_and_4326(operations: &[CoordinateOperation]) {
    assert!(!operations.is_empty());
    for operation in operations {
        let code = |crs: Option<&std::sync::Arc<projrs_core::crs::Crs>>| {
            crs.unwrap().properties().epsg_code()
        };
        assert_eq!(code(operation.source_crs()), Some(4209));
        assert_eq!(code(operation.target_crs()), Some(4326));
        assert!(!operation.properties().is_deprecated());
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createFromCoordinateReferenceSystemCodes
#[test]
fn operations_between_two_codes() {
    for catalog in catalogs() {
        let epsg = query("EPSG");
        assert!(search(&catalog, "-1", "-1", &epsg).is_empty());

        let [source, target] = ["4326", "32631"].map(|code| AuthorityCode::new("EPSG", code));
        let found = catalog.operations(Some(&source), &target, &epsg).unwrap();
        assert_eq!(found.len(), 1);
        assert!(found[0].source_crs().is_some());
        assert!(found[0].target_crs().is_some());
        let conversion = catalog.conversion("EPSG", "16031").unwrap();
        let CoordinateOperation::Conversion(operation) = &found[0] else {
            panic!("{:?}", found[0]);
        };
        assert!(
            operation
                .conversion()
                .is_equivalent_to(&conversion, Criterion::Strict)
        );

        assert_between_4209_and_4326(&search(&catalog, "4209", "4326", &epsg));

        // Romania has a larger area than Poland: 3 m, 10 m, and 1 m.
        let found = search(&catalog, "4179", "4258", &epsg);
        assert_eq!(codes(&found), ["15994", "15993", "1644"]);

        // Superseded transformations are removed.
        let superseded = OperationQuery {
            discard_superseded: true,
            ..epsg
        };
        let found = search(&catalog, "4179", "4258", &superseded);
        assert_eq!(codes(&found), ["15994", "1644"]);
    }
}

// Upstream: test_factory.cpp factory.AuthorityFactory_createFromCoordinateReferenceSystemCodes_anonymous_authority
#[test]
fn operations_of_every_authority() {
    for catalog in catalogs() {
        let any = query("");
        assert_eq!(search(&catalog, "4326", "32631", &any).len(), 1);
        assert_between_4209_and_4326(&search(&catalog, "4209", "4326", &any));
    }
}
