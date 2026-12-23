//! `deformation`. The expected values are those of `PROJ/test/gie/deformation.gie`.

#![allow(clippy::unwrap_used)]

mod grid_files;

use grid_files::TestFiles;
use projrs_core::{Coord, DEG_TO_RAD, Operation, RAD_TO_DEG, TransformError};
use projrs_ops::{OperationError, ProjOperation};

const XY: &str = "tests/nkgrf03vel_realigned_xy_extract.ct2";
const Z: &str = "tests/nkgrf03vel_realigned_z_extract.gtx";

fn create(definition: &str) -> Result<ProjOperation, OperationError> {
    ProjOperation::with_resources(definition, &TestFiles::default())
}

/// The operation between two conversions from and to geographic coordinates.
fn check_pipeline(grids: &str) {
    let definition = format!(
        "proj=pipeline step proj=cart ellps=GRS80 \
         step proj=deformation {grids} ellps=GRS80 dt=1 \
         step proj=cart ellps=GRS80 inv"
    );
    let operation = create(&definition).unwrap();
    let start = Coord::new(21.5 * DEG_TO_RAD, 63.0 * DEG_TO_RAD, 0.0, 0.0);
    let mut point = start;
    // `roundtrip 5`, with a tolerance of 0.05 mm.
    for turn in 0..5 {
        let there = operation.forward(point).unwrap();
        if turn == 0 {
            assert!((there.x * RAD_TO_DEG - 21.500_000_004_9).abs() < 4e-10);
            assert!((there.y * RAD_TO_DEG - 62.999_999_993_7).abs() < 4e-10);
            assert!((there.z - 0.0083).abs() < 5e-5);
        }
        point = operation.inverse(there).unwrap();
    }
    assert!((point.x - start.x).abs() * 6_400_000.0 < 5e-5);
    assert!((point.y - start.y).abs() * 6_400_000.0 < 5e-5);
    assert!((point.z - start.z).abs() < 5e-5);
}

#[test]
fn separate_grids() {
    check_pipeline(&format!("xy_grids={XY} z_grids={Z}"));
}

#[test]
fn one_grid() {
    check_pipeline("grids=tests/nkgrf03vel_realigned_extract.tif");
}

#[test]
fn errors_of_the_definition() {
    let code = |parameters: &str| {
        let definition = format!("proj=deformation ellps=GRS80 {parameters}");
        create(&definition).unwrap_err().upstream_code()
    };
    assert_eq!(code(&format!("xy_grids={XY} dt=1")), 1026);
    assert_eq!(code(&format!("z_grids={Z} dt=1")), 1026);
    assert_eq!(code("dt=1"), 1026);
    assert_eq!(
        code(&format!("xy_grids=nonexisting z_grids={Z} dt=1")),
        1029
    );
    assert_eq!(
        code(&format!("xy_grids={XY} z_grids=nonexisting dt=1")),
        1029
    );
    // The grids are opened before the time is looked at.
    assert_eq!(code(&format!("xy_grids={XY} z_grids=nonexisting")), 1029);
    assert_eq!(code("grids=nonexisting"), 1029);
    assert_eq!(code("grids=null"), 1026);
    assert_eq!(code("grids=null dt=1 t_epoch=2000"), 1028);
    assert_eq!(code("grids=null dt=1 t_obs=2000"), 1026);
}

#[test]
fn the_time_of_a_point() {
    // With `+t_epoch`, a point needs a time.
    let operation = create("proj=deformation grids=null ellps=GRS80 t_epoch=2016").unwrap();
    let mut point = Coord::new(2_700_000.0, 1_100_000.0, 5_600_000.0, f64::INFINITY);
    assert_eq!(operation.forward(point), Err(TransformError::MissingTime));
    assert_eq!(operation.inverse(point), Err(TransformError::MissingTime));
    // The grid `null` has no velocity.
    point.t = 2000.0;
    assert_eq!(operation.forward(point), Ok(point));
    assert_eq!(operation.inverse(point), Ok(point));
}

#[test]
fn points_outside_the_grids() {
    // 120° W, 40° N, far from both extracts.
    let point = Coord::new(-2_446_353.8, -4_237_209.075, 4_077_985.572, 0.0);
    for grids in [
        format!("xy_grids={XY} z_grids={Z}"),
        "grids=@nothing".to_owned(),
        "xy_grids=@nothing z_grids=@nothing".to_owned(),
    ] {
        let operation = create(&format!("proj=deformation {grids} dt=1 ellps=GRS80")).unwrap();
        for result in [operation.forward(point), operation.inverse(point)] {
            assert_eq!(result, Err(TransformError::OutsideGrid), "{grids}");
        }
    }
}
