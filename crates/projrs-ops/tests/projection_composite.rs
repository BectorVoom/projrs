//! Round trips and parameter checks for interrupted and polyhedral projections.

#![allow(clippy::unwrap_used)]

use projrs_core::{Coord, Operation, TransformError};
use projrs_ops::ProjOperation;

/// `PROJ_ERR_INVALID_OP_MISSING_ARG`.
const MISSING: i32 = 1026;
/// `PROJ_ERR_INVALID_OP_ILLEGAL_ARG_VALUE`.
const ILLEGAL: i32 = 1027;

const ELLIPSOIDS: [&str; 2] = ["+ellps=GRS80", "+R=6371000"];

/// `PROJ_ERR_COORD_TRANSFM_OUTSIDE_PROJECTION_DOMAIN`.
const OUTSIDE: i32 = 2050;

/// Points away from the edges of all zones and faces, in degrees.
const POINTS: [(f64, f64); 6] = [
    (13.0, 7.0),
    (-67.0, 33.0),
    (111.0, -22.0),
    (-151.0, -63.0),
    (52.0, 71.0),
    (-8.0, -47.0),
];

fn operation(definition: &str) -> ProjOperation {
    ProjOperation::new(definition).unwrap()
}

fn assert_round_trips(definition: &str, points: &[(f64, f64)], tolerance: f64) {
    for ellipsoid in ELLIPSOIDS {
        let operation = operation(&format!("{definition} {ellipsoid}"));
        for &(lon, lat) in points {
            let input = Coord::new(lon.to_radians(), lat.to_radians(), 3.0, 2020.0);
            let plane = operation.forward(input).unwrap();
            let output = operation.inverse(plane).unwrap();
            assert!(
                (output.x - input.x).abs() < tolerance && (output.y - input.y).abs() < tolerance,
                "{definition} {ellipsoid} {lon} {lat}: {output:?}"
            );
            assert_eq!((output.z, output.t), (input.z, input.t));
        }
    }
}

#[test]
fn exact_inverses_round_trip() {
    for definition in [
        "+proj=moll",
        "+proj=wag4",
        "+proj=wag5",
        "+proj=sinu",
        "+proj=eck6",
        "+proj=mbtfps",
        "+proj=gn_sinu +m=1 +n=2",
        "+proj=goode",
        "+proj=igh",
        "+proj=igh_o",
        "+proj=imoll",
        "+proj=imoll_o",
        "+proj=interrupted +base=sinu",
        "+proj=interrupted +base=cass +gores=6",
        "+proj=interrupted +base=tmerc +gores=5",
        "+proj=hourglass +s=2 +n=0.5",
        "+proj=healpix +rot_xy=45",
        "+proj=rhealpix +north_square=2 +south_square=3",
        "+proj=spilhaus",
    ] {
        // `cass` is a series, so its inverse is less exact.
        let tolerance = if definition.contains("cass") {
            1e-4
        } else {
            1e-6
        };
        assert_round_trips(definition, &POINTS, tolerance);
    }
}

#[test]
fn faces_round_trip() {
    for definition in [
        "+proj=airocean",
        "+proj=airocean +orient=horizontal",
        "+proj=tsea",
        "+proj=tsea +net=triangle +dual",
        "+proj=dsea +net=a5",
        "+proj=dsea +dual",
        "+proj=isea +orient=pole",
        "+proj=isea +dual +net=flower",
        "+proj=ivea +lat_0=10 +lon_0=20",
    ] {
        assert_round_trips(definition, &POINTS, 1e-6);
    }
    // A cube face only holds its own part of the sphere.
    let front = [(13.0, 7.0), (-8.0, -37.0), (31.0, 22.0)];
    assert_round_trips("+proj=s2", &front, 1e-9);
    assert_round_trips("+proj=s2 +UVtoST=tangent", &front, 1e-9);
    assert_round_trips("+proj=qsc", &front, 1e-9);
}

#[test]
fn newton_inverses_round_trip() {
    let points = [(13.0, 7.0), (-67.0, 33.0), (52.0, 41.0), (-8.0, -47.0)];
    for definition in [
        "+proj=adams_ws2",
        "+proj=peirce_q",
        "+proj=peirce_q +shape=square",
    ] {
        assert_round_trips(definition, &points, 1e-6);
    }
}

#[test]
fn some_shapes_have_no_inverse() {
    for definition in [
        "+proj=guyou",
        "+proj=adams_hemi",
        "+proj=adams_ws1",
        "+proj=peirce_q +shape=nhemisphere",
        "+proj=peirce_q +shape=shemisphere",
        "+proj=peirce_q +shape=horizontal",
        "+proj=peirce_q +shape=vertical",
    ] {
        let operation = operation(&format!("{definition} +R=1"));
        let result = operation.inverse(Coord::new(0.1, 0.1, 0.0, 0.0));
        assert_eq!(result, Err(TransformError::NoInverse), "{definition}");
    }
}

#[test]
fn points_outside_fail() {
    for (definition, x, y) in [
        ("+proj=moll", 0.0, 2.0),
        ("+proj=igh", 0.0, 2.0),
        ("+proj=imoll", 0.0, -2.0),
        ("+proj=healpix", 0.0, 2.0),
        ("+proj=rhealpix", 0.0, 2.0),
        ("+proj=airocean", -1.0, -1.0),
        ("+proj=isea", 10.0, 10.0),
        ("+proj=hourglass", 9.0, 9.0),
    ] {
        let operation = operation(&format!("{definition} +R=1"));
        let result = operation.inverse(Coord::new(x, y, 0.0, 0.0));
        assert_eq!(result, Err(TransformError::OutsideDomain), "{definition}");
    }
    for definition in ["+proj=guyou", "+proj=adams_hemi"] {
        let operation = operation(&format!("{definition} +R=1"));
        let result = operation.forward(Coord::new(2.0, 0.1, 0.0, 0.0));
        assert_eq!(result, Err(TransformError::OutsideDomain), "{definition}");
    }
}

#[test]
fn wrong_parameters_give_the_upstream_codes() {
    for (definition, code) in [
        ("+proj=gn_sinu +m=1", MISSING),
        ("+proj=gn_sinu +n=1", MISSING),
        ("+proj=gn_sinu +m=1 +n=0", ILLEGAL),
        ("+proj=gn_sinu +m=-1 +n=1", ILLEGAL),
        ("+proj=interrupted", ILLEGAL),
        ("+proj=interrupted +base=merc", ILLEGAL),
        ("+proj=interrupted +base=sinu +gores=0", ILLEGAL),
        ("+proj=interrupted +base=sinu +gores=a", ILLEGAL),
        ("+proj=interrupted +base=sinu +gores=", ILLEGAL),
        // The widest gore is 180° wide, where the base has no result.
        ("+proj=interrupted +base=tmerc +gores=1,2,3", OUTSIDE),
        ("+proj=hourglass +s=0", ILLEGAL),
        ("+proj=hourglass +n=-1", ILLEGAL),
        ("+proj=rhealpix +north_square=4", ILLEGAL),
        ("+proj=rhealpix +south_square=-1", ILLEGAL),
        ("+proj=s2 +UVtoST=cubic", ILLEGAL),
        ("+proj=airocean +orient=diagonal", ILLEGAL),
        ("+proj=peirce_q +shape=round", ILLEGAL),
        ("+proj=peirce_q +shape=horizontal +scrollx=2", ILLEGAL),
        ("+proj=peirce_q +shape=vertical +scrolly=-2", ILLEGAL),
        ("+proj=tsea +net=a5", ILLEGAL),
        ("+proj=dsea +net=round", ILLEGAL),
        ("+proj=isea +orient=round", ILLEGAL),
    ] {
        let error = ProjOperation::new(&format!("{definition} +ellps=GRS80")).unwrap_err();
        assert_eq!(error.upstream_code(), code, "{definition}: {error}");
    }
}
