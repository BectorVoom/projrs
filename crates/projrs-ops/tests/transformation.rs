//! `helmert`, `molobadekas`, `molodensky`, `affine`, `geogoffset`,
//! `vertoffset`, and `horner`, with the values of upstream's tests.

// Upstream's values are kept as written.
#![allow(
    clippy::unwrap_used,
    clippy::excessive_precision,
    clippy::inconsistent_digit_grouping
)]

mod gie_points;

use gie_points::{check, check_round_trip, create, error, point, transform};
use projrs_core::{Coord, Operation, TransformError};
use projrs_ops::Kernel;
use projrs_ops::transformation::{Affine, Helmert, RotationConvention, SevenParameters};
use proptest::prelude::*;

/// About 1 mm on the ground, in degrees.
const MILLIMETRE: f64 = 1e-8;

// PROJ/test/gie/more_builtins.gie, helmert

#[test]
fn helmert_small_angles_and_exact() {
    let operation = create(
        "proj=helmert convention=coordinate_frame x=0.67678 y=0.65495 z=-0.52827 \
         rx=-0.022742 ry=0.012667 rz=0.022704 s=-0.01070",
    );
    check(
        &operation,
        true,
        &[3_565_285.0, 855_949.0, 5_201_383.0],
        &[
            3_565_285.413_423_51,
            855_948.679_867_59,
            5_201_382.729_397_91,
        ],
        1e-6,
    );
    let operation = create(
        "proj=helmert exact convention=coordinate_frame x=-081.0703 rx=-0.48488 \
         y=-089.3603 ry=-0.02436 z=-115.7526 rz=-0.41321 s=-0.540645",
    );
    check(
        &operation,
        true,
        &[3_494_994.301_2, 1_056_601.972_5, 5_212_382.166_6],
        &[
            3_494_909.840_263_68,
            1_056_506.789_386_33,
            5_212_265.666_997_61,
        ],
        1e-6,
    );
}

#[test]
fn helmert_with_rates() {
    let operation = create(
        "proj=helmert convention=position_vector x=0.0127 dx=-0.0029 rx=-0.00039 \
         drx=-0.00011 y=0.0065 dy=-0.0002 ry=0.00080 dry=-0.00019 z=-0.0209 dz=-0.0006 \
         rz=-0.00114 drz=0.00007 s=0.00195 ds=0.00001 t_epoch=1988.0",
    );
    let accept = [3_370_658.378, 711_877.314, 5_349_787.086, 2017.0];
    let expected = [3_370_658.188_90, 711_877.423_70, 5_349_787.124_30, 2017.0];
    check(&operation, true, &accept, &expected, 0.03e-3);
    check(&operation, true, &accept, &expected, 0.1e-3);
    let accept = [3_370_658.378, 711_877.314, 5_349_787.086, 2018.0];
    let expected = [3_370_658.180_87, 711_877.427_50, 5_349_787.126_48, 2018.0];
    check(&operation, true, &accept, &expected, 0.1e-3);

    let operation = create(
        "+proj=helmert +x=-0.0019 +y=-0.0017 +z=-0.0105 +s=0.00134 +dx=0.0001 +dy=0.0001 \
         +dz=-0.0018 +ds=0.00008 +t_epoch=2000.0 +convention=position_vector",
    );
    check(
        &operation,
        true,
        &[3_513_638.193_8, 778_956.452_5, 5_248_216.469_0, 2008.75],
        &[3_513_638.199_9, 778_956.453_3, 5_248_216.453_5, 2008.75],
        0.1e-3,
    );
}

#[test]
fn a_point_without_a_time_is_at_the_epoch() {
    let operation = create("proj=helmert x=1 dx=1 t_epoch=2000");
    let x = |t| operation.forward(Coord::new(0.0, 0.0, 0.0, t)).unwrap().x;
    assert_eq!(x(f64::INFINITY), 1.0);
    assert_eq!(x(2000.0), 1.0);
    assert_eq!(x(2002.0), 3.0);
    assert_eq!(x(0.0), -1999.0);
}

#[test]
fn helmert_in_the_plane() {
    let operation = create("proj=helmert x=-9597.3572 y=.6112 s=0.304794780637 theta=-1.244048");
    check(
        &operation,
        true,
        &[2_546_506.957, 542_256.609, 0.0],
        &[766_563.675, 165_282.277, 0.0],
        1e-3,
    );
    check_round_trip(&operation, &[2_546_506.957, 542_256.609, 7.0, 8.0], 1e-8);
}

// PROJ/test/gie/GDA.gie

#[test]
fn australian_shifts() {
    let operation = create(
        "proj=helmert convention=coordinate_frame x=0.06155 rx=-0.0394924 y=-0.01087 \
         ry=-0.0327221 z=-0.04019 rz=-0.0328979 s=-0.009994",
    );
    check(
        &operation,
        true,
        &[-4_052_051.764_3, 4_212_836.201_7, -2_545_106.024_5],
        &[-4_052_052.737_9, 4_212_835.989_7, -2_545_104.589_8],
        75e-6,
    );
    let operation = create(
        "proj=helmert exact convention=coordinate_frame x=0 rx=0 dx=0 drx=0.00150379 y=0 \
         ry=0 dy=0 dry=0.00118346 z=0 rz=0 dz=0 drz=0.00120716 s=0 ds=0 t_epoch=2020.0",
    );
    check(
        &operation,
        true,
        &[-4_052_052.658_8, 4_212_835.993_8, -2_545_104.694_6, 2018.0],
        &[-4_052_052.737_3, 4_212_835.983_5, -2_545_104.586_7],
        40e-6,
    );
}

#[test]
fn towgs84_on_helmert_itself_cancels() {
    // As upstream: the datum shift of `towgs84` also runs before the operation.
    let operation = create("proj=helmert towgs84=100,200,300 ellps=intl");
    let input = Coord::new(4e6, 1e6, 4.8e6, 0.0);
    assert_eq!(operation.forward(input).unwrap(), input);
    assert_eq!(operation.inverse(input).unwrap().x, 4e6 - 100.0);
}

// PROJ/test/gie/more_builtins.gie, errors of helmert

#[test]
fn helmert_errors() {
    for (definition, code) in [
        ("proj=helmert rx=1", 1026),
        ("proj=helmert drz=1", 1026),
        ("proj=helmert rx=1 convention=foo", 1027),
        ("proj=helmert rx=1 convention=1", 1027),
        (
            "proj=helmert towgs84=1,2,3,4,5,6,7 convention=coordinate_frame",
            1027,
        ),
        ("proj=helmert transpose", 1027),
        ("proj=helmert s=-1000000", 1027),
        ("proj=helmert theta=1 s=0", 1027),
        ("proj=helmert exact=yes", 1027),
        ("proj=molobadekas", 1026),
        ("proj=molobadekas convention=foo", 1027),
    ] {
        assert_eq!(error(definition).upstream_code(), code, "{definition}");
    }
}

// PROJ/test/gie/more_builtins.gie, molobadekas

#[test]
fn molodensky_badekas() {
    let operation = create(
        "proj=molobadekas convention=coordinate_frame x=-270.933 y=115.599 z=-360.226 \
         rx=-5.266 ry=-1.238 rz=2.381 s=-5.109 px=2464351.59 py=-5783466.61 pz=974809.81",
    );
    let accept = [2_550_408.96, -5_749_912.26, 1_054_891.11];
    check_round_trip(&operation, &accept, 1e-2);
    check(
        &operation,
        true,
        &accept,
        &[2_550_138.45, -5_749_799.87, 1_054_530.82],
        1e-2,
    );
}

#[test]
fn a_reference_point_without_a_rotation_counts_twice() {
    // As upstream: there is no shortcut for `molobadekas`, and the point is
    // part of the shift.
    let operation = create("proj=molobadekas convention=position_vector x=1 px=10");
    let output = operation.forward(point(&[100.0, 0.0, 0.0])).unwrap();
    assert_eq!(output.x, 101.0);
}

// PROJ/test/gie/4D-API_cs2cs-style.gie, towgs84

#[test]
fn towgs84_shifts_in_both_directions() {
    let operation = create(
        "proj=latlong ellps=intl \
         towgs84=-081.07030,-089.36030,-115.75260,000.48488,000.02436,000.41321,-0.540645",
    );
    let accept = [16.82, 55.17, 61.0];
    let expected = [16.821_046_213_0, 55.170_568_894_6, 29.031_7];
    // 25 mm.
    check(&operation, true, &accept, &expected[..2], 2.5e-7);
    assert!((transform(&operation, true, &accept).z - expected[2]).abs() < 25e-3);
    check(&operation, false, &expected, &accept[..2], 2.5e-7);
    assert!((transform(&operation, false, &expected).z - accept[2]).abs() < 25e-3);
}

#[test]
fn a_datum_shift_takes_time_0_for_no_time_on_the_way_back() {
    let operation = create("proj=latlong ellps=intl towgs84=1,2,3");
    let input = Coord::new(0.1, 0.9, 5.0, f64::INFINITY);
    assert_eq!(operation.forward(input).unwrap().t, f64::INFINITY);
    assert_eq!(operation.inverse(input).unwrap().t, 0.0);
}

// PROJ/test/gie/DHDN_ETRS89.gie, the block with towgs84. 3 m.

#[test]
fn towgs84_of_germany() {
    let operation =
        create("proj=latlong towgs84=598.1,73.7,418.2,0.202,0.045,-2.455,6.7 ellps=bessel");
    let tolerance = 2.5e-5;
    let etrs89 = [7.482_506_019_176, 53.498_461_143_331];
    let dhdn = [7.483_333_333_333, 53.5];
    check(&operation, true, &etrs89, &dhdn, tolerance);
    for (dhdn, etrs89) in [
        ([7.483_333_333_333, 53.5], etrs89),
        (
            [10.333_333_333_333, 48.833_333_333_333],
            [10.332_117_283_303, 48.832_327_188_640],
        ),
        (
            [8.0, 50.083_333_333_333],
            [7.999_097_344_043, 50.082_172_046_476],
        ),
        (
            [10.016_666_666_667, 51.033_333_333_333],
            [10.015_460_839_103, 51.032_075_951_188],
        ),
        (
            [13.466_666_666_667, 53.766_666_666_667],
            [13.464_877_774_631, 53.765_109_112_396],
        ),
        (
            [7.533_333_333_333, 47.666_666_666_667],
            [7.532_530_252_396, 47.665_765_608_135],
        ),
    ] {
        check(&operation, false, &dhdn, &etrs89, tolerance);
    }
}

// PROJ/test/gie/more_builtins.gie, molodensky

#[test]
fn molodensky() {
    for extra in [" abridged", ""] {
        let operation = create(&format!(
            "proj=molodensky a=6378160 rf=298.25 da=-23 df=-8.120449e-8 dx=-134 dy=-48 dz=149{extra}"
        ));
        let accept = [144.966_7, -37.8, 50.0, 0.0];
        check(&operation, true, &accept, &[144.968, -37.798_48], 2e-5);
        assert!((transform(&operation, true, &accept).z - 46.378).abs() < 2.0);
        // 100 times forward and back, within 1 m.
        let mut back = accept;
        for _ in 0..100 {
            let there = transform(&operation, true, &back);
            let again = transform(&operation, false, &[there.x, there.y, there.z, there.t]);
            back = [again.x, again.y, again.z, again.t];
        }
        assert!((back[0] - accept[0]).abs() < 9e-6 && (back[1] - accept[1]).abs() < 9e-6);
        assert!((back[2] - accept[2]).abs() < 1.0, "{back:?}");
    }
    let operation = create("proj=molodensky a=6378160 rf=298.25 da=0 df=0 dx=0 dy=0 dz=0");
    let accept = [144.966_7, -37.8, 50.0, 0.0];
    check(&operation, true, &accept, &accept, MILLIMETRE);
    check_round_trip(&operation, &accept, MILLIMETRE);
}

#[test]
fn molodensky_errors() {
    assert_eq!(
        error("proj=molodensky a=6378160 rf=298.25").upstream_code(),
        1026
    );
    assert_eq!(
        error("proj=molodensky a=6378160 rf=298.25 dx=0").upstream_code(),
        1026
    );
    for missing in ["dy", "dz", "da", "df"] {
        let words: String = ["dx", "dy", "dz", "da", "df"]
            .iter()
            .filter(|key| **key != missing)
            .map(|key| format!(" {key}=0"))
            .collect();
        assert_eq!(
            error(&format!("proj=molodensky{words}")).upstream_code(),
            1026
        );
    }
    // No change of longitude exists at the center of a sphere's pole.
    let operation = create("proj=molodensky R=1 da=0 df=0 dx=0 dy=0 dz=0");
    let result = operation.forward(Coord::new(0.0, 0.0, -1.0, 0.0));
    assert_eq!(result, Err(TransformError::OutsideDomain));
}

// PROJ/test/gie/more_builtins.gie, geogoffset and affine

#[test]
fn geographic_offsets() {
    let operation = create("+proj=geogoffset");
    check(&operation, true, &[10.0, 20.0], &[10.0, 20.0], MILLIMETRE);
    check_round_trip(&operation, &[10.0, 20.0], MILLIMETRE);
    let operation = create("+proj=geogoffset +dlon=3600 +dlat=-3600 +dh=3");
    for (accept, expected) in [
        (&[10.0, 20.0][..], &[11.0, 19.0][..]),
        (&[10.0, 20.0, 30.0], &[11.0, 19.0, 33.0]),
        (&[10.0, 20.0, 30.0, 40.0], &[11.0, 19.0, 33.0, 40.0]),
    ] {
        check(&operation, true, accept, expected, MILLIMETRE);
        check_round_trip(&operation, accept, MILLIMETRE);
    }
}

const AFFINE: &str = "+proj=affine +xoff=1 +yoff=2 +zoff=3 +toff=4 +s11=11 +s12=12 +s13=13 \
                      +s21=21 +s22=22 +s23=23 +s31=-31 +s32=32 +s33=33 +tscale=34";

#[test]
fn affine_transformations() {
    let identity = create("+proj=affine");
    let accept = [10.0, 20.0, 30.0, 40.0];
    check(&identity, true, &accept, &accept, 1e-3);
    check_round_trip(&identity, &accept, 1e-3);
    let operation = create(AFFINE);
    for (accept, expected) in [
        (
            &[2.0, 49.0, 10.0, 100.0][..],
            &[741.0, 1352.0, 1839.0, 3404.0][..],
        ),
        (&[2.0, 49.0, 10.0], &[741.0, 1352.0, 1839.0]),
        (&[2.0, 49.0], &[611.0, 1122.0]),
    ] {
        check(&operation, true, accept, expected, 1e-3);
        check_round_trip(&operation, accept, 1e-3);
    }
}

#[test]
fn affine_without_an_inverse() {
    for definition in [
        "+proj=affine +s11=0 +s22=0 +s23=0",
        "+proj=affine +tscale=0",
    ] {
        let operation = create(definition);
        assert!(!operation.has_inverse(), "{definition}");
        let result = operation.inverse(Coord::default());
        assert_eq!(result, Err(TransformError::NoInverse));
    }
    let typed = Affine::new([0.0; 3], 0.0, [[0.0; 3]; 3], 1.0);
    assert!(!typed.has_inverse());
}

// PROJ/test/gie/4D-API_cs2cs-style.gie and more_builtins.gie, pipelines with
// affine steps

#[test]
fn affine_steps_of_pipelines() {
    for (definition, forward, inverse) in [
        ("xoff=1 +yoff=1 +omit_inv", [3.0, 50.0], [2.0, 49.0]),
        ("xoff=1 +yoff=1 +omit_fwd", [2.0, 49.0], [1.0, 48.0]),
    ] {
        let operation = create(&format!("+proj=pipeline +step +proj=affine +{definition}"));
        check(&operation, true, &[2.0, 49.0, 0.0, 0.0], &forward, 1e-9);
        check(&operation, false, &[2.0, 49.0, 0.0, 0.0], &inverse, 1e-9);
    }
    for (definition, forward, inverse) in [
        ("xoff=1 +yoff=1 +omit_inv", [1.0, 48.0], [2.0, 49.0]),
        ("xoff=1 +yoff=1 +omit_fwd", [2.0, 49.0], [3.0, 50.0]),
    ] {
        let operation = create(&format!(
            "+proj=pipeline +step +inv +proj=affine +{definition}"
        ));
        check(&operation, true, &[2.0, 49.0, 0.0, 0.0], &forward, 1e-9);
        check(&operation, false, &[2.0, 49.0, 0.0, 0.0], &inverse, 1e-9);
    }
    let sum = create("proj=pipeline step proj=affine s11=1 s12=1 s13=1 s22=0 s33=0 omit_fwd inv");
    check(&sum, false, &[1.0, 2.0, 3.0], &[6.0, 0.0, 0.0], 1e-9);
    let error = error("proj=pipeline step proj=affine s11=1 s12=1 s13=1 s22=0 s33=0 omit_inv inv");
    assert_eq!(error.upstream_code(), 4098);
}

#[test]
fn a_shift_in_space_that_keeps_the_height() {
    let operation = create(
        "+proj=pipeline +ellps=GRS80 +step +proj=push +v_3 +step +proj=cart \
         +step +proj=affine +xoff=1000 +yoff=2000 +xoff=3000 +step +proj=cart +inv \
         +step +proj=pop +v_3",
    );
    let accept = [12.0, 56.0, 0.0];
    // 50 cm.
    check(
        &operation,
        true,
        &accept,
        &[12.028_011_287_7, 55.989_618_741_3, 0.0],
        5e-6,
    );
    check_round_trip(&operation, &accept, 5e-6);
}

// PROJ/test/gie/more_builtins.gie, vertoffset

#[test]
fn vertical_offset_and_slope() {
    let operation = create(
        "+proj=vertoffset +lat_0=46.9166666666666666 +lon_0=8.183333333333334 +dh=-0.245 \
         +slope_lat=-0.210 +slope_lon=-0.032 +ellps=GRS80",
    );
    let accept = [9.666_666_666_666_666, 47.333_333_333_333_336, 473.0];
    check(&operation, true, &accept, &accept[..2], MILLIMETRE);
    assert!((transform(&operation, true, &accept).z - 472.690).abs() < 1e-3);
    check_round_trip(&operation, &accept, MILLIMETRE);
}

proptest! {
    #[test]
    fn helmert_round_trips(
        x in -7e6..7e6_f64,
        y in -7e6..7e6_f64,
        z in -7e6..7e6_f64,
        t in 1990.0..2040.0_f64,
    ) {
        let values = SevenParameters {
            translation: [100.0, -200.0, 300.0],
            rotation: [1e-5, -2e-5, 3e-5],
            scale: 5.0,
        };
        let rates = SevenParameters {
            translation: [0.01, 0.02, 0.03],
            rotation: [1e-9, 2e-9, 3e-9],
            scale: 0.001,
        };
        for convention in [RotationConvention::PositionVector, RotationConvention::CoordinateFrame] {
            // The exact matrix is a rotation, so its transpose is the inverse.
            let helmert = Helmert::new(values, convention)
                .exact()
                .with_rates(rates, 0.0, 2000.0);
            let badekas = Helmert::molodensky_badekas(values, [1e6, 2e6, 3e6], convention).exact();
            for kernel in [helmert, badekas] {
                let input = Coord::new(x, y, z, t);
                let back = kernel.inverse(kernel.forward(input).unwrap()).unwrap();
                prop_assert!((back.x - x).abs() < 1e-6 && (back.y - y).abs() < 1e-6);
                prop_assert!((back.z - z).abs() < 1e-6 && back.t == t);
            }
        }
    }

    #[test]
    fn affine_and_offset_round_trips(x in -1e6..1e6_f64, y in -1e6..1e6_f64, z in -1e4..1e4_f64) {
        for definition in [AFFINE, "proj=geogoffset dlon=10 dlat=20 dh=30"] {
            let operation = create(definition);
            let (x, y) = if definition == AFFINE { (x, y) } else { (x * 1e-6, y * 1e-6) };
            let input = Coord::new(x, y, z, 7.0);
            let back = operation.inverse(operation.forward(input).unwrap()).unwrap();
            prop_assert!((back.x - x).abs() < 1e-6 && (back.y - y).abs() < 1e-6);
            prop_assert!((back.z - z).abs() < 1e-6 && (back.t - 7.0).abs() < 1e-12);
        }
    }

    #[test]
    fn vertical_offset_round_trips(
        longitude in -3.0..3.0_f64,
        latitude in -1.5..1.5_f64,
        height in -1e4..1e4_f64,
    ) {
        let operation = create("proj=vertoffset lat_0=30 lon_0=20 dh=5 slope_lat=1 slope_lon=-2");
        let input = Coord::new(longitude, latitude, height, 7.0);
        let back = operation.inverse(operation.forward(input).unwrap()).unwrap();
        prop_assert!((back.x - longitude).abs() < 1e-12 && (back.y - latitude).abs() < 1e-15);
        prop_assert!((back.z - height).abs() < 1e-9);
    }
}
