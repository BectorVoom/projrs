//! Round trips and parameter checks for projections.

#![allow(clippy::unwrap_used)]

use std::f64::consts::FRAC_PI_2;

use projrs_core::{Coord, Ellipsoid, Operation, TransformError};
use projrs_ops::OperationError;
use projrs_ops::projection::{
    LambertConformalConic, MapProjection, Mercator, MercatorScale, Projection, ProjectionFrame,
    TransverseMercator, TransverseMercatorAlgorithm,
};
use proptest::prelude::*;

fn ellipsoids() -> [Ellipsoid; 2] {
    [
        Ellipsoid::from_inverse_flattening(6_378_137.0, 298.257_223_563).unwrap(),
        Ellipsoid::sphere(6_371_000.0).unwrap(),
    ]
}

fn assert_round_trip(
    projection: impl Projection,
    ellipsoid: &Ellipsoid,
    point: (f64, f64),
) -> Result<(), TestCaseError> {
    let frame = ProjectionFrame {
        central_meridian: 0.3,
        false_easting: 500_000.0,
        false_northing: -1_000_000.0,
        ..ProjectionFrame::new(ellipsoid.semi_major())
    };
    let operation = MapProjection::new(projection, frame);
    let input = Coord::new(point.0 + 0.3, point.1, 12.0, 2020.0);
    let output = operation
        .inverse(operation.forward(input).unwrap())
        .unwrap();
    prop_assert!((output.x - input.x).abs() < 1e-11, "{output:?}");
    prop_assert!((output.y - input.y).abs() < 1e-11, "{output:?}");
    prop_assert_eq!((output.z, output.t), (input.z, input.t));
    Ok(())
}

proptest! {
    #[test]
    fn mercator_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        for ellipsoid in &ellipsoids() {
            let projection = Mercator::new(ellipsoid, MercatorScale::Factor(0.9)).unwrap();
            assert_round_trip(projection, ellipsoid, point)?;
        }
    }

    // The series loses accuracy far from the central meridian, as it does
    // upstream; the reference files cover that range.
    #[test]
    fn transverse_mercator_round_trips(point in (-0.7..0.7_f64, -1.5..1.5_f64)) {
        for ellipsoid in &ellipsoids() {
            let algorithm = TransverseMercatorAlgorithm::default();
            let projection = TransverseMercator::new(ellipsoid, 0.5, 0.9996, algorithm).unwrap();
            assert_round_trip(projection, ellipsoid, point)?;
        }
    }

    #[test]
    fn lambert_conformal_conic_round_trips(point in (-2.8..2.8_f64, -1.0..1.5_f64)) {
        for ellipsoid in &ellipsoids() {
            let projection =
                LambertConformalConic::with_two_parallels(ellipsoid, 0.8, 0.75, 0.85, 1.0).unwrap();
            assert_round_trip(projection, ellipsoid, point)?;
        }
    }
}

#[test]
fn invalid_parameters_are_rejected() {
    let ellipsoid = &ellipsoids()[0];
    let algorithm = TransverseMercatorAlgorithm::default();
    let errors = [
        Mercator::new(ellipsoid, MercatorScale::Factor(0.0)).err(),
        Mercator::new(ellipsoid, MercatorScale::TrueScaleLatitude(FRAC_PI_2)).err(),
        TransverseMercator::new(ellipsoid, 2.0, 1.0, algorithm).err(),
        TransverseMercator::new(ellipsoid, 0.0, f64::NAN, algorithm).err(),
        LambertConformalConic::with_one_parallel(ellipsoid, 0.0, 1.0).err(),
        LambertConformalConic::with_one_parallel(ellipsoid, FRAC_PI_2, 1.0).err(),
        LambertConformalConic::with_two_parallels(ellipsoid, 0.0, 0.5, -0.5, 1.0).err(),
    ];
    for error in errors {
        assert!(
            matches!(error, Some(OperationError::InvalidParameter { .. })),
            "{error:?}"
        );
    }
}

#[test]
fn points_outside_the_domain_are_rejected() {
    let ellipsoid = &ellipsoids()[0];
    let lcc = LambertConformalConic::with_one_parallel(ellipsoid, 0.8, 1.0).unwrap();
    let operation = MapProjection::new(lcc, ProjectionFrame::new(ellipsoid.semi_major()));
    let south_pole = Coord::from_xy(0.0, -FRAC_PI_2);
    assert_eq!(
        operation.forward(south_pole),
        Err(TransformError::OutsideDomain)
    );
    let invalid_latitude = Coord::from_xy(0.0, 2.0);
    assert_eq!(
        operation.forward(invalid_latitude),
        Err(TransformError::InvalidCoordinate)
    );
}
