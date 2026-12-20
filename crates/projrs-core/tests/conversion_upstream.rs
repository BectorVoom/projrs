//! Tests for conversions and transformations, ported from upstream.

#![allow(clippy::float_cmp, clippy::panic, clippy::unwrap_used)]

mod crs_samples;

use crs_samples::*;
use projrs_core::conversion::{Conversion, HelmertConvention, Transformation, codes};
use projrs_core::crs::GeodeticCrs;
use projrs_core::datum::EllipsoidDefinition;
use projrs_core::object::Criterion;
use projrs_core::unit::{Measure, UnitOfMeasure};

use Criterion::{Equivalent, Strict};
use codes::{
    METHOD_LAMBERT_CONIC_CONFORMAL_1SP as CONIC_1SP,
    METHOD_LAMBERT_CONIC_CONFORMAL_2SP as CONIC_2SP, METHOD_MERCATOR_VARIANT_A as MERCATOR_A,
    METHOD_MERCATOR_VARIANT_B as MERCATOR_B,
};

fn create(code: i32, values: Vec<Measure>) -> Conversion {
    Conversion::from_method_code(named(""), code, values).unwrap()
}

fn mercator_a(latitude: f64, k: f64) -> Conversion {
    let values = vec![
        degrees(latitude),
        degrees(1.0),
        scale(k),
        metres(3.0),
        metres(4.0),
    ];
    create(MERCATOR_A, values)
}

fn mercator_b(parallel: f64) -> Conversion {
    let values = vec![degrees(parallel), degrees(1.0), metres(3.0), metres(4.0)];
    create(MERCATOR_B, values)
}

fn conic_1sp(latitude: f64, k: f64) -> Conversion {
    let values = vec![
        degrees(latitude),
        degrees(1.0),
        scale(k),
        metres(3.0),
        metres(4.0),
    ];
    create(CONIC_1SP, values)
}

fn conic_2sp(latitude: f64, first: f64, second: f64) -> Conversion {
    let values = vec![
        degrees(latitude),
        degrees(3.0),
        degrees(first),
        degrees(second),
        metres(700_000.0),
        metres(6_600_000.0),
    ];
    create(CONIC_2SP, values)
}

fn values(conversion: &Conversion) -> Vec<f64> {
    let values = conversion.values().iter();
    values
        .map(|entry| entry.value.as_measure().unwrap().value())
        .collect()
}

fn assert_near(actual: &[f64], expected: &[(f64, f64)]) {
    assert_eq!(actual.len(), expected.len());
    for (actual, (expected, tolerance)) in actual.iter().zip(expected) {
        assert!(
            (actual - expected).abs() <= *tolerance,
            "{actual} is not {expected}"
        );
    }
}

fn wgs84() -> EllipsoidDefinition {
    EllipsoidDefinition::wgs84()
}

fn grs80() -> EllipsoidDefinition {
    EllipsoidDefinition::grs1980()
}

fn is_same(a: &Conversion, b: &Conversion, ellipsoid: &EllipsoidDefinition) -> bool {
    a.is_equivalent_on(Some(ellipsoid), b, Some(ellipsoid), Equivalent)
}

/// The minor axis is longer than the major one.
fn invalid_ellipsoid() -> EllipsoidDefinition {
    EllipsoidDefinition::two_axis(
        named("invalid"),
        metres(6_378_137.0),
        metres(6_378_138.0),
        "Earth",
    )
}

// Upstream: test_operation.cpp operation.mercator_variant_A_to_variant_B
#[test]
fn mercator_a_becomes_b() {
    let conversion = mercator_a(0.0, 0.9);
    assert_eq!(
        conversion.to_method(MERCATOR_A, &wgs84()),
        Some(conversion.clone())
    );
    let other = conversion.to_method(MERCATOR_B, &wgs84()).unwrap();
    assert_near(
        &values(&other),
        &[
            (25.917_499_691_810_534, 1e-14),
            (1.0, 0.0),
            (3.0, 0.0),
            (4.0, 0.0),
        ],
    );
    assert!(!conversion.is_equivalent_to(&other, Strict));
    assert!(is_same(&conversion, &other, &wgs84()));
    assert!(is_same(&other, &conversion, &wgs84()));
}

// Upstream: test_operation.cpp operation.mercator_variant_A_to_variant_B_scale_1
// Upstream: test_operation.cpp operation.mercator_variant_A_to_variant_B_no_crs
// Upstream: test_operation.cpp operation.mercator_variant_A_to_variant_B_invalid_scale
// Upstream: test_operation.cpp operation.mercator_variant_A_to_variant_B_invalid_eccentricity
#[test]
fn mercator_a_needs_a_valid_scale_and_ellipsoid() {
    let other = mercator_a(0.0, 1.0).to_method(MERCATOR_B, &wgs84());
    assert_eq!(values(&other.unwrap())[0], 0.0);
    assert_eq!(mercator_a(0.0, 0.0).to_method(MERCATOR_B, &wgs84()), None);
    assert_eq!(mercator_a(0.0, 1.1).to_method(MERCATOR_B, &wgs84()), None);
    assert_eq!(mercator_a(1.0, 0.9).to_method(MERCATOR_B, &wgs84()), None);
    let invalid = invalid_ellipsoid();
    assert_eq!(mercator_a(0.0, 1.0).to_method(MERCATOR_B, &invalid), None);
    // Without an ellipsoid, the methods cannot be compared.
    assert!(!mercator_a(0.0, 1.0).is_equivalent_to(&mercator_b(0.0), Equivalent));
}

// Upstream: test_operation.cpp operation.mercator_variant_B_to_variant_A
// Upstream: test_operation.cpp operation.mercator_variant_B_to_variant_A_invalid_std1
// Upstream: test_operation.cpp operation.mercator_variant_B_to_variant_A_invalid_eccentricity
#[test]
fn mercator_b_becomes_a() {
    let other = mercator_b(25.917_499_691_810_534).to_method(MERCATOR_A, &wgs84());
    assert_near(
        &values(&other.unwrap()),
        &[(0.0, 0.0), (1.0, 0.0), (0.9, 1e-15), (3.0, 0.0), (4.0, 0.0)],
    );
    assert_eq!(mercator_b(100.0).to_method(MERCATOR_A, &wgs84()), None);
    let invalid = invalid_ellipsoid();
    assert_eq!(mercator_b(0.0).to_method(MERCATOR_A, &invalid), None);
}

/// Converts from two parallels to one and back, and compares all forms.
fn check_conic(conversion: &Conversion, one: &[(f64, f64)], two: &[(f64, f64)]) {
    let with_one = conversion.to_method(CONIC_1SP, &grs80()).unwrap();
    assert_near(&values(&with_one), one);
    let with_two = with_one.to_method(CONIC_2SP, &grs80()).unwrap();
    assert_near(&values(&with_two), two);
    for (a, b) in [
        (conversion, &with_one),
        (&with_one, conversion),
        (&with_two, &with_one),
        (&with_one, &with_two),
        (conversion, &with_two),
    ] {
        assert!(is_same(a, b, &grs80()));
        assert!(!a.is_equivalent_to(b, Strict) || values(a) == values(b));
    }
}

// Upstream: test_operation.cpp operation.lcc2sp_to_lcc1sp
#[test]
fn conic_with_two_parallels_becomes_one() {
    check_conic(
        &conic_2sp(46.5, 49.0, 44.0),
        &[
            (46.519_430_223_986_866, 1e-12),
            (3.0, 1e-15),
            (0.999_051_028_637_469_2, 1e-15),
            (700_000.0, 1e-15),
            (6_602_157.838_810_337, 1e-7),
        ],
        &[
            (46.5, 1e-15),
            (3.0, 1e-15),
            (49.0, 1e-15),
            (44.0, 1e-15),
            (700_000.0, 1e-15),
            (6_600_000.0, 1e-15),
        ],
    );
}

// Upstream: test_operation.cpp operation.lcc2sp_to_lcc1sp_phi0_eq_phi1_eq_phi2
#[test]
fn conic_with_equal_parallels_becomes_one() {
    check_conic(
        &conic_2sp(46.5, 46.5, 46.5),
        &[
            (46.5, 1e-15),
            (3.0, 1e-15),
            (1.0, 1e-15),
            (700_000.0, 1e-15),
            (6_600_000.0, 1e-15),
        ],
        &[
            (46.5, 1e-15),
            (3.0, 1e-15),
            (46.5, 1e-15),
            (46.5, 1e-15),
            (700_000.0, 1e-15),
            (6_600_000.0, 1e-15),
        ],
    );
}

// Upstream: test_operation.cpp operation.lcc2sp_to_lcc1sp_phi0_diff_phi1_and_phi1_eq_phi2
#[test]
fn conic_with_another_origin_becomes_one() {
    check_conic(
        &conic_2sp(46.123, 46.4567, 46.4567),
        &[
            (46.4567, 1e-14),
            (3.0, 1e-15),
            (1.0, 1e-15),
            (700_000.0, 1e-15),
            (6_637_093.292_952_879, 1e-8),
        ],
        &[
            (46.4567, 1e-14),
            (3.0, 1e-15),
            (46.4567, 1e-14),
            (46.4567, 1e-14),
            (700_000.0, 1e-15),
            (6_637_093.292_952_879, 1e-8),
        ],
    );
}

// Upstream: test_operation.cpp operation.lcc1sp_to_lcc2sp_invalid_eccentricity
// Upstream: test_operation.cpp operation.lcc1sp_to_lcc2sp_invalid_scale
// Upstream: test_operation.cpp operation.lcc1sp_to_lcc2sp_invalid_lat0
// Upstream: test_operation.cpp operation.lcc1sp_to_lcc2sp_null_lat0
// Upstream: test_operation.cpp operation.lcc2sp_to_lcc1sp_invalid_lat0
// Upstream: test_operation.cpp operation.lcc2sp_to_lcc1sp_invalid_lat1
// Upstream: test_operation.cpp operation.lcc2sp_to_lcc1sp_invalid_lat2
// Upstream: test_operation.cpp operation.lcc2sp_to_lcc1sp_invalid_lat1_opposite_lat2
// Upstream: test_operation.cpp operation.lcc2sp_to_lcc1sp_invalid_lat1_and_lat2_close_to_zero
// Upstream: test_operation.cpp operation.lcc2sp_to_lcc1sp_invalid_eccentricity
#[test]
fn conic_needs_valid_parameters() {
    let invalid = invalid_ellipsoid();
    assert_eq!(conic_1sp(40.0, 0.99).to_method(CONIC_2SP, &invalid), None);
    assert!(
        conic_1sp(40.0, 0.99)
            .to_method(CONIC_2SP, &wgs84())
            .is_some()
    );
    for (latitude, k) in [(40.0, 0.0), (100.0, 0.99), (0.0, 0.99)] {
        let conversion = conic_1sp(latitude, k);
        assert_eq!(conversion.to_method(CONIC_2SP, &wgs84()), None);
    }
    for (latitude, first, second) in [
        (100.0, 44.0, 49.0),
        (46.5, 100.0, 49.0),
        (46.5, 44.0, 100.0),
        (46.5, -49.0, 49.0),
        (46.5, 1e-16, 2e-16),
    ] {
        let conversion = conic_2sp(latitude, first, second);
        assert_eq!(conversion.to_method(CONIC_1SP, &wgs84()), None);
    }
    let conversion = conic_2sp(46.5, 44.0, 49.0);
    assert_eq!(conversion.to_method(CONIC_1SP, &invalid), None);
    assert_eq!(conversion.to_method(MERCATOR_A, &wgs84()), None);
}

// Upstream: test_operation.cpp operation.lcc2sp_isEquivalentTo_parallels_switched
#[test]
fn order_of_parallels_does_not_matter() {
    let conversion = conic_2sp(1.0, 3.0, 4.0);
    assert!(conversion.is_equivalent_to(&conic_2sp(1.0, 4.0, 3.0), Equivalent));
    assert!(!conversion.is_equivalent_to(&conic_2sp(1.0, 4.0, 3.0), Strict));
    assert!(!conversion.is_equivalent_to(&conic_2sp(1.0, 3.0, 3.0), Equivalent));
}

fn helmert(convention: HelmertConvention, parameters: &[f64; 7]) -> Transformation {
    Transformation::helmert(
        named(""),
        shared(GeodeticCrs::epsg_4269()),
        shared(GeodeticCrs::epsg_4326()),
        convention,
        parameters,
    )
    .unwrap()
}

// Upstream: test_operation.cpp operation.three_param_equivalent_to_seven_param
#[test]
fn translation_is_a_helmert_transformation_without_rotation() {
    use HelmertConvention::{CoordinateFrame, PositionVector, Translation};
    let parameters = [1.0, 2.0, 3.0, 0.0, 0.0, 0.0, 0.0];
    let translation = helmert(Translation, &parameters);
    for convention in [PositionVector, CoordinateFrame] {
        let full = helmert(convention, &parameters);
        assert!(translation.is_equivalent_to(&full, Equivalent));
        assert!(full.is_equivalent_to(&translation, Equivalent));
    }
    let rotated = helmert(PositionVector, &[1.0, 2.0, 3.0, 1.0, 0.0, 0.0, 0.0]);
    assert!(!translation.is_equivalent_to(&rotated, Equivalent));
}

// Upstream: test_operation.cpp operation.position_vector_equivalent_coordinate_frame
#[test]
fn rotation_conventions_differ_in_sign() {
    use HelmertConvention::{CoordinateFrame, PositionVector};
    let vector = helmert(PositionVector, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]);
    let frame = helmert(
        CoordinateFrame,
        &[1.0, 2.0, 3.0, -4.0 + 1e-11, -5.0, -6.0, 7.0],
    );
    assert!(vector.is_equivalent_to(&frame, Equivalent));
    assert!(frame.is_equivalent_to(&vector, Equivalent));
    let same_numbers = helmert(CoordinateFrame, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0]);
    assert!(!vector.is_equivalent_to(&same_numbers, Equivalent));
}

// Upstream: test_operation.cpp operation.transformation_createTOWGS84
#[test]
fn towgs84_needs_3_or_7_values_and_a_geodetic_crs() {
    let wgs84 = crs(GeodeticCrs::epsg_4326());
    let error = Transformation::from_towgs84(&wgs84, &[]).unwrap_err();
    assert_eq!(error.to_string(), "expected 7 parameter values, got 0");
    let error = Transformation::from_towgs84(&vertical().into(), &[0.0; 7]).unwrap_err();
    assert_eq!(error.to_string(), "a vertical CRS contains no geodetic CRS");
}

// Upstream: test_operation.cpp operation.utm_export
// Partial: the text formats
#[test]
fn utm_has_the_known_parameters() {
    let conversion = Conversion::utm(named(""), 1, false).unwrap();
    assert_eq!(conversion.properties().name(), "UTM zone 1S");
    assert_eq!(conversion.properties().epsg_code(), Some(16101));
    assert_eq!(conversion.method().epsg_code(), Some(9807));
    assert_eq!(
        values(&conversion),
        [0.0, -177.0, 0.9996, 500_000.0, 10_000_000.0]
    );
    let codes: Vec<_> = conversion
        .values()
        .iter()
        .map(|entry| entry.parameter.properties().epsg_code().unwrap())
        .collect();
    assert_eq!(codes, [8801, 8802, 8805, 8806, 8807]);
    assert_eq!(conversion.utm_zone(), Some((1, false)));
    assert_eq!(
        conversion.values()[2].value.as_measure().unwrap().unit(),
        &UnitOfMeasure::SCALE_UNITY
    );
}
