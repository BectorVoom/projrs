//! Round trips and parameter checks for the special projections.
//!
//! Expected values come from `PROJ/test/gie/builtins.gie` and
//! `PROJ/test/gie/more_builtins.gie`.

#![allow(clippy::unwrap_used)]

use projrs_core::{Coord, Operation, TransformError};
use projrs_ops::ProjOperation;

/// A geographic point, in radians.
fn radians(longitude: f64, latitude: f64) -> Coord {
    Coord::from_xy(longitude.to_radians(), latitude.to_radians())
}

/// Checks a forward result in metres against upstream's expected value.
fn check_forward(operation: &ProjOperation, lon: f64, lat: f64, x: f64, y: f64) {
    let result = operation.forward(radians(lon, lat)).unwrap();
    assert!(
        (result.x - x).abs() < 1e-4 && (result.y - y).abs() < 1e-4,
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

/// Checks that creating an operation fails with upstream's error code.
fn check_creation_fails(definition: &str, code: i32) {
    let error = ProjOperation::new(definition).unwrap_err();
    assert_eq!(error.upstream_code(), code, "{definition}: {error:?}");
}

/// Checks that a forward fails with an error.
fn check_forward_fails(operation: &ProjOperation, lon: f64, lat: f64, error: TransformError) {
    assert_eq!(operation.forward(radians(lon, lat)), Err(error));
}

#[test]
fn aitoff_matches_upstream() {
    let operation = ProjOperation::new("+proj=aitoff +R=6400000").unwrap();
    assert!(operation.has_inverse());
    check_forward(&operation, 2.0, 1.0, 223379.458811696, 111706.742883853);
    check_inverse(&operation, 200.0, 100.0, 0.001790493, 0.000895247, 1e-9);
    let outside = Coord::from_xy(41_000_000.0, 0.0);
    assert_eq!(
        operation.inverse(outside),
        Err(TransformError::OutsideDomain)
    );
    let wintri = ProjOperation::new("+proj=wintri +a=6400000 +lat_1=0").unwrap();
    check_forward(&wintri, 2.0, 1.0, 223390.801533485, 111703.907505745);
    let default = ProjOperation::new("+proj=wintri +a=6400000").unwrap();
    assert!(default.has_inverse());
}

#[test]
fn airy_matches_upstream() {
    let operation = ProjOperation::new("+proj=airy +a=6400000").unwrap();
    assert!(!operation.has_inverse());
    check_forward(&operation, 2.0, 1.0, 189109.886908621, 94583.752387504);
    assert_eq!(
        operation.inverse(Coord::from_xy(1.0, 1.0)),
        Err(TransformError::NoInverse)
    );
    let polar = ProjOperation::new("+proj=airy +R=1 +lat_0=90").unwrap();
    assert!(!polar.has_inverse());
}

#[test]
fn bacon_matches_upstream() {
    let bacon = ProjOperation::new("+proj=bacon +a=6400000").unwrap();
    check_forward(&bacon, 2.0, 1.0, 223334.132555965, 175450.725922666);
    assert!(!bacon.has_inverse());
    let apian = ProjOperation::new("+proj=apian +a=6400000").unwrap();
    check_forward(&apian, 2.0, 1.0, 223374.577355253, 111701.072127637);
    assert!(!apian.has_inverse());
    let ortel = ProjOperation::new("+proj=ortel +a=6400000").unwrap();
    check_forward(&ortel, 2.0, 1.0, 223374.577355253, 111701.072127637);
    assert!(!ortel.has_inverse());
}

#[test]
fn bertin1953_matches_upstream() {
    let operation = ProjOperation::new("+proj=bertin1953 +R=1").unwrap();
    assert!(!operation.has_inverse());
    let result = operation.forward(radians(0.0, 0.0)).unwrap();
    assert!(
        (result.x - -0.260206554508).abs() < 1e-9 && (result.y - -0.685226058142).abs() < 1e-9,
        "{result:?}"
    );
    let center = operation.forward(radians(16.5, 42.0)).unwrap();
    assert!(center.x.abs() < 1e-9 && center.y.abs() < 1e-9, "{center:?}");
    assert_eq!(
        operation.inverse(Coord::from_xy(0.0, 0.0)),
        Err(TransformError::NoInverse)
    );
}

#[test]
fn bipc_matches_upstream() {
    let operation = ProjOperation::new("+proj=bipc +ellps=GRS80").unwrap();
    check_forward(&operation, 2.0, 1.0, 2452160.217725756, -14548450.759654747);
    check_inverse(&operation, 200.0, 100.0, -73.038700285, 17.248118466, 1e-9);
    let sphere = ProjOperation::new("+proj=bipc +a=6400000").unwrap();
    check_forward(&sphere, 2.0, 1.0, 2460565.740974965, -14598319.9893308);
    let skewed = ProjOperation::new("+proj=bipc +ns +a=6400000").unwrap();
    assert!(skewed.has_inverse());
}

#[test]
fn calcofi_matches_upstream() {
    let operation = ProjOperation::new("+proj=calcofi +ellps=GRS80").unwrap();
    check_forward(&operation, 2.0, 1.0, 508.444872150, -1171.764860418);
    check_inverse(&operation, 508.444872150, -1171.764860418, 2.0, 1.0, 1e-6);
    let sphere = ProjOperation::new("+proj=calcofi +R=6400000").unwrap();
    check_forward(&sphere, 2.0, 1.0, 507.090507488, -1164.727375198);
    // `lon_0` and the offsets are ignored, as upstream does.
    let shifted = ProjOperation::new("+proj=calcofi +ellps=GRS80 +lon_0=50").unwrap();
    check_forward(&shifted, 2.0, 1.0, 508.444872150, -1171.764860418);
}

#[test]
fn chamb_matches_upstream() {
    let operation = ProjOperation::new("+proj=chamb +R=6400000 +lat_1=0.5 +lat_2=2").unwrap();
    assert!(!operation.has_inverse());
    check_forward(&operation, 2.0, 1.0, -27864.779586801, -223364.324593274);
    assert_eq!(
        operation.inverse(Coord::from_xy(1.0, 1.0)),
        Err(TransformError::NoInverse)
    );
    check_creation_fails(
        "+proj=chamb +R=6400000 +lat_1=10 +lon_1=10 +lat_2=10 +lon_2=10",
        1027,
    );
}

#[test]
fn tpeqd_matches_upstream() {
    let operation = ProjOperation::new("+proj=tpeqd +ellps=GRS80 +lat_1=0.5 +lat_2=2").unwrap();
    check_forward(&operation, 2.0, 1.0, -27750.758831679, -222599.403691777);
    check_inverse(&operation, 200.0, 100.0, -0.000898556, 1.251796630, 1e-9);
    check_creation_fails(
        "+proj=tpeqd +R=6400000 +lat_1=10 +lon_1=5 +lat_2=10 +lon_2=5",
        1027,
    );
    check_creation_fails("+proj=tpeqd +R=6400000 +lat_1=90 +lat_2=90", 1027);
}

#[test]
fn imw_p_matches_upstream() {
    let operation = ProjOperation::new("+proj=imw_p +ellps=GRS80 +lat_1=0.5 +lat_2=2").unwrap();
    check_forward(&operation, 2.0, 1.0, 222588.441139376, 55321.128653810);
    check_inverse(&operation, 200.0, 100.0, 0.001796699, 0.500904924, 1e-9);
    let equator = ProjOperation::new("+proj=imw_p +ellps=GRS80 +lat_1=0 +lat_2=10").unwrap();
    assert!(equator.has_inverse());
    check_creation_fails("+proj=imw_p +ellps=GRS80 +lat_1=10", 1027);
    check_creation_fails("+proj=imw_p +ellps=GRS80 +lat_1=10 +lat_2=10", 1027);
}

#[test]
fn lcca_matches_upstream() {
    let operation =
        ProjOperation::new("+proj=lcca +ellps=GRS80 +lat_0=1 +lat_1=0.5 +lat_2=2").unwrap();
    check_forward(&operation, 2.0, 1.0, 222605.285770237, 67.806007272);
    check_inverse(&operation, 200.0, 100.0, 0.001796903, 1.000904366, 1e-9);
    check_creation_fails("+proj=lcca +ellps=GRS80 +lat_0=0", 1027);
}

#[test]
fn sconics_match_upstream() {
    let euler = ProjOperation::new("+proj=euler +ellps=GRS80 +lat_1=0.5 +lat_2=2").unwrap();
    check_forward(&euler, 2.0, 1.0, 222597.634659108, 111404.240549919);
    check_inverse(&euler, 200.0, 100.0, 0.001796281, 0.000898315, 1e-9);
    for (name, x, y) in [
        ("murd1", 222600.813473554, 111404.244180546),
        ("murd2", 222588.099751230, 111426.140027412),
        ("murd3", 222600.814077577, 111404.246601372),
        ("pconic", 222588.098841617, 111416.604770067),
        ("tissot", 222641.078699631, 54347.828487281),
        ("vitk1", 222607.171211458, 111404.251442435),
    ] {
        let operation =
            ProjOperation::new(&format!("+proj={name} +ellps=GRS80 +lat_1=0.5 +lat_2=2")).unwrap();
        check_forward(&operation, 2.0, 1.0, x, y);
        assert!(operation.has_inverse());
    }
    check_creation_fails("+proj=euler +ellps=GRS80 +lat_1=10", 1027);
    check_creation_fails("+proj=euler +ellps=GRS80 +lat_1=10 +lat_2=10", 1027);
    check_creation_fails(
        "+proj=pconic +ellps=GRS80 +lat_1=30 +lat_2=60 +lat_0=120",
        1027,
    );
}

#[test]
fn rouss_matches_upstream() {
    let operation = ProjOperation::new("+proj=rouss +ellps=GRS80").unwrap();
    check_forward(&operation, 2.0, 1.0, 222644.894131617, 110611.091868370);
    check_inverse(&operation, 200.0, 100.0, 0.001796631, 0.000904369, 1e-9);
    let sphere = ProjOperation::new("+proj=rouss +R=6400000").unwrap();
    assert!(sphere.has_inverse());
}

#[test]
fn ocea_matches_upstream() {
    let operation = ProjOperation::new("+proj=ocea +a=6400000 +lat_1=0.5 +lat_2=2").unwrap();
    check_forward(&operation, 2.0, 1.0, 19994423.837934088, 223322.760576728);
    check_inverse(
        &operation,
        19994423.837934088,
        223322.760576728,
        2.0,
        1.0,
        1e-6,
    );
    let azimuth = ProjOperation::new("+proj=ocea +a=6400000 +lat_0=45 +alpha=0").unwrap();
    assert!(azimuth.has_inverse());
}

#[test]
fn oea_matches_upstream() {
    let operation = ProjOperation::new("+proj=oea +a=6400000 +n=1 +m=2 +theta=3").unwrap();
    check_forward(&operation, 2.0, 1.0, 228926.872097864, 99870.488430076);
    check_inverse(
        &operation,
        228926.872097864,
        99870.488430076,
        2.0,
        1.0,
        1e-6,
    );
    check_creation_fails("+proj=oea +a=6400000 +n=0 +m=2", 1027);
    check_creation_fails("+proj=oea +a=6400000 +n=1 +m=0", 1027);
}

#[test]
fn gstmerc_matches_upstream() {
    let operation = ProjOperation::new("+proj=gstmerc +R=6400000").unwrap();
    check_forward(&operation, 2.0, 1.0, 223413.466406322, 111769.145040586);
    check_inverse(
        &operation,
        223413.466406322,
        111769.145040586,
        2.0,
        1.0,
        1e-9,
    );
    let ellipsoid = ProjOperation::new("+proj=gstmerc +ellps=GRS80 +lat_0=20 +lon_0=-60").unwrap();
    assert!(ellipsoid.has_inverse());
}

#[test]
fn modified_stereographic_matches_upstream() {
    let mil_os = ProjOperation::new("+proj=mil_os +R=6400000").unwrap();
    check_forward(&mil_os, 2.0, 1.0, -1908527.949594205, -1726237.473061448);
    check_inverse(
        &mil_os,
        -1908527.949594205,
        -1726237.473061448,
        2.0,
        1.0,
        1e-6,
    );
    let lee_os = ProjOperation::new("+proj=lee_os +R=6400000").unwrap();
    check_forward(&lee_os, 2.0, 1.0, -25564478.952605054, 154490848.8286255);
    let gs48 = ProjOperation::new("+proj=gs48 +R=6370997").unwrap();
    check_forward(&gs48, -119.0, 40.0, -1923908.446529346, 355874.658944479);
    let gs50 = ProjOperation::new("+proj=gs50 +ellps=clrk66").unwrap();
    check_forward(&gs50, -160.0, 65.0, -1874628.537740233, 2660907.942291015);
    let alsk = ProjOperation::new("+proj=alsk +ellps=clrk66").unwrap();
    check_forward(&alsk, -160.0, 55.0, -513253.146950842, -968928.031867943);
    check_inverse(
        &alsk,
        -513253.146950842,
        -968928.031867943,
        -160.0,
        55.0,
        1e-6,
    );
    let alsk_sphere = ProjOperation::new("+proj=alsk +R=6370997").unwrap();
    assert!(alsk_sphere.has_inverse());
}

#[test]
fn space_oblique_mercator_matches_upstream() {
    let operation = ProjOperation::new(
        "+proj=som +ellps=GRS80 +inc_angle=1.7157253262878522r +ps_rev=0.06866666666666667 +asc_lon=2.2298420007209447r",
    )
    .unwrap();
    check_forward(&operation, 2.0, 1.0, 18556630.368369825, 9533394.675311271);
    check_inverse(
        &operation,
        18556630.368369825,
        9533394.675311271,
        2.0,
        1.0,
        1e-6,
    );
    let sphere = ProjOperation::new(
        "+proj=som +R=6400000 +inc_angle=1.7157253262878522r +ps_rev=0.06866666666666667 +asc_lon=2.2298420007209447r",
    )
    .unwrap();
    assert!(sphere.has_inverse());
    let misrsom = ProjOperation::new("+proj=misrsom +ellps=GRS80 +path=1").unwrap();
    check_forward(&misrsom, 2.0, 1.0, 18556630.368369825, 9533394.675311271);
    let lsat = ProjOperation::new("+proj=lsat +ellps=GRS80 +lsat=1 +path=2").unwrap();
    check_forward(&lsat, 2.0, 1.0, 18241950.01455855, 9998256.839822935);
    check_creation_fails(
        "+proj=som +ellps=GRS80 +asc_lon=10 +inc_angle=1 +ps_rev=-1",
        1027,
    );
    check_creation_fails("+proj=misrsom +ellps=GRS80 +path=0", 1027);
    check_creation_fails("+proj=misrsom +ellps=GRS80 +path=234", 1027);
    check_creation_fails("+proj=lsat +ellps=GRS80 +lsat=6 +path=1", 1027);
    check_creation_fails("+proj=lsat +ellps=GRS80 +lsat=1 +path=300", 1027);
}

#[test]
fn spherical_cross_track_height_round_trips() {
    let operation =
        ProjOperation::new("+proj=sch +ellps=WGS84 +plat_0=37 +plon_0=-122 +phdg_0=312").unwrap();
    assert!(operation.has_inverse());
    let input = Coord {
        x: radians(-121.9, 37.1).x,
        y: radians(-121.9, 37.1).y,
        z: 100.0,
        t: 0.0,
    };
    let projected = operation.forward(input).unwrap();
    let back = operation.inverse(projected).unwrap();
    assert!(
        (back.x - input.x).abs() < 1e-12
            && (back.y - input.y).abs() < 1e-12
            && (back.z - input.z).abs() < 1e-6,
        "{back:?}"
    );
    // The peg maps to the origin of the local frame when its height is
    // the reference height.
    let pegged = ProjOperation::new(
        "+proj=sch +ellps=WGS84 +plat_0=37 +plon_0=-122 +phdg_0=312 +h_0=800000",
    )
    .unwrap();
    let peg = pegged
        .forward(Coord {
            x: radians(-122.0, 37.0).x,
            y: radians(-122.0, 37.0).y,
            z: 800000.0,
            t: 0.0,
        })
        .unwrap();
    assert!(
        peg.x.abs() < 1e-6 && peg.y.abs() < 1e-6 && peg.z.abs() < 1e-3,
        "{peg:?}"
    );
    check_creation_fails("+proj=sch +ellps=WGS84 +plon_0=-122 +phdg_0=312", 1026);
    check_creation_fails("+proj=sch +ellps=WGS84 +plat_0=37 +phdg_0=312", 1026);
    check_creation_fails("+proj=sch +ellps=WGS84 +plat_0=37 +plon_0=-122", 1026);
}

#[test]
fn near_sided_perspective_matches_upstream() {
    let operation = ProjOperation::new("+proj=nsper +a=6400000 +h=1000000").unwrap();
    check_forward(&operation, 2.0, 1.0, 222239.816114100, 111153.763991925);
    check_inverse(
        &operation,
        222239.816114100,
        111153.763991925,
        2.0,
        1.0,
        1e-9,
    );
    check_forward_fails(&operation, 170.0, 0.0, TransformError::OutsideDomain);
    let polar = ProjOperation::new("+proj=nsper +R=1 +h=3 +lat_0=90").unwrap();
    assert!(polar.has_inverse());
    let tilted = ProjOperation::new("+proj=tpers +a=6400000 +h=1000000 +azi=20").unwrap();
    check_forward(&tilted, 2.0, 1.0, 170820.288955531, 180460.865555805);
    check_inverse(&tilted, 170820.288955531, 180460.865555805, 2.0, 1.0, 1e-6);
    check_creation_fails("+proj=nsper +R=1 +h=0", 1027);
    check_creation_fails("+proj=nsper +R=1 +h=1e11", 1027);
}

/// Fixed round trips through the shared operation path.
#[test]
fn special_fixed_round_trips() {
    let cases = [
        ("+proj=aitoff +R=6371000", 30.0, 40.0, 1e-11),
        ("+proj=wintri +R=6371000", 30.0, 40.0, 1e-9),
        ("+proj=bipc +ellps=GRS80", 2.0, 1.0, 1e-9),
        ("+proj=calcofi +ellps=GRS80", -121.0, 34.0, 1e-9),
        (
            "+proj=tpeqd +R=6371000 +lat_1=20 +lon_1=-30 +lat_2=50 +lon_2=40",
            0.0,
            30.0,
            1e-9,
        ),
        (
            "+proj=imw_p +ellps=GRS80 +lat_1=30 +lat_2=50",
            2.0,
            40.0,
            1e-9,
        ),
        ("+proj=lcca +ellps=GRS80 +lat_0=45", 2.0, 50.0, 1e-9),
        (
            "+proj=euler +ellps=GRS80 +lat_1=30 +lat_2=60",
            2.0,
            40.0,
            1e-11,
        ),
        (
            "+proj=murd1 +ellps=GRS80 +lat_1=30 +lat_2=60",
            2.0,
            40.0,
            1e-11,
        ),
        (
            "+proj=murd2 +ellps=GRS80 +lat_1=30 +lat_2=60",
            2.0,
            40.0,
            1e-11,
        ),
        (
            "+proj=murd3 +ellps=GRS80 +lat_1=30 +lat_2=60",
            2.0,
            40.0,
            1e-11,
        ),
        (
            "+proj=pconic +ellps=GRS80 +lat_1=30 +lat_2=60",
            2.0,
            40.0,
            1e-11,
        ),
        (
            "+proj=tissot +ellps=GRS80 +lat_1=30 +lat_2=60",
            2.0,
            40.0,
            1e-11,
        ),
        (
            "+proj=vitk1 +ellps=GRS80 +lat_1=30 +lat_2=60",
            2.0,
            40.0,
            1e-11,
        ),
        ("+proj=rouss +ellps=GRS80", 2.0, 1.0, 1e-9),
        (
            "+proj=oea +R=6371000 +n=2 +m=1.5 +theta=10",
            30.0,
            40.0,
            1e-11,
        ),
        (
            "+proj=ocea +R=6371000 +lat_1=30 +lat_2=40 +lon_1=-10 +lon_2=20",
            0.0,
            35.0,
            1e-11,
        ),
        (
            "+proj=gstmerc +ellps=GRS80 +lat_0=20 +lon_0=-60",
            -58.0,
            22.0,
            1e-9,
        ),
        ("+proj=mil_os +R=6371000", 21.0, 19.0, 1e-9),
        ("+proj=gs48 +R=6370997", -100.0, 40.0, 1e-9),
        ("+proj=alsk +ellps=clrk66", -150.0, 65.0, 1e-8),
        (
            "+proj=som +ellps=GRS80 +inc_angle=98.30382 +ps_rev=0.06866666666666667 +asc_lon=127.7605356226",
            129.0,
            5.0,
            1e-8,
        ),
        ("+proj=nsper +R=6371000 +h=1000000", 10.0, 20.0, 1e-11),
        (
            "+proj=tpers +R=6371000 +h=1000000 +tilt=20 +azi=30",
            10.0,
            20.0,
            1e-9,
        ),
    ];
    for (definition, lon, lat, tolerance) in cases {
        let operation = ProjOperation::new(definition).unwrap();
        let input = radians(lon, lat);
        let projected = operation.forward(input).unwrap();
        let back = operation.inverse(projected).unwrap();
        assert!(
            (back.x - input.x).abs() < tolerance && (back.y - input.y).abs() < tolerance,
            "{definition}: got ({}, {}), want ({}, {})",
            back.x.to_degrees(),
            back.y.to_degrees(),
            lon,
            lat
        );
    }
    // One-way projections report that they have no inverse.
    for definition in [
        "+proj=airy +R=6371000",
        "+proj=bacon +R=6371000",
        "+proj=apian +R=6371000",
        "+proj=ortel +R=6371000",
        "+proj=bertin1953 +R=6371000",
        "+proj=chamb +R=6400000 +lat_1=0.5 +lat_2=2",
    ] {
        let operation = ProjOperation::new(definition).unwrap();
        assert!(!operation.has_inverse(), "{definition}");
    }
}
