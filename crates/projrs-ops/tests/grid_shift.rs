//! `hgridshift` and `vgridshift` with upstream's grid files.

#![allow(clippy::unwrap_used)]

mod grid_files;

use grid_files::TestFiles;
use projrs_core::{Coord, DEG_TO_RAD, Operation, RAD_TO_DEG, TransformError};
use projrs_ops::{OperationError, ProjOperation};

fn create(definition: &str) -> ProjOperation {
    ProjOperation::with_resources(definition, &TestFiles::default()).unwrap()
}

fn degrees(x: f64, y: f64, z: f64) -> Coord {
    Coord::new(x * DEG_TO_RAD, y * DEG_TO_RAD, z, 0.0)
}

fn check(result: Coord, x: f64, y: f64, tolerance: f64) {
    let (dx, dy) = (result.x * RAD_TO_DEG - x, result.y * RAD_TO_DEG - y);
    assert!(dx.abs() < tolerance && dy.abs() < tolerance, "{dx} {dy}");
}

#[test]
fn ntv2_and_ctable2_go_forward_and_back() {
    for (definition, x, y) in [
        ("proj=hgridshift grids=tests/ntf_r93.gsb", 2.25, 46.5),
        ("proj=hgridshift grids=tests/ntv1_can.dat", -111.5, 45.0),
        ("proj=hgridshift grids=tests/BETA2007.gsb", 8.0, 50.0),
        ("proj=hgridshift grids=tests/conus", -100.0, 40.0),
    ] {
        let operation = create(definition);
        let start = degrees(x, y, 0.0);
        let there = operation.forward(start).unwrap();
        assert!(there != start, "{definition}");
        check(operation.inverse(there).unwrap(), x, y, 1e-10);
    }
}

#[test]
fn a_missing_grid_is_an_error_unless_it_is_optional() {
    let files = TestFiles::default();
    let error = ProjOperation::with_resources("proj=hgridshift grids=nothing", &files).unwrap_err();
    assert!(matches!(error, OperationError::Grid(_)));
    assert_eq!(error.upstream_code(), 1029);
    let operation = create("proj=hgridshift grids=@nothing");
    let start = degrees(5.0, 6.0, 7.0);
    assert_eq!(operation.forward(start).unwrap(), start);
    let operation = create("proj=vgridshift grids=@nothing,null");
    assert_eq!(operation.forward(start).unwrap(), start);
}

#[test]
fn points_outside_all_grids_fail() {
    let operation = create("proj=hgridshift grids=tests/conus");
    let result = operation.forward(degrees(10.0, 40.0, 0.0));
    assert_eq!(result.unwrap_err(), TransformError::OutsideGrid);
    let operation = create("proj=hgridshift grids=tests/conus,null");
    let start = degrees(10.0, 40.0, 0.0);
    assert_eq!(operation.forward(start).unwrap(), start);
}
