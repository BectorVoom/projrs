// Upstream: PROJ/test/unit/gie_self_tests.cpp gie.proj_factors

//! Scale and distortion of the projections of CRSs.

#![cfg(feature = "sqlite")]
#![allow(clippy::unwrap_used)]

mod database;

use std::f64::consts::FRAC_PI_2;

use projrs::{Context, Coord, CrsFactors, DEG_TO_RAD, Error, Factors, ProjOperation};
use projrs_core::user_input::UserObject;

fn context() -> Context {
    Context::builder()
        .database_path(database::database("crs_factors").clone())
        .build()
}

fn create(text: &str) -> Result<CrsFactors, Error> {
    let context = context();
    let UserObject::Crs(crs) = context.create_from_user_input(text)? else {
        unreachable!("not a CRS: {text}");
    };
    CrsFactors::new(&context, &crs)
}

fn degrees(longitude: f64, latitude: f64) -> Coord {
    Coord::from_xy(longitude * DEG_TO_RAD, latitude * DEG_TO_RAD)
}

fn of_crs(text: &str, point: Coord) -> Factors {
    create(text).unwrap().at(point).unwrap()
}

fn of_operation(text: &str, point: Coord) -> Factors {
    ProjOperation::new(text).unwrap().factors(point).unwrap()
}

#[track_caller]
fn close(value: f64, expected: f64, limit: f64) {
    assert!((value - expected).abs() <= limit, "{value} != {expected}");
}

/// Upstream's checks for UTM on its central meridian at the equator.
#[track_caller]
fn check_utm(factors: &Factors, scale: f64, areal: f64) {
    close(factors.meridional_scale, scale, 1e-8);
    close(factors.parallel_scale, scale, 1e-8);
    close(factors.angular_distortion, 0.0, 1e-7);
    close(factors.meridian_parallel_angle, FRAC_PI_2, 1e-7);
    close(factors.areal_scale, areal, 1e-7);
}

// Upstream: gie_self_tests.cpp gie.proj_factors
#[test]
fn a_projected_crs_has_the_factors_of_its_projection() {
    let point = degrees(12.0, 55.0);
    let expected = of_operation("+proj=merc +ellps=WGS84", point);
    assert_eq!(of_crs("EPSG:3395", point), expected);
}

// Upstream: gie_self_tests.cpp gie.proj_factors
#[test]
fn the_axes_and_units_of_a_crs_change_nothing() {
    let point = degrees(-110.0, 30.0);
    let feet = "+proj=tmerc +lat_0=31 +lon_0=-110.166666666667 \
                +k=0.9999 +x_0=213360 +y_0=0 +ellps=GRS80 +units=ft";
    let (expected, factors) = (of_operation(feet, point), of_crs("EPSG:2222", point));
    close(factors.meridional_scale, 0.99990319, 1e-8);
    close(factors.meridional_scale, expected.meridional_scale, 1e-10);
    close(factors.parallel_scale, expected.parallel_scale, 1e-10);
    close(
        factors.angular_distortion,
        expected.angular_distortion,
        1e-7,
    );

    // Northing comes first in this CRS.
    let point = degrees(9.0, 0.0);
    let expected = of_operation("+proj=utm +zone=32 +ellps=GRS80", point);
    let factors = of_crs("EPSG:3044", point);
    check_utm(&factors, 0.9996, 0.99920016);
    assert_eq!(factors, expected);
}

// Upstream: gie_self_tests.cpp gie.proj_factors
#[test]
fn the_prime_meridian_can_be_another_one() {
    let factors = of_crs("EPSG:27571", degrees(0.0689738, 49.508567));
    close(factors.meridional_scale, 1.0 - 12.26478760e-5, 1e-8);
}

// Upstream: gie_self_tests.cpp gie.proj_factors
#[test]
fn a_compound_crs_has_the_factors_of_its_first_part() {
    let factors = of_crs("EPSG:5972", degrees(10.729030600, 59.916494500));
    close(factors.meridional_scale, 1.0 - 28.54587730e-5, 1e-8);
}

// Upstream: gie_self_tests.cpp gie.proj_factors
#[test]
fn a_crs_without_a_projection_has_no_factors() {
    for code in ["EPSG:4326", "EPSG:4978", "EPSG:5773"] {
        assert!(matches!(create(code), Err(Error::WrongObject { .. })));
    }
}

// Upstream: gie_self_tests.cpp gie.proj_factors
#[test]
fn a_derived_projected_crs_counts_both_conversions() {
    let point = degrees(9.0, 0.0);
    let same = include_str!("data/derived_projected_same.wkt");
    check_utm(&of_crs(same, point), 0.9996, 0.99920016);
    let scaled = include_str!("data/derived_projected_scaled.wkt");
    check_utm(&of_crs(scaled, point), 0.99969996, 0.99940001);
    let feet = include_str!("data/derived_projected_feet.wkt");
    check_utm(&of_crs(feet, point), 0.99969996, 0.99940001);
    let northing = include_str!("data/derived_projected_northing.wkt");
    let factors = of_crs(northing, point);
    check_utm(&factors, 0.9996, 0.99920016);
    close(factors.meridian_convergence, 0.0, 1e-7);
}

/// The values are from upstream's library. The projection string of this CRS is
/// a pipeline with an ellipsoid that is not GRS80.
#[test]
fn a_pipeline_uses_the_ellipsoid_of_its_steps() {
    let factors = of_crs("EPSG:27500", degrees(7.629577, 48.132732));
    close(factors.meridional_scale, 0.999_790_337_826_826_1, 1e-10);
    close(factors.parallel_scale, 0.9997903378384424, 1e-10);
    close(factors.areal_scale, 0.999_580_719_623_493, 1e-10);
}
