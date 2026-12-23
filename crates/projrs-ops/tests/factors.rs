// Upstream: PROJ/test/unit/gie_self_tests.cpp gie.proj_factors

//! Scale and distortion of operations, as `proj_factors` reports them.
//!
//! Expected values come from upstream, with only the parts that need no CRS.

#![allow(clippy::unwrap_used)]

use std::f64::consts::FRAC_PI_2;

use projrs_core::{Coord, DEG_TO_RAD, Operation, TransformError};
use projrs_ops::ProjOperation;

fn radians(longitude: f64, latitude: f64) -> Coord {
    Coord::from_xy(longitude * DEG_TO_RAD, latitude * DEG_TO_RAD)
}

fn operation(definition: &str) -> ProjOperation {
    ProjOperation::new(definition).unwrap()
}

// Upstream: gie_self_tests.cpp gie.proj_factors
#[test]
fn mercator_has_no_distortion() {
    let operation = operation("+proj=merc +ellps=WGS84");
    let factors = operation.factors(radians(12.0, 55.0)).unwrap();
    assert!(operation.forward(radians(12.0, 55.0)).is_ok());
    assert!((factors.angular_distortion - 0.0).abs() < 1e-7);
    assert!((factors.meridian_parallel_angle - FRAC_PI_2).abs() < 1e-7);
    assert_eq!(factors.meridian_convergence, 0.0);
}

// Upstream: gie_self_tests.cpp gie.proj_factors
#[test]
fn feet_keep_the_same_scales() {
    let operation = operation(
        "+proj=tmerc +lat_0=31 +lon_0=-110.166666666667 \
         +k=0.9999 +x_0=213360 +y_0=0 +ellps=GRS80 +units=ft",
    );
    let factors = operation.factors(radians(-110.0, 30.0)).unwrap();
    assert!((factors.meridional_scale - 0.99990319).abs() < 1e-8);
    assert!((factors.parallel_scale - 0.99990319).abs() < 1e-8);
    assert!(factors.angular_distortion.abs() < 1e-7);
    assert!((factors.meridian_parallel_angle - FRAC_PI_2).abs() < 1e-7);
}

// Upstream: gie_self_tests.cpp gie.proj_factors
#[test]
fn utm_scales_match_at_the_equator() {
    let operation = operation("+proj=utm +zone=32 +ellps=GRS80");
    let factors = operation.factors(radians(9.0, 0.0)).unwrap();
    assert!((factors.meridional_scale - 0.9996).abs() < 1e-8);
    assert!((factors.parallel_scale - 0.9996).abs() < 1e-8);
    assert!(factors.angular_distortion.abs() < 1e-7);
    assert!((factors.meridian_parallel_angle - FRAC_PI_2).abs() < 1e-7);
    assert!((factors.areal_scale - 0.99920016).abs() < 1e-7);
}

// Upstream: gie_self_tests.cpp gie.proj_factors
#[test]
fn bad_points_have_no_factors() {
    let operation = operation("+proj=merc +ellps=WGS84");
    assert_eq!(
        operation.factors(radians(0.0, 91.0)).unwrap_err(),
        TransformError::InvalidCoordinate
    );
    assert_eq!(
        operation.factors(Coord::from_xy(11.0, 0.0)).unwrap_err(),
        TransformError::InvalidCoordinate
    );
    assert_eq!(
        operation
            .factors(Coord::from_xy(f64::INFINITY, 0.0))
            .unwrap_err(),
        TransformError::InvalidCoordinate
    );
    assert!(operation.factors(radians(0.0, 90.0)).is_ok());
}
