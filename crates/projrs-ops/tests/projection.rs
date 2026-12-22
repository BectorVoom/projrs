//! Round trips and parameter checks for projections.

#![allow(clippy::unwrap_used)]

use std::f64::consts::{FRAC_PI_2, PI};

use projrs_core::{Coord, Ellipsoid, Operation, TransformError};
use projrs_ops::projection::{
    AlbersEqualArea, AzimuthalEquidistant, Cassini, ColombiaUrban, EqualEarth,
    EquidistantCylindrical, LambertAzimuthalEqualArea, LambertConformalConic, Mercator,
    MercatorScale, ObliqueMercator, ObliqueStereographicAlternative, Projection, Stereographic,
    SwissObliqueMercator, TransverseMercator, TransverseMercatorAlgorithm,
};
use projrs_ops::{Frame, OperationError, ProjOperation};
use proptest::prelude::*;

fn ellipsoids() -> [Ellipsoid; 2] {
    [
        Ellipsoid::from_inverse_flattening(6_378_137.0, 298.257_223_563).unwrap(),
        Ellipsoid::sphere(6_371_000.0).unwrap(),
    ]
}

fn assert_round_trip(
    projection: impl Projection + 'static,
    ellipsoid: &Ellipsoid,
    point: (f64, f64),
) -> Result<(), TestCaseError> {
    assert_round_trip_with_tolerance(projection, ellipsoid, point, 1e-11)
}

fn assert_round_trip_with_tolerance(
    projection: impl Projection + 'static,
    ellipsoid: &Ellipsoid,
    point: (f64, f64),
    tolerance: f64,
) -> Result<(), TestCaseError> {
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
    prop_assert!((output.x - input.x).abs() < tolerance, "{output:?}");
    prop_assert!((output.y - input.y).abs() < tolerance, "{output:?}");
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

    #[test]
    fn albers_equal_area_round_trips(point in (-2.0..2.0_f64, -1.0..1.3_f64)) {
        for ellipsoid in &ellipsoids() {
            let projection = AlbersEqualArea::new(ellipsoid, 0.0, 0.0, 0.5).unwrap();
            assert_round_trip(projection, ellipsoid, point)?;
        }
    }

    #[test]
    fn lambert_equal_area_conic_round_trips(point in (-2.0..2.0_f64, -1.0..1.3_f64)) {
        for ellipsoid in &ellipsoids() {
            let projection = AlbersEqualArea::from_pole(ellipsoid, 0.0, false, 0.5).unwrap();
            assert_round_trip(projection, ellipsoid, point)?;
        }
    }

    #[test]
    fn azimuthal_equidistant_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        for ellipsoid in &ellipsoids() {
            let projection = AzimuthalEquidistant::new(ellipsoid, 0.2, false);
            assert_round_trip(projection, ellipsoid, point)?;
        }
    }

    #[test]
    fn azimuthal_equidistant_polar_round_trips(point in (-2.8..2.8_f64, 0.2..1.5_f64)) {
        for ellipsoid in &ellipsoids() {
            let projection = AzimuthalEquidistant::new(ellipsoid, FRAC_PI_2, false);
            assert_round_trip(projection, ellipsoid, point)?;
        }
    }

    // The ellipsoidal inverse refines a series with a capped Newton walk,
    // so it only converges near the center, upstream included; the
    // reference driver confirms this box round-trips.
    #[test]
    fn cassini_round_trips(point in (-0.6..0.6_f64, -0.6..0.6_f64)) {
        for ellipsoid in &ellipsoids() {
            let projection = Cassini::new(ellipsoid, 0.1, false);
            assert_round_trip(projection, ellipsoid, point)?;
        }
    }

    // Upstream's inverse is a one-shot approximation without iteration, so
    // its error grows with distance from the origin; the reference build
    // shows up to about 1.3e-8 radians on this range.
    #[test]
    fn colombia_urban_round_trips(point in (-0.05..0.05_f64, -0.1..0.3_f64)) {
        for ellipsoid in &ellipsoids() {
            let projection = ColombiaUrban::new(ellipsoid, 0.1, 1000.0);
            assert_round_trip_with_tolerance(projection, ellipsoid, point, 5e-8)?;
        }
    }

    #[test]
    fn equidistant_cylindrical_round_trips(point in (-2.8..2.8_f64, -1.57..1.57_f64)) {
        for ellipsoid in &ellipsoids() {
            let projection = EquidistantCylindrical::new(ellipsoid, 0.0, 0.3).unwrap();
            assert_round_trip(projection, ellipsoid, point)?;
        }
    }

    #[test]
    fn equal_earth_round_trips(point in (-2.8..2.8_f64, -1.4..1.4_f64)) {
        for ellipsoid in &ellipsoids() {
            let projection = EqualEarth::new(ellipsoid);
            assert_round_trip(projection, ellipsoid, point)?;
        }
    }

    #[test]
    fn lambert_azimuthal_equal_area_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        for ellipsoid in &ellipsoids() {
            let projection = LambertAzimuthalEqualArea::new(ellipsoid, 0.2).unwrap();
            assert_round_trip(projection, ellipsoid, point)?;
        }
    }

    #[test]
    fn oblique_mercator_round_trips(point in (-1.0..1.0_f64, -1.0..1.0_f64)) {
        for ellipsoid in &ellipsoids() {
            let (projection, _) =
                ObliqueMercator::from_azimuth(ellipsoid, 0.2, 1.0, Some(0.5), None, 0.0, false, false)
                    .unwrap();
            assert_round_trip(projection, ellipsoid, point)?;
        }
    }

    // The inverse uses `asin` for the rotated longitude, so points whose
    // rotated longitude leaves the principal branch do not round-trip,
    // upstream included; the reference driver confirms this range does.
    #[test]
    fn swiss_oblique_mercator_round_trips(point in (-0.7..0.7_f64, -0.6..1.3_f64)) {
        for ellipsoid in &ellipsoids() {
            let projection = SwissObliqueMercator::new(ellipsoid, 0.8, 1.0);
            assert_round_trip(projection, ellipsoid, point)?;
        }
    }

    #[test]
    fn stereographic_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        for ellipsoid in &ellipsoids() {
            let projection = Stereographic::new(ellipsoid, 0.0, 1.0, FRAC_PI_2);
            assert_round_trip(projection, ellipsoid, point)?;
        }
    }

    #[test]
    fn oblique_stereographic_alternative_round_trips(point in (-2.8..2.8_f64, -1.5..1.5_f64)) {
        for ellipsoid in &ellipsoids() {
            let projection = ObliqueStereographicAlternative::new(ellipsoid, 0.0, 1.0).unwrap();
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
    let operation = ProjOperation::from_projection(lcc, Frame::new(*ellipsoid));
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

/// A PROJ operation from its definition.
fn from_definition(definition: &str) -> ProjOperation {
    ProjOperation::new(definition).unwrap()
}

/// A geographic point, in radians.
fn radians(longitude: f64, latitude: f64) -> Coord {
    Coord::from_xy(longitude.to_radians(), latitude.to_radians())
}

/// Checks a forward result in metres against upstream's expected value.
fn check_forward(operation: &ProjOperation, lon: f64, lat: f64, x: f64, y: f64, tolerance: f64) {
    let result = operation.forward(radians(lon, lat)).unwrap();
    assert!(
        (result.x - x).abs() < tolerance && (result.y - y).abs() < tolerance,
        "got ({}, {}), want ({x}, {y})",
        result.x,
        result.y
    );
}

/// Checks an inverse result in degrees against upstream's expected value.
fn check_inverse(operation: &ProjOperation, x: f64, y: f64, lon: f64, lat: f64, tolerance: f64) {
    let result = operation.inverse(Coord::from_xy(x, y)).unwrap();
    assert!(
        (result.x.to_degrees() - lon).abs() < tolerance
            && (result.y.to_degrees() - lat).abs() < tolerance,
        "got ({}, {}), want ({lon}, {lat})",
        result.x.to_degrees(),
        result.y.to_degrees()
    );
}

/// Checks that a forward fails with upstream's error.
fn check_forward_fails(operation: &ProjOperation, lon: f64, lat: f64, error: TransformError) {
    assert_eq!(operation.forward(radians(lon, lat)), Err(error));
}

#[test]
fn albers_equal_area_matches_upstream() {
    // Values from PROJ/test/gie/builtins.gie.
    let operation = from_definition("+proj=aea +ellps=GRS80 +lat_1=0 +lat_2=2");
    check_forward(
        &operation,
        2.0,
        1.0,
        222571.608757106,
        110653.326743030,
        1e-4,
    );
    check_forward(
        &operation,
        2.0,
        -1.0,
        222706.306508391,
        -110484.267144400,
        1e-4,
    );
    check_inverse(&operation, 200.0, 100.0, 0.001796631, 0.000904369, 1e-9);
    let sphere = from_definition("+proj=aea +R=6400000 +lat_1=0 +lat_2=2");
    check_forward(&sphere, 2.0, 1.0, 223334.085170885, 111780.431884472, 1e-4);
    for definition in [
        "+proj=aea +ellps=GRS80 +lat_1=900",
        "+proj=aea +ellps=GRS80 +lat_2=900",
        "+proj=aea +R=6400000 +lat_1=1 +lat_2=-1",
        "+proj=aea +a=9999999 +b=.9 +lat_2=1",
    ] {
        let error = ProjOperation::new(definition).unwrap_err();
        assert!(
            matches!(error, OperationError::InvalidParameter { .. }),
            "{definition}: {error:?}"
        );
        assert_eq!(error.upstream_code(), 1027);
    }
}

#[test]
fn lambert_equal_area_conic_matches_upstream() {
    let operation = from_definition("+proj=leac +ellps=GRS80 +lat_1=0 +lat_2=2");
    check_forward(
        &operation,
        2.0,
        1.0,
        220685.140542979,
        112983.500889396,
        1e-4,
    );
    check_forward(
        &operation,
        2.0,
        -1.0,
        224553.312279826,
        -108128.636744873,
        1e-4,
    );
    check_inverse(&operation, 200.0, 100.0, 0.001796645, 0.000904352, 1e-9);
    let sphere = from_definition("+proj=leac +R=6400000 +lat_1=0 +lat_2=2");
    check_forward(&sphere, 2.0, 1.0, 221432.868592852, 114119.454526532, 1e-4);
}

#[test]
// Snyder's tables round to five decimals; keep those entries verbatim.
#[allow(clippy::approx_constant)]
fn azimuthal_equidistant_matches_upstream() {
    // Spherical values from Snyder, table 30.
    let sphere = from_definition("+proj=aeqd +R=1 +lat_0=0");
    check_forward(&sphere, 90.0, 0.0, 1.57080, 0.0, 1e-5);
    check_forward(&sphere, 40.0, 30.0, 0.62896, 0.56493, 1e-5);
    check_forward_fails(&sphere, 180.0, 0.0, TransformError::OutsideDomain);
    // Ellipsoidal values from Snyder, table 30.
    let operation = from_definition("+proj=aeqd +ellps=GRS80 +lat_0=0");
    check_forward(&operation, 0.0, 90.0, 0.0, 10001965.7292, 1e-4);
    check_forward(
        &operation,
        45.0,
        45.0,
        3_860_398.378_3,
        5_430_089.049_0,
        1e-4,
    );
    // Polar values from Snyder, table 31.
    let north = from_definition("+proj=aeqd +ellps=intl +lat_0=90");
    check_forward(&north, 0.0, 85.0, 0.0, -558_485.4, 0.1);
    check_forward(&north, 0.0, 70.0, 0.0, -2_233_100.9, 0.1);
    let south = from_definition("+proj=aeqd +ellps=intl +lat_0=-90");
    check_forward(&south, 0.0, -85.0, 0.0, 558_485.4, 0.1);
    // Oblique values with false easting and northing.
    let oblique = from_definition(
        "+proj=aeqd +ellps=clrk66 +lat_0=9.546708325068591 +lon_0=138.1687444500492 +x_0=40000.00 +y_0=60000.00",
    );
    check_forward(
        &oblique,
        138.19303001104092,
        9.596525859439623,
        42665.90,
        65509.82,
        1e-2,
    );
    // Upstream checks this direction with a 1 cm tolerance; the accepted
    // values keep two decimals, so the inverse cannot recover the input
    // to better than a few millimetres (about 1e-7 degrees).
    check_inverse(
        &oblique,
        42665.90,
        65509.82,
        138.19303001104092,
        9.596525859439623,
        1e-7,
    );
    // Guam values from the EPSG guidance note.
    let guam = from_definition(
        "+proj=aeqd +guam +ellps=clrk66 +x_0=50000.00 +y_0=50000.00 +lon_0=144.74875069444445 +lat_0=13.47246633333333",
    );
    check_forward(
        &guam,
        144.635_331_291_666_66,
        13.33903846111111,
        37712.48,
        35242.00,
        1e-2,
    );
    check_inverse(
        &guam,
        37712.48,
        35242.00,
        144.635_331_291_666_66,
        13.33903846111111,
        1e-7,
    );
    // Polar aspects on the sphere.
    let polar = from_definition("+proj=aeqd +R=1 +lat_0=90");
    check_forward(&polar, 90.0, 0.0, 1.5708, 0.0, 1e-4);
    check_forward_fails(&polar, 0.0, -90.0, TransformError::OutsideDomain);
    let south_polar = from_definition("+proj=aeqd +R=1 +lat_0=-90");
    check_forward(&south_polar, 90.0, 0.0, 1.5708, 0.0, 1e-4);
    check_forward_fails(&south_polar, 0.0, 90.0, TransformError::OutsideDomain);
}

#[test]
fn cassini_matches_upstream() {
    let operation = from_definition("+proj=cass +ellps=GRS80");
    check_forward(
        &operation,
        2.0,
        1.0,
        222605.285776991,
        110642.229253999,
        1e-4,
    );
    check_inverse(&operation, 200.0, 100.0, 0.001796631, 0.000904369, 1e-9);
    let sphere = from_definition("+proj=cass +R=6400000");
    check_forward(&sphere, 2.0, 1.0, 223368.105203484, 111769.145040586, 1e-4);
    // Hyperbolic values from the EPSG guidance note.
    let hyperbolic = from_definition(
        "+proj=cass +hyperbolic +a=6378306.376305601 +rf=293.466307 +lat_0=-16.25 +lon_0=179.33333333333333 +x_0=251727.9155424 +y_0=334519.953768 +to_meter=20.1168",
    );
    check_forward(
        &hyperbolic,
        179.99433652777776,
        -16.841456527777776,
        16015.28901692,
        13369.66005367,
        1e-4,
    );
    // Scenario of https://github.com/OSGeo/PROJ/issues/4385.
    let airy = from_definition(
        "+proj=cass +lat_0=50.6177 +lon_0=-1.19725 +x_0=500000 +y_0=100000 +ellps=airy +units=m",
    );
    check_inverse(
        &airy,
        300000.0,
        100000.0,
        -4.022094267169,
        50.583438725252,
        1e-9,
    );
}

#[test]
fn colombia_urban_matches_upstream() {
    // Values from IOGP Publication 373-7-2.
    let operation = from_definition(
        "+proj=col_urban +lat_0=4.68048611111111 +lon_0=-74.1465916666667 +x_0=92334.879 +y_0=109320.965 +h_0=2550 +ellps=GRS80",
    );
    check_forward(&operation, -74.25, 4.8, 80859.033, 122543.174, 1e-3);
}

#[test]
fn equidistant_cylindrical_matches_upstream() {
    let sphere = from_definition("+proj=eqc +a=6400000");
    check_forward(&sphere, 2.0, 1.0, 223402.144255274, 111701.072127637, 1e-4);
    check_inverse(&sphere, 200.0, 100.0, 0.001790493, 0.000895247, 1e-9);
    // Ellipsoidal values from IOGP Guidance Note 7-2.
    let operation = from_definition("+proj=eqc +ellps=WGS84 +lat_ts=0");
    check_forward(&operation, 10.0, 55.0, 1113194.91, 6097230.31, 1e-2);
    // Upstream checks this direction with a 0.01 m tolerance; the accepted
    // easting keeps two decimals, worth about 2e-8 degrees of longitude.
    check_inverse(&operation, 1113194.91, 6097230.31, 10.0, 55.0, 1e-7);
    check_forward(
        &operation,
        -143.9999611505,
        71.9993230521,
        -16030002.350,
        7992053.817,
        0.1,
    );
    let parallel = from_definition("+proj=eqc +ellps=WGS84 +lat_ts=45");
    check_forward(&parallel, 2.0, 49.0, 157693.670, 5429627.632, 1e-2);
    let origin = from_definition("+proj=eqc +ellps=WGS84 +lat_ts=30 +lat_0=45");
    check_forward(&origin, 0.0, 60.0, 0.0, 1669128.442, 1e-2);
    check_forward(&origin, 0.0, 30.0, 0.0, -1664830.980, 1e-2);
    let error = ProjOperation::new("+proj=eqc +a=6400000 +lat_ts=91").unwrap_err();
    assert!(
        matches!(error, OperationError::InvalidParameter { .. }),
        "{error:?}"
    );
}

#[test]
fn equal_earth_matches_upstream() {
    // Values from PROJ/test/gie/more_builtins.gie.
    let operation = from_definition("+proj=eqearth +ellps=WGS84");
    check_forward(&operation, 180.0, 45.0, 14792474.75, 5466867.76, 1e-2);
    check_forward(&operation, 0.0, 90.0, 0.0, 8392927.6, 1e-2);
    check_forward(&operation, 180.0, 0.0, 17243959.06, 0.0, 1e-2);
    check_forward(&operation, -70.0, -31.2, -6241081.64, -3907019.16, 1e-2);
    // Upstream checks this direction with a 1 cm tolerance; the accepted
    // values keep two decimals, worth a few millimetres.
    check_inverse(&operation, -6241081.64, -3907019.16, -70.0, -31.2, 1e-7);
    let sphere = from_definition("+proj=eqearth +R=6378137");
    check_forward(&sphere, 180.0, 45.0, 14795421.79, 5486671.72, 1e-2);
    let unit = from_definition("+proj=eqearth +R=1");
    check_inverse(&unit, 0.0, -1.4, 0.0, -90.0, 1e-3);
}

#[test]
fn lambert_azimuthal_equal_area_matches_upstream() {
    let operation = from_definition("+proj=laea +ellps=GRS80");
    check_forward(
        &operation,
        2.0,
        1.0,
        222602.471450095,
        110589.827224410,
        1e-4,
    );
    check_forward(&operation, 150.0, 50.0, 4372597.1888, 10352365.4614, 1e-4);
    check_forward_fails(&operation, 180.0, 0.0, TransformError::OutsideDomain);
    check_inverse(&operation, 200.0, 100.0, 0.001796631, 0.000904369, 1e-9);
    let sphere = from_definition("+proj=laea +R=6400000");
    check_forward(&sphere, 2.0, 1.0, 223365.281370125, 111716.668072916, 1e-4);
    check_forward_fails(&sphere, 180.0, 0.0, TransformError::OutsideDomain);
    // Oblique values on the sphere and the ellipsoid.
    let oblique = from_definition("+proj=laea +R=1 +lat_0=45");
    check_forward(&oblique, 45.0, 45.0, 0.5194, 0.1521, 1e-4);
    let oblique_ellipsoid = from_definition("+proj=laea +ellps=GRS80 +lat_0=45");
    check_forward(
        &oblique_ellipsoid,
        45.0,
        45.0,
        3318800.8682,
        968788.2336,
        1e-4,
    );
    check_forward(&oblique_ellipsoid, 0.0, 90.0, 0.0, 4886594.2207, 5e-2);
    // Polar values on the sphere and the ellipsoid.
    let south = from_definition("+proj=laea +R=1 +lat_0=-90");
    check_forward(&south, 0.0, -90.0, 0.0, 0.0, 1e-12);
    let north = from_definition("+proj=laea +ellps=GRS80 +lat_0=90");
    check_forward(&north, 0.0, 90.0, 0.0, 0.0, 1e-9);
}

#[test]
fn oblique_mercator_matches_upstream() {
    // Values from PROJ/test/gie/builtins.gie.
    let operation = from_definition("+proj=omerc +ellps=GRS80 +lat_1=0.5 +lat_2=2");
    check_forward(
        &operation,
        2.0,
        1.0,
        222650.796885261,
        110642.229314984,
        1e-4,
    );
    check_inverse(&operation, 200.0, 100.0, 0.001796631, 0.000904369, 1e-9);
    let plain = from_definition("+proj=omerc +ellps=GRS80 +lat_1=0.5 +lat_2=2 +no_rot");
    check_forward(&plain, 2.0, 1.0, 110642.229314984, 222650.796885261, 1e-4);
    let azimuth = from_definition("+proj=omerc +a=6400000 +lat_0=45 +alpha=35.264383770917604");
    check_forward(
        &azimuth,
        2.0,
        1.0,
        -3569.825230822232,
        -5_093_592.310_871_85,
        1e-3,
    );
    for definition in [
        "+proj=omerc +R=1 +alpha=0 +lat_0=90",
        "+proj=omerc +lat_1=91",
        "+proj=omerc +lat_2=91",
    ] {
        let error = ProjOperation::new(definition).unwrap_err();
        assert!(
            matches!(error, OperationError::InvalidParameter { .. }),
            "{definition}: {error:?}"
        );
        assert_eq!(error.upstream_code(), 1027);
    }
}

#[test]
fn swiss_oblique_mercator_matches_upstream() {
    let operation = from_definition("+proj=somerc +ellps=GRS80");
    check_forward(
        &operation,
        2.0,
        1.0,
        222638.981586547,
        110579.965218249,
        1e-4,
    );
    check_inverse(&operation, 200.0, 100.0, 0.001796631, 0.000904369, 1e-9);
    let sphere = from_definition("+proj=somerc +R=6400000");
    check_forward(&sphere, 2.0, 1.0, 223402.144255274, 111706.743574944, 1e-4);
}

#[test]
fn stereographic_matches_upstream() {
    let operation = from_definition("+proj=stere +ellps=GRS80");
    check_forward(
        &operation,
        2.0,
        1.0,
        222644.854550117,
        110610.883474174,
        1e-4,
    );
    check_inverse(&operation, 200.0, 100.0, 0.001796631, 0.000904369, 1e-9);
    let sphere = from_definition("+proj=stere +R=6400000");
    check_forward(&sphere, 2.0, 1.0, 223407.810259507, 111737.938996443, 1e-4);
    // Polar stereographic variants A and B, on both shapes.
    let north = from_definition("+proj=stere +ellps=GRS80 +lat_0=90 +lat_ts=70");
    check_forward(&north, 20.0, 70.0, 748315.3282, -2055979.4669, 1e-4);
    let south = from_definition("+proj=stere +ellps=GRS80 +lat_0=-90 +lat_ts=-70");
    check_forward(&south, 20.0, -70.0, 748315.3282, 2055979.4669, 1e-4);
    let south_scale = from_definition("+proj=stere +ellps=GRS80 +lat_0=-90 +k_0=0.97");
    check_forward(&south_scale, 20.0, -70.0, 748424.7446, 2056280.0858, 1e-4);
    let south_sphere = from_definition("+proj=stere +R=6378137 +lat_0=-90 +lat_ts=-70");
    check_forward(&south_sphere, 20.0, -70.0, 746100.2968, 2049893.7182, 1e-4);
    let south_scale_sphere =
        from_definition("+proj=stere +R=6378137 +lat_0=-90 +k_0=0.9698463103929542");
    check_forward(
        &south_scale_sphere,
        20.0,
        -70.0,
        746100.2968,
        2049893.7182,
        1e-4,
    );
}

#[test]
fn universal_polar_stereographic_matches_upstream() {
    let operation = from_definition("+proj=ups +ellps=GRS80");
    check_forward(
        &operation,
        2.0,
        1.0,
        2433455.563438467,
        -10412543.301512826,
        1e-4,
    );
    check_forward(
        &operation,
        -2.0,
        -1.0,
        1551250.881431801,
        -10850493.419804076,
        1e-4,
    );
    check_inverse(&operation, 200.0, 100.0, -44.998567498, 64.918236287, 1e-9);
    // Upstream reports `PROJ_ERR_INVALID_OP_ILLEGAL_ARG_VALUE` here.
    let error = ProjOperation::new("+proj=ups +a=6400000").unwrap_err();
    assert!(
        matches!(error, OperationError::InvalidParameter { .. }),
        "{error:?}"
    );
    assert_eq!(error.upstream_code(), 1027);
}

#[test]
fn oblique_stereographic_alternative_matches_upstream() {
    let operation = from_definition("+proj=sterea +ellps=GRS80");
    check_forward(
        &operation,
        2.0,
        1.0,
        222644.894109198,
        110611.091871737,
        1e-4,
    );
    check_inverse(&operation, 200.0, 100.0, 0.001796631, 0.000904369, 1e-9);
    let sphere = from_definition("+proj=sterea +R=6400000");
    check_forward(&sphere, 2.0, 1.0, 223407.810259507, 111737.938996443, 1e-4);
    check_forward_fails(&sphere, 180.0, 0.0, TransformError::OutsideDomain);
    let north = from_definition("+proj=sterea +ellps=GRS80 +lat_0=89");
    check_forward(&north, 0.0, 90.0, 0.0, 111_696.700_314_355_62, 1e-4);
    check_forward(&north, 0.0, 0.0, 0.0, -12_493_602.143_489_977, 1e-4);
    let south = from_definition("+proj=sterea +ellps=GRS80 +lat_0=-90");
    check_forward(&south, 0.0, 0.0, 0.0, 12_713_600.098_641_794, 1e-4);
}

#[test]
fn tier_one_parameter_errors_match_upstream() {
    let ellipsoid = &ellipsoids()[0];
    let errors = [
        AlbersEqualArea::new(ellipsoid, 0.0, PI, 0.0).err(),
        AlbersEqualArea::from_pole(ellipsoid, 0.0, false, PI).err(),
        // Upstream rejects `cos(lat_ts) <= 0`; exactly 90 degrees passes.
        EquidistantCylindrical::new(ellipsoid, 0.0, PI).err(),
        LambertAzimuthalEqualArea::new(ellipsoid, PI).err(),
        ObliqueMercator::from_azimuth(
            ellipsoid,
            FRAC_PI_2,
            1.0,
            Some(0.0),
            None,
            0.0,
            false,
            false,
        )
        .err(),
        ObliqueMercator::from_two_points(ellipsoid, 0.0, 1.0, 0.0, 1.6, 0.0, 0.0, false).err(),
        Stereographic::universal_polar(&Ellipsoid::sphere(6371000.0).unwrap(), false).err(),
    ];
    for error in errors {
        assert!(
            matches!(
                error,
                Some(OperationError::InvalidParameter { .. })
                    | Some(OperationError::UnsupportedEccentricity { .. })
                    | Some(OperationError::MissingParameter { .. })
            ),
            "{error:?}"
        );
    }
}

// The ellipsoid is so flat that the authalic latitude comes from its formula
// instead of the series. The values are from upstream. At the poles, the
// inverse is only good to about 1e-8, so this has no reference file.
#[test]
fn lambert_azimuthal_equal_area_on_a_flat_ellipsoid() {
    let operation = from_definition("+proj=laea +a=6400000 +rf=10 +lat_0=50 +lon_0=10");
    check_forward(
        &operation,
        -100.0,
        -72.0,
        -5926634.982802537,
        -9865096.772655582,
        1e-6,
    );
    check_forward(
        &operation,
        -37.142857142857146,
        -40.0,
        -5376479.859753058,
        -7077875.527488179,
        1e-6,
    );
    check_forward(
        &operation,
        72.85714285714286,
        32.0,
        5457345.583583093,
        289278.3703812152,
        1e-6,
    );
}
