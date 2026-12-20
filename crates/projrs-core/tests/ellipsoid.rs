//! Tests for `Ellipsoid`.

#![allow(clippy::unwrap_used)]

use projrs_core::{CoreError, Ellipsoid};

#[test]
fn constructors_agree() {
    let by_flattening = Ellipsoid::from_inverse_flattening(6_378_137.0, 298.257_223_563).unwrap();
    let by_axes = Ellipsoid::from_axes(6_378_137.0, 6_356_752.314_245_179).unwrap();
    let difference = by_flattening.eccentricity_squared() - by_axes.eccentricity_squared();
    assert!(difference.abs() < 1e-15);
    assert!((by_flattening.third_flattening() - 0.001_679_220_386_383_704_7).abs() < 1e-16);
}

#[test]
fn sphere_has_no_eccentricity() {
    let sphere = Ellipsoid::sphere(6_370_997.0).unwrap();
    assert!(sphere.is_sphere());
    assert_eq!(sphere.third_flattening(), 0.0);
}

#[test]
fn invalid_parameters_are_rejected() {
    for semi_major in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        assert!(matches!(
            Ellipsoid::sphere(semi_major),
            Err(CoreError::InvalidSemiMajorAxis { .. })
        ));
    }
    // Prolate, degenerate, and undefined shapes.
    for eccentricity_squared in [-0.1, 1.0, f64::NAN] {
        assert!(matches!(
            Ellipsoid::from_eccentricity_squared(1.0, eccentricity_squared),
            Err(CoreError::InvalidEccentricity { .. })
        ));
    }
}
