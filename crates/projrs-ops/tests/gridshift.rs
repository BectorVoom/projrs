//! `gridshift`. The expected values are those of `PROJ/test/gie/gridshift.gie`.

#![allow(clippy::unwrap_used)]

mod grid_files;

use std::sync::Arc;

use grid_files::TestFiles;
use projrs_core::{Coord, DEG_TO_RAD, IoUnits, Operation, RAD_TO_DEG, TransformError};
use projrs_grids::GridFiles;
use projrs_ops::{OperationError, ProjOperation, Resources};

/// The test files, opened for the first point.
struct Deferred;

impl Resources for Deferred {
    fn grid_files(&self) -> Arc<dyn GridFiles> {
        Arc::new(TestFiles::default())
    }

    fn defers_grids(&self) -> bool {
        true
    }
}

fn create(definition: &str) -> Result<ProjOperation, OperationError> {
    ProjOperation::with_resources(definition, &TestFiles::default())
}

fn degrees([x, y, z]: [f64; 3]) -> Coord {
    Coord::new(x * DEG_TO_RAD, y * DEG_TO_RAD, z, 0.0)
}

fn code(definition: &str) -> i32 {
    create(definition).unwrap_err().upstream_code()
}

#[test]
fn errors_of_the_definition() {
    assert_eq!(code("proj=gridshift"), 1026);
    assert_eq!(code("proj=gridshift grids=tests/i_do_not_exist.tif"), 1029);
    // No grid of another format, and `null` has no `TYPE`.
    assert_eq!(
        code("proj=gridshift grids=tests/nkgrf03vel_realigned_z_extract.gtx"),
        1029
    );
    assert_eq!(code("proj=gridshift grids=null"), 1029);
    assert_eq!(
        code("proj=gridshift grids=@nothing interpolation=invalid"),
        1027
    );
    assert_eq!(code("proj=gridshift grids=@nothing coord_type=other"), 1026);
    // Without any grid, the coordinates count as geographic.
    assert_eq!(
        code("proj=gridshift grids=@nothing coord_type=projected"),
        1026
    );
}

/// Unlike `hgridshift`, a list without grids has no point inside (`apply` in
/// `gridshift.cpp`).
#[test]
fn an_empty_list_covers_no_point() {
    let operation = create("proj=gridshift grids=@nothing").unwrap();
    assert_eq!(operation.input_units(), IoUnits::Radians);
    let point = degrees([2.0, 49.0, 0.0]);
    assert_eq!(operation.forward(point), Err(TransformError::OutsideGrid));
    assert_eq!(operation.inverse(point), Err(TransformError::OutsideGrid));
}

#[test]
fn a_deferred_grid_fails_at_the_point() {
    let definition = "proj=gridshift grids=tests/i_do_not_exist.tif";
    let operation = ProjOperation::with_resources(definition, &Deferred).unwrap();
    assert_eq!(operation.input_units(), IoUnits::Any);
    let point = degrees([2.0, 49.0, 0.0]);
    for _ in 0..2 {
        let error = operation.forward(point).unwrap_err();
        assert_eq!(error.upstream_code(), 1029);
    }
    let definition = "proj=gridshift grids=@nothing coord_type=projected";
    let operation = ProjOperation::with_resources(definition, &Deferred).unwrap();
    assert_eq!(operation.input_units(), IoUnits::Projected);
}

/// Checks a forward result, and the way back if `back` is set.
fn check(definition: &str, accept: [f64; 3], expect: [f64; 3], tolerance: f64, back: bool) {
    let operation = create(definition).unwrap();
    let result = operation.forward(degrees(accept)).unwrap();
    // A degree has about 111 km.
    let dx = (result.x * RAD_TO_DEG - expect[0]) * 111_000.0;
    let dy = (result.y * RAD_TO_DEG - expect[1]) * 111_000.0;
    let dz = result.z - expect[2];
    let close = dx.abs() < tolerance && dy.abs() < tolerance && dz.abs() < tolerance;
    assert!(close, "{definition} {accept:?}: {dx} {dy} {dz}");
    if back {
        let back = operation.inverse(result).unwrap();
        let dx = (back.x * RAD_TO_DEG - accept[0]) % 360.0 * 111_000.0;
        let dy = (back.y * RAD_TO_DEG - accept[1]) * 111_000.0;
        let dz = back.z - accept[2];
        let close = dx.abs() < tolerance && dy.abs() < tolerance && dz.abs() < tolerance;
        assert!(close, "{definition} {accept:?} back: {dx} {dy} {dz}");
    }
}

const CONUS: &str = "tests/us_noaa_nadcon5_nad83_2007_nad83_2011_conus_extract.tif";
const ALASKA: &str = "tests/us_noaa_nadcon5_nad83_2007_nad83_2011_alaska_extract.tif";

#[test]
fn horizontal_grids_with_subgrids() {
    for name in ["", "_no_grid_name"] {
        let definition = format!("proj=gridshift grids=tests/test_hgrid_with_subgrid{name}.tif");
        for (accept, expect) in [
            (
                [-115.541_666_7, 51.166_666_7, 0.0],
                [-115.542_709_288_8, 51.166_689_997_2, 0.0],
            ),
            (
                [-80.504_166_7, 44.545_833_3, 0.0],
                [-80.504_016_158_33, 44.545_882_723_6, 0.0],
            ),
        ] {
            check(&definition, accept, expect, 0.0005, true);
        }
    }
}

#[test]
fn geoid_grid_at_the_antimeridian() {
    let definition = "proj=gridshift grids=tests/us_noaa_geoid06_ak_subset_at_antimeridian.tif";
    for (x, result_x, z) in [
        (179.99, 179.99, -2.2226),
        (-179.99, -179.99, -2.3488),
        (179.999_999, 179.999_999, -2.2872),
        (-179.999_999, -179.999_999, -2.2872),
        (179.8, 179.8, -0.7011),
        (180.183_333_3, -179.816_666_7, -3.1933),
        (-179.816_666_7, -179.816_666_7, -3.1933),
    ] {
        check(definition, [x, 54.5, 0.0], [result_x, 54.5, z], 0.001, true);
    }
    let operation = create(definition).unwrap();
    for x in [179.799, 180.184, -179.816] {
        let result = operation.forward(degrees([x, 54.5, 0.0]));
        assert_eq!(result, Err(TransformError::OutsideGrid), "{x}");
    }
}

#[test]
fn offsets_of_position_and_height() {
    let conus = format!("proj=gridshift grids={CONUS}");
    for (x, y, result_x, result_y) in [
        (-95.5, 37.0, -95.499_999_821_9, 37.000_000_014_7),
        (
            -95.491_666_666_6,
            37.008_333_333_3,
            -95.491_666_488_9,
            37.008_333_348_4,
        ),
        (
            -95.491_666_666_7,
            37.008_333_333_4,
            -95.491_666_489_0,
            37.008_333_348_5,
        ),
    ] {
        check(
            &conus,
            [x, y, 10.0],
            [result_x, result_y, 9.984],
            0.001,
            true,
        );
    }
    check(
        &conus,
        [-95.416_667, 37.083_333, 0.0],
        [-95.416_666_825_1, 37.083_333_015_9, -0.0157],
        0.001,
        false,
    );
    check(
        &conus,
        [-95.583_33, 36.916_67, 0.0],
        [-95.583_329_816_6, 36.916_670_010_8, -0.0157],
        0.001,
        true,
    );
    // Positions and heights in separate grids, alone and behind a grid with both.
    let both = format!("proj=gridshift grids={CONUS},{ALASKA}");
    check(
        &both,
        [-95.5, 37.0, 10.0],
        [-95.499_999_821_9, 37.000_000_014_7, 9.984],
        0.001,
        true,
    );
    for definition in [format!("proj=gridshift grids={ALASKA}"), both] {
        check(
            &definition,
            [-158.0, 61.5, 10.0],
            [-157.999_999_611_5, 61.499_999_564, 9.987],
            0.001,
            true,
        );
        check(
            &definition,
            [-158.1, 61.51, 10.0],
            [-158.099_999_601_1, 61.509_999_545_8, 9.987],
            0.001,
            true,
        );
    }
}

#[test]
fn parameters_change_the_use_of_a_grid() {
    let accept = [-95.491_666_666_6, 37.008_333_333_3, 10.0];
    check(
        &format!("proj=gridshift grids={CONUS} interpolation=biquadratic"),
        accept,
        [-95.491_666_488_93, 37.008_333_348_37, 9.984_340],
        0.000_005,
        true,
    );
    check(
        &format!("proj=gridshift grids={CONUS} interpolation=bilinear"),
        accept,
        [-95.491_666_488_93, 37.008_333_348_38, 9.984_341],
        0.000_001,
        true,
    );
    check(
        &format!("proj=gridshift grids={CONUS} no_z_transform"),
        [-95.5, 37.0, 10.0],
        [-95.499_999_821_9, 37.000_000_014_7, 10.0],
        0.001,
        true,
    );
    check(
        "proj=gridshift grids=tests/test_hydroid_height.tif",
        [2.0, 49.0, 0.0],
        [2.0, 49.0, 44.643_493_652],
        0.0005,
        false,
    );
    // The biquadratic inverse does not iterate.
    let operation = create(
        "proj=gridshift interpolation=biquadratic \
         grids=tests/us_noaa_nadcon5_nad83_1986_nad83_harn_conus_extract_sanfrancisco.tif",
    )
    .unwrap();
    let result = operation
        .inverse(degrees([-122.425_000_968_3, 37.828_674_078_8, 0.0]))
        .unwrap();
    assert!((result.x * RAD_TO_DEG - -122.424_999_939_1).abs() < 5e-11);
    assert!((result.y * RAD_TO_DEG - 37.828_672_800_6).abs() < 5e-11);
}

#[test]
fn projected_grid_with_a_constant_offset() {
    let operation = create("proj=gridshift grids=tests/test_gridshift_projected.tif").unwrap();
    assert_eq!(operation.input_units(), IoUnits::Projected);
    let start = Coord::new(-598_000.0, -1_160_020.0, 0.0, 0.0);
    let result = operation.forward(start).unwrap();
    assert!((result.x - -5_597_999.885).abs() < 0.0005, "{result:?}");
    assert!((result.y - -6_160_019.978).abs() < 0.0005, "{result:?}");
    let back = operation.inverse(result).unwrap();
    assert!((back.x - start.x).abs() < 0.0005 && (back.y - start.y).abs() < 0.0005);
}

#[test]
fn grid_that_cannot_be_used() {
    assert_eq!(
        code("proj=gridshift grids=tests/test_vgrid_unsupported_byte.tif"),
        1029
    );
    let definition = format!("proj=gridshift grids={CONUS} coord_type=projected");
    assert_eq!(code(&definition), 1026);
}
