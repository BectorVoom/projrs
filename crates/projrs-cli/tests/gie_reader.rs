// Upstream: PROJ/src/apps/gie.cpp

//! The `.gie` reader: comments, continuations, numbers, and error names.

#![allow(clippy::unwrap_used)]

use projrs::{Coord, Ellipsoid};
use projrs_cli::gie::compare::{read_tolerance, surface_distance};
use projrs_cli::gie::reader::{column, errno_from_name, parse_document, read_coord};
use projrs_cli::numbers::read_number;

#[test]
fn comments_and_spaces_fall_away() {
    let sections = parse_document(
        "<gie>\noperation +proj=utm  +zone=32  ; ellps=GRS80 # note\naccept 12 55\n</gie>\n",
    );
    assert_eq!(sections.len(), 1);
    assert!(!sections[0].strict);
    assert_eq!(sections[0].commands.len(), 2);
    assert_eq!(sections[0].commands[0].tag, "operation");
    assert_eq!(sections[0].commands[0].args, "proj=utm zone=32 ellps=GRS80");
    assert_eq!(sections[0].commands[0].lineno, 2);
    assert_eq!(sections[0].commands[1].args, "12 55");
}

#[test]
fn commands_span_lines_until_a_border() {
    let text = "<gie>\noperation +proj=pipeline \\\n  +step +proj=utm\n-----\naccept 1 2\n</gie>\n";
    let sections = parse_document(text);
    assert_eq!(sections.len(), 1);
    assert_eq!(sections[0].commands.len(), 2);
    assert_eq!(
        sections[0].commands[0].args,
        "proj=pipeline \\ step proj=utm"
    );
}

#[test]
fn strict_sections_join_backslash_lines() {
    let text =
        "<gie-strict>\noperation +proj=pipeline \\\n  +step +proj=utm\naccept 1 2\n</gie-strict>\n";
    let sections = parse_document(text);
    assert_eq!(sections.len(), 1);
    assert!(sections[0].strict);
    assert_eq!(sections[0].commands[0].args, "proj=pipeline step proj=utm");
}

#[test]
fn strict_sections_stop_at_a_bad_line() {
    let text = "<gie-strict>\noperation +proj=utm\nnonsense here\naccept 1 2\n</gie-strict>\n";
    let sections = parse_document(text);
    assert_eq!(sections.len(), 1);
    assert_eq!(sections[0].commands.len(), 1);
    assert_eq!(sections[0].broken, Some((3, "nonsense here".to_owned())));
}

#[test]
fn numbers_ignore_underscores() {
    let (value, rest) = read_number("10_018_754.1714 0");
    assert_eq!(value, 10018754.1714);
    assert_eq!(rest, " 0");
    let (value, rest) = read_number("1e-3x");
    assert_eq!(value, 0.001);
    assert_eq!(rest, "x");
    let (value, _) = read_number("NaN rest");
    assert!(value.is_nan());
}

#[test]
fn coords_read_degrees_and_huge_values() {
    let (values, count) = read_coord("12 55");
    assert_eq!(count, 2);
    assert_eq!((values[0], values[1]), (12.0, 55.0));
    let (values, count) = read_coord("2d20'14.025\"E 55");
    assert_eq!(count, 2);
    assert!((values[0] - 2.3372291666666665).abs() < 1e-12);
    let (values, count) = read_coord("HUGE_VAL 5");
    assert_eq!(count, 2);
    assert_eq!(values[0], f64::INFINITY);
    let (_, count) = read_coord("12");
    assert_eq!(count, 1);
}

#[test]
fn error_names_map_to_numbers() {
    assert_eq!(errno_from_name("invalid_op_illegal_arg_value"), 1027);
    assert_eq!(errno_from_name("coord_transfm_invalid_coord"), 2049);
    assert_eq!(errno_from_name("no_inverse_op"), 4098);
    assert_eq!(errno_from_name("pjd_err_dont_skip"), 9999);
    assert_eq!(errno_from_name("5555"), 5555);
    assert_eq!(column("0.5 mm", 1), "0.5");
    assert_eq!(column("0.5 mm", 2), "mm");
    assert_eq!(column("failure errno invalid_op", 3), "invalid_op");
}

#[test]
fn tolerances_have_units() {
    for (text, metres) in [
        ("1 mm", 1.0 / 1000.0),
        ("0.1  mm", 0.1 / 1000.0),
        (" 10 nm", 10.0 / 1e9),
        ("2 cm", 0.02),
        ("3 km", 3000.0),
        ("0.5", 0.5),
        // The unit is a word of its own.
        ("1mm", 1.0),
    ] {
        assert_eq!(read_tolerance(text), metres, "{text}");
    }
}

#[test]
fn distances_are_geodesics() {
    let ellipsoid = Ellipsoid::from_inverse_flattening(6_378_137.0, 298.257_222_101).unwrap();
    let distance = |lat1: f64, lon1: f64, lat2: f64, lon2: f64| {
        let point = |lat: f64, lon: f64| Coord::from_xy(lon.to_radians(), lat.to_radians());
        surface_distance(&point(lat1, lon1), &point(lat2, lon2), &ellipsoid)
    };
    // From GeographicLib.
    for ((a, b, c, d), metres) in [
        ((44.5, 0.0, 45.5, 0.0), 111131.777652),
        ((0.0, 0.0, 0.0, 1.0), 111319.490793),
        ((40.6, -73.8, 51.6, -0.5), 5551759.400361),
        ((-30.0, 170.0, 20.0, -170.0), 5933344.623297),
        ((50.0, 10.0, 50.00000001, 10.00000001), 0.001323),
    ] {
        let actual = distance(a, b, c, d);
        assert!(
            (actual - metres).abs() < 1e-4,
            "{actual}, expected {metres}"
        );
    }
    assert!(distance(10.0, 20.0, 10.0, 20.0) < 1e-9);
}
