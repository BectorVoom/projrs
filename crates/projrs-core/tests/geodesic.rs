//! Tests for the geodesic solvers. Expected values come from upstream.

// Upstream: PROJ/src/tests/geodtest.c

#![allow(clippy::panic, clippy::unwrap_used)]
// Expected values below copy upstream's digits one by one,
// including digits past what f64 can hold.
#![allow(clippy::excessive_precision)]

use projrs_core::geodesic::{Caps, GenFlags, Geodesic, GeodesicLine};

const WGS84_A: f64 = 6_378_137.0;
const WGS84_F: f64 = 1.0 / 298.257_223_563;

fn wgs84() -> Geodesic {
    Geodesic::new(WGS84_A, WGS84_F)
}

fn close(actual: f64, expected: f64, tolerance: f64) {
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} != {expected} +/- {tolerance}"
    );
}

fn check_nan(value: f64) {
    assert!(value.is_nan(), "{value} is not NaN");
}

/// The shared upstream table: latitudes, longitudes, azimuths, distance, arc,
/// reduced length, scales, and area.
const CASES: [[f64; 12]; 20] = [
    [
        35.60777,
        -139.44815,
        111.098748429560326,
        -11.17491,
        -69.95921,
        129.289270889708762,
        8_935_244.5604818305,
        80.50729714281974,
        6_273_170.2055303837,
        0.16606318447386067,
        0.16479116945612937,
        12_841_384_694_976.432,
    ],
    [
        55.52454,
        106.05087,
        22.020059880982801,
        77.03196,
        197.18234,
        109.112041110671519,
        4_105_086.1713924406,
        36.892740690445894,
        3_828_869.3344387607,
        0.80076349608092607,
        0.80101006984201008,
        61_674_961_290_615.615,
    ],
    [
        -21.97856,
        142.59065,
        -32.44456876433189,
        41.84138,
        98.56635,
        -41.84359951440466,
        8_394_328.894657671,
        75.62930491011522,
        6_161_154.5773110616,
        0.24816339233950381,
        0.24930251203627892,
        -6_637_997_720_646.717,
    ],
    [
        -66.99028,
        112.2363,
        173.73491240878403,
        -12.70631,
        285.90344,
        2.512956620913668,
        11_150_344.2312080241,
        100.278634181155759,
        6_289_939.5670446687,
        -0.17199490274700385,
        -0.17722569526345708,
        -121_287_239_862_139.744,
    ],
    [
        -17.42761,
        173.34268,
        -159.033557661192928,
        -15.84784,
        5.93557,
        -20.787484651536988,
        16_076_603.1631180673,
        144.640108810286253,
        3_732_902.1583877189,
        -0.81273638700070476,
        -0.81299800519154474,
        97_825_992_354_058.708,
    ],
    [
        32.84994,
        48.28919,
        150.492927788121982,
        -56.28556,
        202.29132,
        48.113449399816759,
        16_727_068.9438164461,
        150.565799985466607,
        3_147_838.1910180939,
        -0.87334918086923126,
        -0.86505036767110637,
        -72_445_258_525_585.01,
    ],
    [
        6.96833,
        52.74123,
        92.581585386317712,
        -7.39675,
        206.17291,
        90.721692165923907,
        17_102_477.2496958388,
        154.147366239113561,
        2_772_035.6169917581,
        -0.89991282520302447,
        -0.89986892177110739,
        -1_311_796_973_197.995,
    ],
    [
        -50.56724,
        -16.30485,
        -105.439679907590164,
        -33.56571,
        -94.97412,
        -47.348547835650331,
        6_455_670.5118668696,
        58.083719495371259,
        5_409_150.7979815838,
        0.53053508035997263,
        0.52988722644436602,
        41_071_447_902_810.047,
    ],
    [
        -58.93002,
        -8.90775,
        140.965397902500679,
        -8.91104,
        133.13503,
        19.255429433416599,
        11_756_066.0219864627,
        105.755691241406877,
        6_151_101.2270708536,
        -0.26548622269867183,
        -0.27068483874510741,
        -86_143_460_552_774.735,
    ],
    [
        -68.82867,
        -74.28391,
        93.774347763114881,
        -50.63005,
        -8.36685,
        34.65564085411343,
        3_956_936.926063544,
        35.572254987389284,
        3_708_890.9544062657,
        0.81443963736383502,
        0.81420859815358342,
        -41_845_309_450_093.787,
    ],
    [
        -10.62672,
        -32.0898,
        -86.426713286747751,
        5.883,
        -134.31681,
        -80.473780971034875,
        11_470_869.3864563009,
        103.387395634504061,
        6_184_411.6622659713,
        -0.23138683500430237,
        -0.23155097622286792,
        4_198_803_992_123.548,
    ],
    [
        -21.76221,
        166.90563,
        29.319421206936428,
        48.72884,
        213.97627,
        43.508671946410168,
        9_098_627.3986554915,
        81.963476716121964,
        6_299_240.9166992283,
        0.13965943368590333,
        0.14152969707656796,
        10_024_709_850_277.476,
    ],
    [
        -19.79938,
        -174.47484,
        71.167275780171533,
        -11.99349,
        -154.35109,
        65.589099775199228,
        2_319_004.8601169389,
        20.896611684802389,
        2_267_960.8703918325,
        0.93427001867125849,
        0.93424887135032789,
        -3_935_477_535_005.785,
    ],
    [
        -11.95887,
        -116.94513,
        92.712619830452549,
        4.57352,
        7.16501,
        78.64960934409585,
        13_834_722.5801401374,
        124.688684161089762,
        5_228_093.177931598,
        -0.56879356755666463,
        -0.56918731952397221,
        -9_919_582_785_894.853,
    ],
    [
        -87.85331,
        85.66836,
        -65.120313040242748,
        66.48646,
        16.09921,
        -4.888658719272296,
        17_286_615.3147144645,
        155.58592449699137,
        2_635_887.4729110181,
        -0.90697975771398578,
        -0.91095608883042767,
        42_667_211_366_919.534,
    ],
    [
        1.74708,
        128.32011,
        -101.584843631173858,
        -11.16617,
        11.87109,
        -86.325793296437476,
        12_942_901.1241347408,
        116.650512484301857,
        5_682_744.8413270572,
        -0.44857868222697644,
        -0.44824490340007729,
        10_763_055_294_345.653,
    ],
    [
        -25.72959,
        -144.90758,
        -153.647468693117198,
        -57.70581,
        -269.17879,
        -48.343983158876487,
        9_413_446.7452453107,
        84.664533838404295,
        6_356_176.6898881281,
        0.09492245755254703,
        0.09737058264766572,
        74_515_122_850_712.444,
    ],
    [
        -41.22777,
        122.32875,
        14.285113402275739,
        -7.57291,
        130.37946,
        10.805303085187369,
        3_812_686.035106021,
        34.34330804743883,
        3_588_703.8812128856,
        0.82605222593217889,
        0.82572158200920196,
        -2_456_961_531_057.857,
    ],
    [
        11.01307,
        138.25278,
        79.43682622782374,
        6.62726,
        247.05981,
        103.708090215522657,
        11_911_190.819018408,
        107.341669954114577,
        6_070_904.722786735,
        -0.29767608923657404,
        -0.29785143390252321,
        17_121_631_423_099.696,
    ],
    [
        -29.47124,
        95.14681,
        -163.779130441688382,
        -27.46601,
        -69.15955,
        -15.909335945554969,
        13_487_015.8381145492,
        121.294026715742277,
        5_481_428.9945736388,
        -0.51527225545373252,
        -0.51556587964721788,
        104_679_964_020_340.318,
    ],
];

#[test]
fn new_builds_a_solver() {
    let geodesic = wgs84();
    assert_eq!(geodesic.semi_major(), WGS84_A);
    assert_eq!(geodesic.flattening(), WGS84_F);
    let sphere = Geodesic::new(6_400_000.0, 0.0);
    assert_eq!(sphere.semi_major(), 6_400_000.0);
    assert_eq!(sphere.flattening(), 0.0);
}

#[test]
fn inverse_matches_the_table() {
    let geodesic = wgs84();
    for case in CASES {
        let result = geodesic.gen_inverse(case[0], case[1], case[3], case[4]);
        close(result.azimuth1, case[2], 1e-13);
        close(result.azimuth2, case[5], 1e-13);
        close(result.distance, case[6], 1e-8);
        close(result.arc, case[7], 1e-13);
        close(result.reduced_length, case[8], 1e-8);
        close(result.scale12, case[9], 1e-15);
        close(result.scale21, case[10], 1e-15);
        close(result.area, case[11], 0.1);
    }
}

#[test]
fn direct_matches_the_table() {
    let geodesic = wgs84();
    for case in CASES {
        let result = geodesic.gen_direct(case[0], case[1], case[2], GenFlags::LONG_UNROLL, case[6]);
        close(result.latitude, case[3], 1e-13);
        close(result.longitude, case[4], 1e-13);
        close(result.azimuth, case[5], 1e-13);
        close(result.distance, case[6], 0.0);
        close(result.arc, case[7], 1e-13);
        close(result.reduced_length, case[8], 1e-8);
        close(result.scale12, case[9], 1e-15);
        close(result.scale21, case[10], 1e-15);
        close(result.area, case[11], 0.1);
    }
}

#[test]
fn arc_direct_matches_the_table() {
    let geodesic = wgs84();
    for case in CASES {
        let result = geodesic.gen_direct(
            case[0],
            case[1],
            case[2],
            GenFlags::ARC_MODE | GenFlags::LONG_UNROLL,
            case[7],
        );
        close(result.latitude, case[3], 1e-13);
        close(result.longitude, case[4], 1e-13);
        close(result.azimuth, case[5], 1e-13);
        close(result.distance, case[6], 1e-8);
        close(result.arc, case[7], 0.0);
        close(result.reduced_length, case[8], 1e-8);
        close(result.scale12, case[9], 1e-15);
        close(result.scale21, case[10], 1e-15);
        close(result.area, case[11], 0.1);
    }
}

#[test]
fn inverse_finds_jfk_to_paris() {
    let result = wgs84().inverse(40.6, -73.8, 49.01666667, 2.55);
    close(result.azimuth1, 53.47022, 0.5e-5);
    close(result.azimuth2, 111.59367, 0.5e-5);
    close(result.distance, 5_853_226.0, 0.5);
}

#[test]
fn direct_finds_paris_from_jfk() {
    let result = wgs84().direct(40.63972222, -73.77888889, 53.5, 5_850_000.0);
    close(result.latitude, 49.01467, 0.5e-5);
    close(result.longitude, 2.56106, 0.5e-5);
    close(result.azimuth, 111.62947, 0.5e-5);
}

#[test]
fn inverse_handles_antipodal_prolate() {
    let geodesic = Geodesic::new(6_400_000.0, -1.0 / 150.0);
    let first = geodesic.inverse(0.07476, 0.0, -0.07476, 180.0);
    close(first.azimuth1, 90.00078, 0.5e-5);
    close(first.azimuth2, 90.00078, 0.5e-5);
    close(first.distance, 20_106_193.0, 0.5);
    let second = geodesic.inverse(0.1, 0.0, -0.1, 180.0);
    close(second.azimuth1, 90.00105, 0.5e-5);
    close(second.azimuth2, 90.00105, 0.5e-5);
    close(second.distance, 20_106_193.0, 0.5);
}

#[test]
fn inverse_measures_a_short_line() {
    let result = wgs84().inverse(36.493349428792, 0.0, 36.49334942879201, 0.0000008);
    close(result.distance, 0.072, 0.5e-3);
}

#[test]
fn direct_handles_a_polar_start() {
    let result = wgs84().direct(0.01777745589997, 30.0, 0.0, 10_000_000.0);
    close(result.latitude, 90.0, 0.5e-5);
    if result.longitude < 0.0 {
        close(result.longitude, -150.0, 0.5e-5);
        close(result.azimuth.abs(), 180.0, 0.5e-5);
    } else {
        close(result.longitude, 30.0, 0.5e-5);
        close(result.azimuth, 0.0, 0.5e-5);
    }
}

#[test]
fn inverse_avoids_volatile_rounding() {
    let geodesic = wgs84();
    let first = geodesic.inverse(88.202499451857, 0.0, -88.202499451857, 179.981022032986);
    close(first.distance, 20_003_898.214, 0.5e-3);
    let second = geodesic.inverse(89.262080389218, 0.0, -89.262080389218, 179.992207775775);
    close(second.distance, 20_003_925.854, 0.5e-3);
    let third = geodesic.inverse(89.333123580033, 0.0, -89.333123580033, 179.992958123601);
    close(third.distance, 20_003_926.881, 0.5e-3);
}

#[test]
fn inverse_handles_near_antipodal() {
    let result = wgs84().inverse(56.320923501171, 0.0, -56.320923501171, 179.664747671772);
    close(result.distance, 19_993_558.287, 0.5e-3);
}

#[test]
fn inverse_matches_visual_studio_case() {
    let result = wgs84().inverse(52.784459512564, 0.0, -52.784459512564, 179.634407464944);
    close(result.distance, 19_991_596.095, 0.5e-3);
}

#[test]
fn inverse_matches_pole_mirror_case() {
    let result = wgs84().inverse(48.522876735459, 0.0, -48.52287673545899, 179.599720456223);
    close(result.distance, 19_989_144.774, 0.5e-3);
}

#[test]
fn inverse_handles_extreme_shapes() {
    let geodesic = Geodesic::new(89.8, -1.83);
    let result = geodesic.inverse(0.0, 0.0, -10.0, 160.0);
    close(result.azimuth1, 120.27, 1e-2);
    close(result.azimuth2, 105.15, 1e-2);
    close(result.distance, 266.7, 1e-1);
}

#[test]
fn inverse_rejects_nan_longitude() {
    let result = wgs84().inverse(0.0, 0.0, 1.0, f64::NAN);
    check_nan(result.azimuth1);
    check_nan(result.azimuth2);
    check_nan(result.distance);
}

#[test]
fn direct_reports_prolate_area() {
    let geodesic = Geodesic::new(6_400_000.0, -1.0 / 150.0);
    let result = geodesic.gen_direct(1.0, 2.0, 3.0, GenFlags::NONE, 4.0);
    close(result.area, 23_700.0, 0.5);
}

#[test]
fn inverse_reports_sphere_area() {
    let geodesic = Geodesic::new(6_400_000.0, 0.0);
    let result = geodesic.gen_inverse(1.0, 2.0, 3.0, 4.0);
    close(result.area, 49_911_046_115.0, 0.5);
}

#[test]
fn direct_checks_arc_for_eccentric_shapes() {
    let geodesic = Geodesic::new(6_400_000.0, 0.1);
    let result = geodesic.gen_direct(1.0, 2.0, 10.0, GenFlags::NONE, 5_000_000.0);
    close(result.arc, 48.55570690, 0.5e-8);
}

#[test]
fn inverse_handles_meridian_symmetry() {
    let geodesic = wgs84();
    let cases = [
        (0.0, 0.0, 0.0, 179.0, 90.0, 90.0, 19_926_189.0),
        (0.0, 0.0, 0.0, 179.5, 55.96650, 124.03350, 19_980_862.0),
        (0.0, 0.0, 0.0, 180.0, 0.0, 180.0, 20_003_931.0),
        (0.0, 0.0, 1.0, 180.0, 0.0, 180.0, 19_893_357.0),
    ];
    for (lat1, lon1, lat2, lon2, azi1, azi2, s12) in cases {
        let result = geodesic.inverse(lat1, lon1, lat2, lon2);
        close(result.azimuth1, azi1, 0.5e-5);
        close(result.azimuth2.abs(), azi2, 0.5e-5);
        close(result.distance, s12, 0.5);
    }
    let sphere = Geodesic::new(6_400_000.0, 0.0);
    let cases = [
        (0.0, 0.0, 0.0, 179.0, 90.0, 90.0, 19_994_492.0),
        (0.0, 0.0, 0.0, 180.0, 0.0, 180.0, 20_106_193.0),
        (0.0, 0.0, 1.0, 180.0, 0.0, 180.0, 19_994_492.0),
    ];
    for (lat1, lon1, lat2, lon2, azi1, azi2, s12) in cases {
        let result = sphere.inverse(lat1, lon1, lat2, lon2);
        close(result.azimuth1, azi1, 0.5e-5);
        close(result.azimuth2.abs(), azi2, 0.5e-5);
        close(result.distance, s12, 0.5);
    }
    let prolate = Geodesic::new(6_400_000.0, -1.0 / 300.0);
    let cases = [
        (0.0, 0.0, 0.0, 179.0, 90.0, 90.0, 19_994_492.0),
        (0.0, 0.0, 0.0, 180.0, 90.0, 90.0, 20_106_193.0),
        (0.0, 0.0, 0.5, 180.0, 33.02493, 146.97364, 20_082_617.0),
        (0.0, 0.0, 1.0, 180.0, 0.0, 180.0, 20_027_270.0),
    ];
    for (lat1, lon1, lat2, lon2, azi1, azi2, s12) in cases {
        let result = prolate.inverse(lat1, lon1, lat2, lon2);
        close(result.azimuth1, azi1, 0.5e-5);
        close(result.azimuth2.abs(), azi2, 0.5e-5);
        close(result.distance, s12, 0.5);
    }
}

#[test]
fn inverse_rejects_nan_latitude() {
    let geodesic = wgs84();
    let first = geodesic.inverse(f64::NAN, 0.0, 0.0, 90.0);
    check_nan(first.azimuth1);
    check_nan(first.azimuth2);
    check_nan(first.distance);
    let second = geodesic.inverse(f64::NAN, 0.0, 90.0, 9.0);
    check_nan(second.azimuth1);
    check_nan(second.azimuth2);
    check_nan(second.distance);
    let third = geodesic.inverse(0.0, 0.0, f64::NAN, 90.0);
    check_nan(third.azimuth1);
    check_nan(third.azimuth2);
    check_nan(third.distance);
}

#[test]
fn inverse_handles_close_antipodal_longitudes() {
    let result = wgs84().inverse(5.0, 0.00000000000001, 10.0, 180.0);
    close(result.azimuth1, 0.000000000000035, 1.5e-14);
    close(result.azimuth2, 179.99999999999996, 1.5e-14);
    close(result.distance, 18_345_191.174332713, 5e-9);
}

#[test]
fn inverse_reports_short_segment_scales() {
    let geodesic = wgs84();
    let full = geodesic.gen_inverse(54.1589, 15.3872, 54.1591, 15.3877);
    close(full.azimuth1, 55.723110355, 5e-9);
    close(full.azimuth2, 55.723515675, 5e-9);
    close(full.distance, 39.527686385, 5e-9);
    close(full.arc, 0.000355495, 5e-9);
    close(full.reduced_length, 39.527686385, 5e-9);
    close(full.scale12, 0.999999995, 5e-9);
    close(full.scale21, 0.999999995, 5e-9);
    close(full.area, 286_698_586.301_97, 5e-4);
}

#[test]
fn inverse_crosses_wellington_to_salamanca() {
    let result = wgs84().inverse(
        -(41.0 + 19.0 / 60.0),
        174.0 + 49.0 / 60.0,
        40.0 + 58.0 / 60.0,
        -(5.0 + 30.0 / 60.0),
    );
    close(result.azimuth1, 160.39137649664, 0.5e-11);
    close(result.azimuth2, 19.50042925176, 0.5e-11);
    close(result.distance, 19_960_543.857179, 0.5e-6);
}

#[test]
fn inverse_converges_where_vincenty_fails() {
    let result = wgs84().inverse(27.2, 0.0, -27.1, 179.5);
    close(result.azimuth1, 45.82468716758, 0.5e-11);
    close(result.azimuth2, 134.22776532670, 0.5e-11);
    close(result.distance, 19_974_354.765767, 0.5e-6);
}

#[test]
fn inverse_covers_scales_and_zero_lengths() {
    let geodesic = wgs84();
    let quarter = geodesic.gen_inverse(0.0, 0.0, 0.0, 90.0);
    close(quarter.scale12, -0.00528427534, 0.5e-10);
    close(quarter.scale21, -0.00528427534, 0.5e-10);

    let tiny = geodesic.gen_inverse(0.0, 0.0, 1e-6, 1e-6);
    close(tiny.scale12, 1.0, 0.5e-10);
    close(tiny.scale21, 1.0, 0.5e-10);

    let same = geodesic.gen_inverse(20.001, 0.0, 20.001, 0.0);
    close(same.arc, 0.0, 1e-13);
    close(same.distance, 0.0, 1e-8);
    close(same.azimuth1, 180.0, 1e-13);
    close(same.azimuth2, 180.0, 1e-13);
    close(same.reduced_length, 0.0, 1e-8);
    close(same.scale12, 1.0, 1e-15);
    close(same.scale21, 1.0, 1e-15);
    close(same.area, 0.0, 1e-10);
    assert!((1.0 / same.arc).is_sign_positive());
    assert!((1.0 / same.distance).is_sign_positive());
    assert!((1.0 / same.reduced_length).is_sign_positive());

    let pole = geodesic.gen_inverse(90.0, 0.0, 90.0, 180.0);
    close(pole.arc, 0.0, 1e-13);
    close(pole.distance, 0.0, 1e-8);
    close(pole.azimuth1, 0.0, 1e-13);
    close(pole.azimuth2, 180.0, 1e-13);
    close(pole.reduced_length, 0.0, 1e-8);
    close(pole.scale12, 1.0, 1e-15);
    close(pole.scale21, 1.0, 1e-15);
    close(pole.area, 127_516_405_431_022.0, 0.5);

    let line = GeodesicLine::new(&geodesic, 1.0, 2.0, 90.0, Caps::LATITUDE);
    let blocked = line.gen_position(GenFlags::NONE, 1000.0);
    check_nan(blocked.arc);
}

#[test]
fn direct_rejects_infinite_input() {
    let geodesic = wgs84();
    let zero = geodesic.direct(0.0, 0.0, 90.0, 0.0);
    let inf = 1.0 / zero.latitude;
    let bad = geodesic.direct(0.0, 0.0, 90.0, inf);
    check_nan(bad.latitude);
    check_nan(bad.longitude);
    check_nan(bad.azimuth);
    let bad = geodesic.direct(0.0, 0.0, 90.0, f64::NAN);
    check_nan(bad.latitude);
    check_nan(bad.longitude);
    check_nan(bad.azimuth);
    let bad = geodesic.direct(0.0, 0.0, f64::INFINITY, 1000.0);
    check_nan(bad.latitude);
    check_nan(bad.longitude);
    check_nan(bad.azimuth);
    let bad = geodesic.direct(0.0, 0.0, f64::NAN, 1000.0);
    check_nan(bad.latitude);
    check_nan(bad.longitude);
    check_nan(bad.azimuth);
    let east = geodesic.direct(0.0, f64::INFINITY, 90.0, 1000.0);
    assert_eq!(east.latitude, 0.0);
    check_nan(east.longitude);
    assert_eq!(east.azimuth, 90.0);
    let east = geodesic.direct(0.0, f64::NAN, 90.0, 1000.0);
    assert_eq!(east.latitude, 0.0);
    check_nan(east.longitude);
    assert_eq!(east.azimuth, 90.0);
    let bad = geodesic.direct(f64::INFINITY, 0.0, 90.0, 1000.0);
    check_nan(bad.latitude);
    check_nan(bad.longitude);
    check_nan(bad.azimuth);
    let bad = geodesic.direct(f64::NAN, 0.0, 90.0, 1000.0);
    check_nan(bad.latitude);
    check_nan(bad.longitude);
    check_nan(bad.azimuth);
}

#[test]
fn inverse_keeps_monotone_hypot() {
    let result = wgs84().inverse(37.757540000000006, -122.47018, 37.75754, -122.470177);
    close(result.azimuth1, 89.99999923, 1e-7);
    close(result.azimuth2, 90.00000106, 1e-7);
    close(result.distance, 0.264, 0.5e-3);
}

#[test]
fn inverse_handles_large_rounding_case() {
    let geodesic = Geodesic::new(6_378_137.0, 1.0 / 298.257222101);
    let result = geodesic.gen_inverse(0.0, 0.0, 60.0832522871723, 89.8492185074635);
    close(result.area, 42_426_932_221_845.0, 0.5);
}

#[test]
fn inverse_rounds_half_turn_consistently() {
    let result = wgs84().inverse(45.0, 0.0, -45.0, 179.572719);
    close(result.azimuth1, 90.00000028, 1e-8);
    close(result.azimuth2, 90.00000028, 1e-8);
    close(result.distance, 19_987_083.007, 0.5e-3);
}

#[test]
fn inverse_handles_strong_prolate() {
    let geodesic = Geodesic::new(1_000_000.0, -3.0);
    let result = geodesic.inverse(30.0, 0.0, 30.0, 180.0);
    close(result.azimuth1, 22.368806, 1.0);
    close(result.azimuth2, 157.631194, 1.0);
    close(result.distance, 1_074_081.6, 1e3);
}
