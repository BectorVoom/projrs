//! `unitconvert`, `topocentric`, and `geoc`, with the values of upstream's
//! tests.

// Upstream's values are kept as written.
#![allow(
    clippy::unwrap_used,
    clippy::excessive_precision,
    clippy::inconsistent_digit_grouping
)]

mod gie_points;

use gie_points::{check, check_round_trip, create, error, point, transform};
use projrs_core::{Coord, Ellipsoid, IoUnits, Operation, TransformError};
use projrs_ops::OperationError;
use projrs_ops::conversion::{TimeUnit, Topocentric, UnitConvert};
use projrs_ops::{Kernel, ProjOperation};
use proptest::prelude::*;

/// About 1 mm on the ground, in degrees.
const MILLIMETRE: f64 = 1e-8;

// PROJ/test/gie/unitconvert.gie

#[test]
fn units_of_lengths_and_numbers() {
    let operation = create("proj=unitconvert xy_in=m xy_out=dm z_in=cm z_out=mm");
    check(
        &operation,
        true,
        &[55.25, 23.23, 45.5],
        &[552.5, 232.3, 455.0],
        0.1,
    );
    let operation = create("proj=unitconvert +xy_in=m +xy_out=m +z_in=m +z_out=m");
    check(
        &operation,
        true,
        &[12.3, 45.6, 7.89],
        &[12.3, 45.6, 7.89],
        0.1,
    );
    let operation = create("proj=unitconvert xy_in=dm xy_out=dm");
    check(&operation, true, &[1.0; 4], &[1.0; 4], 0.1);
    let operation = create("proj=unitconvert xy_in=2.0 xy_out=4.0");
    check(&operation, true, &[1.0; 4], &[0.5, 0.5, 1.0, 1.0], 0.1);
}

#[test]
fn units_of_angles() {
    let operation = create("proj=unitconvert xy_in=deg xy_out=rad");
    assert_eq!(operation.input_units(), IoUnits::Degrees);
    assert_eq!(operation.output_units(), IoUnits::Radians);
    check(&operation, true, &[1.0; 4], &[1.0; 4], 1e-7);
    let operation = create("proj=unitconvert xy_in=grad xy_out=deg");
    check(
        &operation,
        true,
        &[50.0, 50.0, 1.0, 1.0],
        &[45.0, 45.0, 1.0, 1.0],
        1e-12,
    );
}

#[test]
fn wrong_units_are_errors() {
    for definition in [
        "proj=unitconvert xy_in=m xy_out=rad",
        "proj=unitconvert z_in=rad z_out=m",
        "proj=unitconvert xy_in=0",
        "proj=unitconvert xy_out=0",
        "proj=unitconvert xy_in=1e400",
        "proj=unitconvert xy_out=1e400",
        "proj=unitconvert z_in=0",
        "proj=unitconvert z_out=0",
        "proj=unitconvert z_in=1e400",
        "proj=unitconvert z_out=1e400",
        "proj=unitconvert xy_in=furlong",
        "proj=unitconvert t_in=julian",
        "proj=unitconvert t_out=julian",
    ] {
        assert_eq!(error(definition).upstream_code(), 1027, "{definition}");
    }
}

// PROJ/test/unit/gie_self_tests.cpp, unitconvert_selftest

#[test]
fn times_go_forward_and_back() {
    for (units, input, expected) in [
        ("t_in=decimalyear +t_out=decimalyear", 2004.25, 2004.25),
        ("t_in=gps_week +t_out=gps_week", 1782.0, 1782.0),
        ("t_in=mjd +t_out=mjd", 57390.0, 57390.0),
        ("t_in=gps_week +t_out=decimalyear", 1877.71428, 2016.0),
        ("t_in=yyyymmdd +t_out=yyyymmdd", 20_170_131.0, 20_170_131.0),
    ] {
        let operation = create(&format!("+proj=unitconvert +{units}"));
        let output = transform(&operation, true, &[0.0, 0.0, 0.0, input]);
        assert!((output.t - expected).abs() <= 1e-6, "{units}: {output:?}");
        let back = transform(&operation, false, &[0.0, 0.0, 0.0, output.t]);
        assert!((back.t - input).abs() <= 1e-6, "{units}: {back:?}");
    }
}

// PROJ/test/unit/gie_self_tests.cpp, unitconvert_selftest_date

#[test]
fn dates_and_decimal_years() {
    let operation = create("+proj=unitconvert +t_in=decimalyear +t_out=yyyymmdd");
    for (input, expected) in [
        (2022.0027, 20_220_102.0),
        (1990.0, 19_900_101.0),
        (2004.1612, 20_040_229.0),
        (1899.999, 19_000_101.0),
    ] {
        check(
            &operation,
            true,
            &[0.0, 0.0, 0.0, input],
            &[0.0, 0.0, 0.0, expected],
            1e-6,
        );
    }
    let operation = create("+proj=unitconvert +t_in=yyyymmdd +t_out=decimalyear");
    for (input, expected) in [
        (20_220_102.0, 2022.002_739_7),
        (19_900_101.0, 1990.0),
        (20_040_229.0, 2004.161_202_2),
        (18_991_231.0, 1899.997_260_3),
    ] {
        check(
            &operation,
            true,
            &[0.0, 0.0, 0.0, input],
            &[0.0, 0.0, 0.0, expected],
            1e-6,
        );
    }
}

#[test]
fn unusual_times() {
    let time = |definition: &str, t: f64| {
        create(definition)
            .forward(Coord::new(0.0, 0.0, 0.0, t))
            .map(|coord| coord.t)
    };
    let from_year = "proj=unitconvert t_in=decimalyear";
    // Outside ±10000 upstream gives 0.
    assert_eq!(time(from_year, 10_001.0), Ok(0.0));
    assert_eq!(time(from_year, f64::INFINITY), Ok(0.0));
    let invalid = Err(TransformError::InvalidCoordinate);
    assert_eq!(
        time("proj=unitconvert t_out=decimalyear", f64::INFINITY),
        invalid
    );
    assert_eq!(time("proj=unitconvert t_out=yyyymmdd", -1.0), invalid);
    assert_eq!(
        time("proj=unitconvert t_in=yyyymmdd", f64::INFINITY),
        invalid
    );
    // As upstream, which counts without a sign here.
    assert_eq!(
        time("proj=unitconvert t_out=yyyymmdd", 0.0),
        Ok(18_580_421.0)
    );
    // A month or day that is too large counts as the last one.
    let to_date = "proj=unitconvert t_in=yyyymmdd t_out=yyyymmdd";
    assert_eq!(time(to_date, 20_201_340.0), Ok(20_201_231.0));
}

// PROJ/test/gie/builtins.gie, topocentric

#[test]
fn topocentric_of_a_geocentric_origin() {
    let operation = create(
        "+proj=topocentric +ellps=WGS84 +X_0=3652755.3058 +Y_0=319574.6799 +Z_0=5201547.3536",
    );
    let accept = [3_771_793.968, 140_253.342, 5_124_304.349];
    check(
        &operation,
        true,
        &accept,
        &[-189_013.869, -128_642.040, -4220.171],
        1e-3,
    );
    check_round_trip(&operation, &accept, 1e-3);
}

#[test]
fn topocentric_of_a_geographic_origin() {
    let operation = create(
        "+proj=pipeline +step +proj=cart +ellps=WGS84 \
         +step +proj=topocentric +ellps=WGS84 +lon_0=5 +lat_0=55 +h_0=200",
    );
    let accept = [2.12955, 53.809_394_444_444_44, 73.0];
    check(
        &operation,
        true,
        &accept,
        &[-189_013.869, -128_642.040, -4220.171],
        1e-3,
    );
    check_round_trip(&operation, &accept, MILLIMETRE);
}

#[test]
fn topocentric_errors() {
    for (definition, code) in [
        ("+proj=topocentric +ellps=WGS84", 1026),
        ("+proj=topocentric +ellps=WGS84 +X_0=0 +Y_0=0", 1026),
        ("+proj=topocentric +ellps=WGS84 +X_0=0 +Z_0=0", 1026),
        ("+proj=topocentric +ellps=WGS84 +lon_0=0", 1026),
        ("+proj=topocentric +ellps=WGS84 +X_0=0 +lon_0=0", 1028),
    ] {
        assert_eq!(error(definition).upstream_code(), code, "{definition}");
    }
    let far = create("+proj=topocentric +lon_0=1000 +lat_0=0");
    let result = far.forward(point(&[6_378_137.0])).unwrap();
    assert!(!result.x.is_finite() && !result.y.is_finite());
}

// PROJ/test/gie/more_builtins.gie, geoc

#[test]
fn geocentric_latitude() {
    let operation = create("proj=geoc ellps=GRS80");
    let accept = [12.0, 55.0, 0.0, 0.0];
    let expected = [12.0, 54.818_973_308_324_573, 0.0, 0.0];
    check(&operation, true, &accept, &expected, MILLIMETRE);
    check_round_trip(&operation, &accept, MILLIMETRE);
    for latitude in [90.0, -90.0] {
        let accept = [12.0, latitude, 0.0, 0.0];
        check(&operation, true, &accept, &accept, MILLIMETRE);
    }
    let near_pole = [12.0, 89.999_999_999_99, 0.0, 0.0];
    let expected = [12.0, 89.999_999_999_989_996, 0.0, 0.0];
    check(&operation, true, &near_pole, &expected, MILLIMETRE);

    let flag = create("proj=pipeline step proj=longlat ellps=GRS80 geoc inv");
    let expected = [12.0, 54.818_973_308_324_573, 0.0, 0.0];
    check(&flag, true, &accept, &expected, MILLIMETRE);
    check_round_trip(&flag, &accept, MILLIMETRE);

    let sphere = create("proj=geoc R=6371000");
    let output = transform(&sphere, true, &accept);
    assert!((output.y - 55.0).abs() < 1e-12);
}

#[test]
fn typed_conversions_match_the_strings() {
    let ellipsoid = Ellipsoid::from_inverse_flattening(6_378_137.0, 298.257_223_563).unwrap();
    let typed = Topocentric::from_geographic(&ellipsoid, 0.1, 0.9, 200.0).unwrap();
    let place = Coord::new(3_771_793.0, 140_253.0, 5_124_304.0, 2020.0);
    let back = typed.inverse(typed.forward(place).unwrap()).unwrap();
    assert!((back.x - place.x).abs() < 1e-6 && back.t == 2020.0);
    let typed = UnitConvert::new(2.0, 4.0, Some(TimeUnit::Mjd), Some(TimeUnit::GpsWeek));
    let output = typed.forward(Coord::new(1.0, 2.0, 3.0, 44251.0)).unwrap();
    assert_eq!(output, Coord::new(2.0, 4.0, 12.0, 1.0));
}

proptest! {
    #[test]
    fn unit_conversions_round_trip(
        x in -1e7..1e7_f64,
        z in -1e4..1e4_f64,
        year in 1900.0..2100.0_f64,
    ) {
        let operation: ProjOperation =
            create("proj=unitconvert xy_in=us-ft xy_out=m z_in=ft z_out=km t_in=decimalyear t_out=gps_week");
        let input = Coord::new(x, -x, z, year);
        let back = operation.inverse(operation.forward(input).unwrap()).unwrap();
        prop_assert!((back.x - x).abs() < 1e-8 && (back.y + x).abs() < 1e-8);
        prop_assert!((back.z - z).abs() < 1e-10 && (back.t - year).abs() < 1e-9);
    }

    #[test]
    fn topocentric_round_trips(
        x in -7e6..7e6_f64,
        y in -7e6..7e6_f64,
        z in -7e6..7e6_f64,
    ) {
        let operation = create("proj=topocentric lon_0=-70 lat_0=-33 h_0=500");
        let input = Coord::new(x, y, z, 1.0);
        let back = operation.inverse(operation.forward(input).unwrap()).unwrap();
        prop_assert!((back.x - x).abs() < 1e-6 && (back.y - y).abs() < 1e-6);
        prop_assert!((back.z - z).abs() < 1e-6);
    }

    #[test]
    fn geocentric_latitude_round_trips(latitude in -1.55..1.55_f64) {
        let operation = create("proj=geoc");
        let input = Coord::new(0.5, latitude, 3.0, 4.0);
        let back = operation.inverse(operation.forward(input).unwrap()).unwrap();
        prop_assert!((back.y - latitude).abs() < 1e-14);
    }
}

#[test]
fn unknown_parameters_of_the_origin_are_ignored() {
    assert!(matches!(
        error("proj=topocentric h_0=1"),
        OperationError::MissingParameter { parameter: "X_0" }
    ));
}
