// Upstream: PROJ/test/unit/test_operation.cpp

//! Operations with longitude before latitude, and easting before northing.

#![allow(clippy::unwrap_used)]

mod planner;
mod proj_db;

use std::sync::Arc;

use planner::{between, builder, catalogs, crs, name, proj};
use projrs_core::catalog::OperationCatalog;
use projrs_core::conversion::CoordinateOperation;
use projrs_core::crs::{BoundCrs, CompoundCrs, Crs, GeodeticCrs};
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_ops::planner::OperationPlanner;

/// Upstream's `createOperation`: no catalog, the first result.
fn single(source: &Crs, target: &Crs) -> CoordinateOperation {
    let planner = OperationPlanner::builder().build();
    planner.operations(source, target).unwrap().remove(0)
}

fn is_same(a: &CoordinateOperation, b: &CoordinateOperation) -> bool {
    a.is_equivalent_to(b, Criterion::Strict)
}

fn catalog() -> Arc<dyn OperationCatalog> {
    let [sqlite, _] = catalogs();
    sqlite
}

// Upstream: test_operation.cpp operation.normalizeForVisualization
#[test]
fn swapped_ends_leave_no_steps() {
    let catalog = catalog();
    for (source, target, expected) in [
        (
            "EPSG:4326",
            "EPSG:32631",
            "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=utm \
             +zone=31 +ellps=WGS84",
        ),
        (
            "EPSG:32631",
            "EPSG:4326",
            "+proj=pipeline +step +inv +proj=utm +zone=31 +ellps=WGS84 +step +proj=unitconvert \
             +xy_in=rad +xy_out=deg",
        ),
        (
            "EPSG:4326",
            "EPSG:3040",
            "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=utm \
             +zone=28 +ellps=GRS80",
        ),
    ] {
        let operation = single(&crs(&catalog, source), &crs(&catalog, target));
        let normalized = operation.normalize_axis_order().unwrap();
        assert!(!is_same(&normalized, &operation));
        assert_eq!(proj(&normalized), expected);
    }
}

// Upstream: test_operation.cpp operation.normalizeForVisualization
#[test]
fn nothing_to_swap() {
    let catalog = catalog();
    let operation = single(&crs(&catalog, "EPSG:32631"), &crs(&catalog, "EPSG:32632"));
    assert_eq!(operation.normalize_axis_order().unwrap(), operation);
}

// Upstream: test_operation.cpp operation.normalizeForVisualization
#[test]
fn from_a_compound_crs() {
    let catalog = catalog();
    let source = CompoundCrs::new(
        ObjectProperties::default(),
        vec![
            crs(&catalog, "EPSG:4326").into(),
            crs(&catalog, "EPSG:3855").into(),
        ],
    )
    .unwrap();
    let source = Crs::from(source);
    let target = crs(&catalog, "EPSG:4979");
    let find = |has_proj_names| {
        let planner = builder(&catalog, "EPSG")
            .use_proj_grid_names(has_proj_names)
            .build();
        planner.operations(&source, &target).unwrap()
    };
    let operations = find(false);
    assert!(operations.len() >= 3);
    // Upstream writes `us_nga_egm08_25.tif`, because its writer looks up the grid
    // in the database. Here, only the planner renames grids.
    let normalized = operations[1].normalize_axis_order().unwrap();
    assert_eq!(
        proj(&normalized),
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=vgridshift \
         +grids=Und_min2.5x2.5_egm2008_isw=82_WGS84_TideFree +multiplier=1 +step \
         +proj=unitconvert +xy_in=rad +xy_out=deg"
    );
    // The same operation with PROJ's names comes first, as in upstream.
    let renamed = &find(true)[0];
    assert_eq!(name(renamed), name(&operations[1]));
    assert_eq!(
        proj(&renamed.normalize_axis_order().unwrap()),
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=vgridshift \
         +grids=us_nga_egm08_25.tif +multiplier=1 +step +proj=unitconvert +xy_in=rad +xy_out=deg"
    );
}

/// A height has no horizontal axes, so the other end decides for both.
// Upstream: test_operation.cpp operation.normalizeForVisualization
#[test]
fn heights_follow_the_other_end() {
    let catalog = catalog();
    for (source, target) in [("EPSG:4937", "EPSG:5776"), ("EPSG:5776", "EPSG:4937")] {
        let operations = between(&catalog, builder(&catalog, "EPSG"), source, target);
        let operation = &operations[0];
        assert!(proj(operation).contains("+proj=axisswap +order=2,1"));
        let normalized = proj(&operation.normalize_axis_order().unwrap());
        assert!(!normalized.contains("+proj=axisswap"), "{normalized}");
        assert!(normalized.contains("+proj=vgridshift"), "{normalized}");
    }
}

#[test]
fn from_a_bound_crs() {
    let base = Arc::new(Crs::Geodetic(GeodeticCrs::epsg_4269()));
    let shift = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
    let source = Crs::Bound(BoundCrs::from_towgs84(base, &shift).unwrap());
    let operation = single(&source, &crs(&catalog(), "EPSG:4326"));
    assert_eq!(
        proj(&operation.normalize_axis_order().unwrap()),
        "+proj=pipeline +step +proj=unitconvert +xy_in=deg +xy_out=rad +step +proj=push +v_3 \
         +step +proj=cart +ellps=GRS80 +step +proj=helmert +x=1 +y=2 +z=3 +rx=4 +ry=5 +rz=6 +s=7 \
         +convention=position_vector +step +inv +proj=cart +ellps=WGS84 +step +proj=pop +v_3 \
         +step +proj=unitconvert +xy_in=rad +xy_out=deg"
    );
}

/// The areas of the two steps of `EPSG:8047` have nothing in common.
#[test]
fn a_concatenated_operation_keeps_its_facts() {
    for operation in [
        proj_db::sqlite()
            .coordinate_operation("EPSG", "8047", false)
            .unwrap(),
        proj_db::compact()
            .coordinate_operation("EPSG", "8047", false)
            .unwrap(),
    ] {
        assert!(matches!(operation, CoordinateOperation::Concatenated(_)));
        let normalized = operation.normalize_axis_order().unwrap();
        assert!(!is_same(&normalized, &operation));
        assert!(!proj(&normalized).is_empty());
        assert_eq!(normalized.accuracies(), operation.accuracies());
        let (new, old) = (normalized.properties(), operation.properties());
        assert_eq!(new.remarks(), old.remarks());
        assert_eq!(
            name(&normalized),
            format!(
                "{} (with axis order normalized for visualization)",
                name(&operation)
            )
        );
        assert_eq!(
            new.identifiers()[0].code_space(),
            Some("DERIVED_FROM(EPSG)")
        );
        assert_eq!(normalized.domains().len(), 1);
    }
}
