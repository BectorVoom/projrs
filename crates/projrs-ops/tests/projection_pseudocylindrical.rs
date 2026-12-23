//! Parameters and round trips for pseudocylindrical projections.

#![allow(clippy::unwrap_used)]

use projrs_core::{Coord, Ellipsoid, Operation, TransformError};
use projrs_ops::projection::{
    CentralConic, CentralCylindrical, Collignon, CompactMiller, CrasterParabolic, Eckert1, Eckert2,
    Eckert3, Eckert4, Eckert5, Fahey, FoucautSinusoidal, Gall, Hatano, Lagrange,
};
use projrs_ops::{Frame, OperationError, ProjOperation};
use proptest::prelude::*;

fn ellipsoids() -> [Ellipsoid; 2] {
    [
        Ellipsoid::from_inverse_flattening(6_378_137.0, 298.257_223_563).unwrap(),
        Ellipsoid::sphere(6_371_000.0).unwrap(),
    ]
}

fn radians(longitude: f64, latitude: f64) -> Coord {
    Coord::from_xy(longitude.to_radians(), latitude.to_radians())
}

fn check_forward(operation: &ProjOperation, lon: f64, lat: f64, x: f64, y: f64) {
    let result = operation.forward(radians(lon, lat)).unwrap();
    assert!(
        (result.x - x).abs() < 1e-3 && (result.y - y).abs() < 1e-3,
        "got ({}, {}), want ({x}, {y})",
        result.x,
        result.y
    );
}

fn assert_round_trip(
    projection: impl projrs_ops::projection::Projection + 'static,
    point: (f64, f64),
) -> Result<(), TestCaseError> {
    let ellipsoid = &ellipsoids()[0];
    let frame = Frame {
        central_meridian: 0.3,
        false_easting: 500_000.0,
        false_northing: -1_000_000.0,
        ..Frame::new(*ellipsoid)
    };
    let operation = ProjOperation::from_projection(projection, frame);
    let input = Coord::new(point.0 + 0.3, point.1, 12.0, 2020.0);
    let output = operation
        .inverse(operation.forward(input).unwrap())
        .unwrap();
    prop_assert!((output.x - input.x).abs() < 1e-11, "{output:?}");
    prop_assert!((output.y - input.y).abs() < 1e-11, "{output:?}");
    prop_assert_eq!((output.z, output.t), (input.z, input.t));
    Ok(())
}

#[test]
fn one_way_projections_have_no_inverse() {
    for definition in [
        "+proj=august +a=6400000",
        "+proj=boggs +a=6400000",
        "+proj=denoy +a=6400000",
        "+proj=gins8 +a=6400000",
        "+proj=larr +a=6400000",
    ] {
        let operation = ProjOperation::new(definition).unwrap();
        assert!(!operation.has_inverse(), "{definition}");
        assert_eq!(
            operation.inverse(Coord::from_xy(0.0, 0.0)),
            Err(TransformError::NoInverse),
            "{definition}"
        );
    }
}

#[test]
fn august_and_boggs_match_upstream() {
    let august = ProjOperation::new("+proj=august +a=6400000").unwrap();
    check_forward(&august, 2.0, 1.0, 223404.978180972, 111722.340289763);
    let boggs = ProjOperation::new("+proj=boggs +a=6400000").unwrap();
    check_forward(&boggs, 2.0, 1.0, 211949.700808182, 117720.998305411);
}

#[test]
fn eckert_three_to_five_match_upstream() {
    let eckert3 = ProjOperation::new("+proj=eck3 +a=6400000").unwrap();
    check_forward(&eckert3, 2.0, 1.0, 188652.015721538, 94328.919337031);
    let eckert4 = ProjOperation::new("+proj=eck4 +a=6400000").unwrap();
    check_forward(&eckert4, 2.0, 1.0, 188646.389356416, 132268.540174065);
    let eckert5 = ProjOperation::new("+proj=eck5 +a=6400000").unwrap();
    check_forward(&eckert5, 2.0, 1.0, 197031.392134061, 98523.198847227);
}

#[test]
fn eckert_four_over_keeps_longitude() {
    let input = Coord::from_xy(200.0_f64.to_radians(), 0.0);
    let normal = ProjOperation::new("+proj=eck4 +a=6400000").unwrap();
    assert!(normal.forward(input).unwrap().x < 0.0);
    let over = ProjOperation::new("+proj=eck4 +a=6400000 +over").unwrap();
    let projected = over.forward(input).unwrap();
    let back = over.inverse(projected).unwrap();
    assert!((back.x - input.x).abs() < 1e-12, "{back:?}");
    let without_over = ProjOperation::new("+proj=eck4 +a=6400000").unwrap();
    assert_eq!(
        without_over.inverse(projected),
        Err(TransformError::OutsideDomain)
    );
}

#[test]
fn fahey_and_foucaut_sinusoidal_match_upstream() {
    let fahey = ProjOperation::new("+proj=fahey +a=6400000").unwrap();
    check_forward(&fahey, 2.0, 1.0, 182993.344649124, 101603.193569884);
    let fouc_s = ProjOperation::new("+proj=fouc_s +a=6400000").unwrap();
    check_forward(&fouc_s, 2.0, 1.0, 223402.144255274, 111695.401198614);
}

#[test]
fn foucaut_sinusoidal_rejects_n_outside_unit_range() {
    for definition in [
        "+proj=fouc_s +a=6400000 +n=-0.1",
        "+proj=fouc_s +a=6400000 +n=1.1",
    ] {
        let error = ProjOperation::new(definition).unwrap_err();
        assert!(
            matches!(
                error,
                OperationError::InvalidParameter { parameter: "n", .. }
            ),
            "{definition}: {error:?}"
        );
        assert_eq!(error.upstream_code(), 1027);
    }
    assert!(ProjOperation::new("+proj=fouc_s +a=6400000 +n=1").is_ok());
}

#[test]
fn gall_ginsburg_hatano_lagrange_and_larrivee_match_upstream() {
    let gall = ProjOperation::new("+proj=gall +a=6400000").unwrap();
    check_forward(&gall, 2.0, 1.0, 157969.171134520, 95345.249178386);
    let gins8 = ProjOperation::new("+proj=gins8 +a=6400000").unwrap();
    check_forward(&gins8, 2.0, 1.0, 194350.250939590, 111703.907635335);
    let hatano = ProjOperation::new("+proj=hatano +a=6400000").unwrap();
    check_forward(&hatano, 2.0, 1.0, 189878.878946528, 131409.802440626);
    let lagrng = ProjOperation::new("+proj=lagrng +a=6400000 +W=2 +lat_1=0.5").unwrap();
    check_forward(&lagrng, 2.0, 1.0, 111703.375917226, 27929.831908033);
    let larr = ProjOperation::new("+proj=larr +a=6400000").unwrap();
    check_forward(&larr, 2.0, 1.0, 223393.637624201, 111707.215961256);
}

#[test]
fn lagrange_rejects_invalid_parameters() {
    for (definition, parameter) in [
        ("+proj=lagrng +R=1 +W=-1", "W"),
        ("+proj=lagrng +R=1 +W=0", "W"),
        ("+proj=lagrng +R=1 +lat_1=90.00001", "lat_1"),
    ] {
        let error = ProjOperation::new(definition).unwrap_err();
        assert!(
            matches!(
                error,
                OperationError::InvalidParameter {
                    parameter: actual,
                    ..
                } if actual == parameter
            ),
            "{definition}: {error:?}"
        );
        assert_eq!(error.upstream_code(), 1027);
    }
    assert!(ProjOperation::new("+proj=lagrng +R=1 +W=0.5").is_ok());
    assert!(ProjOperation::new("+proj=lagrng +R=1").is_ok());
}

#[test]
fn central_cylindrical_matches_upstream() {
    let operation = ProjOperation::new("+proj=cc +a=6400000").unwrap();
    check_forward(&operation, 2.0, 1.0, 223402.144255274, 111712.415540593);
    let inverse = operation
        .inverse(Coord::from_xy(223402.144255274, 111712.415540593))
        .unwrap();
    assert!((inverse.x.to_degrees() - 2.0).abs() < 1e-9);
    assert!((inverse.y.to_degrees() - 1.0).abs() < 1e-9);
    assert_eq!(
        operation.forward(radians(0.0, 90.0)),
        Err(TransformError::OutsideDomain)
    );
}

#[test]
fn compact_miller_matches_upstream() {
    let operation = ProjOperation::new("+proj=comill +a=6400000").unwrap();
    check_forward(&operation, 2.0, 1.0, 223402.144255274, 110611.859089459);
    assert!(operation.has_inverse());
}

#[test]
fn craster_parabolic_matches_upstream() {
    let operation = ProjOperation::new("+proj=crast +a=6400000").unwrap();
    check_forward(&operation, 2.0, 1.0, 218280.142056781, 114306.045604280);
    assert!(operation.has_inverse());
}

#[test]
fn denoyer_matches_upstream() {
    let operation = ProjOperation::new("+proj=denoy +a=6400000").unwrap();
    check_forward(&operation, 2.0, 1.0, 223377.422876954, 111701.072127637);
}

#[test]
fn eckert_one_and_two_match_upstream() {
    let eckert1_operation = ProjOperation::new("+proj=eck1 +a=6400000").unwrap();
    check_forward(
        &eckert1_operation,
        2.0,
        1.0,
        204680.888202951,
        102912.178426065,
    );
    let eckert2_operation = ProjOperation::new("+proj=eck2 +a=6400000").unwrap();
    check_forward(
        &eckert2_operation,
        2.0,
        1.0,
        204472.870907960,
        121633.734975242,
    );
}

#[test]
fn collignon_matches_upstream() {
    let operation = ProjOperation::new("+proj=collg +a=6400000").unwrap();
    check_forward(&operation, 2.0, 1.0, 249872.921577930, 99423.174788460);
    assert!(operation.has_inverse());
}

#[test]
fn central_conic_rejects_zero_latitude() {
    for definition in ["+proj=ccon +a=6400000", "+proj=ccon +a=6400000 +lat_1=0"] {
        let error = ProjOperation::new(definition).unwrap_err();
        assert!(
            matches!(
                error,
                OperationError::InvalidParameter {
                    parameter: "lat_1",
                    ..
                }
            ),
            "{definition}: {error:?}"
        );
        assert_eq!(error.upstream_code(), 1027);
        assert!(ProjOperation::new("+proj=ccon +a=6400000 +lat_1=52").is_ok());
    }
}

proptest! {
    #[test]
    fn central_cylindrical_round_trips(point in (-2.8..2.8_f64, -1.4..1.4_f64)) {
        assert_round_trip(CentralCylindrical, point)?;
    }

    #[test]
    fn collignon_round_trips(point in (-2.8..2.8_f64, -1.4..1.4_f64)) {
        assert_round_trip(Collignon, point)?;
    }

    #[test]
    fn central_conic_round_trips(point in (-2.0..2.0_f64, -0.5..0.9_f64)) {
        assert_round_trip(CentralConic::new(0.2).unwrap(), point)?;
    }

    #[test]
    fn compact_miller_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        assert_round_trip(CompactMiller, point)?;
    }

    #[test]
    fn craster_parabolic_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        assert_round_trip(CrasterParabolic, point)?;
    }

    #[test]
    fn eckert_one_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        assert_round_trip(Eckert1, point)?;
    }

    #[test]
    fn eckert_two_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        assert_round_trip(Eckert2, point)?;
    }

    #[test]
    fn eckert_three_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        assert_round_trip(Eckert3::eck3(), point)?;
        assert_round_trip(Eckert3::kavrayskiy7(), point)?;
        assert_round_trip(Eckert3::wagner6(), point)?;
        assert_round_trip(Eckert3::putnins_p1(), point)?;
    }

    #[test]
    fn eckert_four_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        assert_round_trip(Eckert4::new(false), point)?;
    }

    #[test]
    fn eckert_five_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        assert_round_trip(Eckert5, point)?;
    }

    #[test]
    fn fahey_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        assert_round_trip(Fahey, point)?;
    }

    #[test]
    fn foucaut_sinusoidal_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        assert_round_trip(FoucautSinusoidal::new(0.5).unwrap(), point)?;
    }

    #[test]
    fn gall_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        assert_round_trip(Gall, point)?;
    }

    #[test]
    fn hatano_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        assert_round_trip(Hatano, point)?;
    }

    #[test]
    fn lagrange_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        assert_round_trip(Lagrange::new(2.0, 0.5_f64.to_radians()).unwrap(), point)?;
    }
}
