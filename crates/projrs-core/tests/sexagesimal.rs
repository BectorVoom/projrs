// Upstream: PROJ/test/unit/gie_self_tests.cpp

//! Tests for reading angles.

#![allow(clippy::unwrap_used)]

use projrs_core::sexagesimal::{AngleFormat, format_angle, parse_angle};

#[test]
fn angles_are_read() {
    for (text, degrees, length) in [
        ("0dE", 0.0, 3),
        ("2d20'14.025\"E", 2.0 + 20.0 / 60.0 + 14.025 / 3600.0, 13),
        ("9d07'54.862\"W", -(9.0 + 7.0 / 60.0 + 54.862 / 3600.0), 13),
        ("  -10.5 x", -10.5, 7),
        ("-10S", -10.0, 4),
        ("-10N", 10.0, 4),
        ("10°30'", 10.5, 7),
        ("30'", 0.5, 3),
        ("1e1d", 10.0, 4),
        ("2E", 2.0, 2),
        // Nothing can follow the seconds.
        ("5\"3'", 5.0 / 3600.0, 2),
        ("", 0.0, 0),
        (".", 0.0, 0),
        ("x", 0.0, 0),
    ] {
        let (angle, end) = parse_angle(text).unwrap();
        assert!(
            (angle.to_degrees() - degrees).abs() < 1e-9,
            "{text} {angle}"
        );
        assert_eq!(end, length, "{text}");
    }
    assert_eq!(parse_angle("1.5r"), Some((1.5, 4)));
    assert_eq!(parse_angle(".e5"), Some((0.0, 0)));
    // Only 63 bytes are read. The expected values are those of upstream.
    let zeros = "0".repeat(62);
    assert_eq!(
        parse_angle(&format!("{zeros}5d")),
        Some((5.0_f64.to_radians(), 63))
    );
    assert_eq!(parse_angle(&format!("{zeros}05")), Some((0.0, 63)));
    for text in ["10'5d", "5'3'", "5d3r", "1e999"] {
        assert_eq!(parse_angle(text), None, "{text}");
    }
}

#[test]
fn angles_are_written() {
    use std::f64::consts::PI;
    for (angle, letters, expected) in [
        (PI, Some(('N', 'S')), "180dN"),
        (-2.0, Some(('N', 'S')), "114d35'29.612\"S"),
        (-2.0, None, "-114d35'29.612\""),
        (0.0, None, "0d"),
        (0.5_f64.to_radians(), None, "0d30'"),
        ((10.0 + 20.0 / 3600.0_f64).to_radians(), None, "10d0'20\""),
        ((10.0 + 1.5 / 3600.0_f64).to_radians(), None, "10d0'1.5\""),
        // The rounding carries into the minutes and degrees.
        ((10.0 - 1e-8_f64).to_radians(), Some(('E', 'W')), "10dE"),
    ] {
        assert_eq!(format_angle(angle, letters), expected);
    }
    // What was written can be read again.
    let (angle, _) = parse_angle(&format_angle(-2.0, None)).unwrap();
    assert!((angle + 2.0).abs() < 1e-7);
}

#[test]
fn angle_formats_set_decimals_and_width() {
    let angle = 12.5 * projrs_core::DEG_TO_RAD;
    let hemispheres = Some(('N', 'S'));
    let format = |decimals, is_constant_width| {
        AngleFormat::new(decimals, is_constant_width)
            .unwrap()
            .format(angle, hemispheres)
    };
    assert_eq!(format(3, false), "12d30'N");
    assert_eq!(format(2, true), "12d30'00.00\"N");
    // Upstream also strips the zeros of the minutes if there are no decimals.
    assert_eq!(format(0, false), "12d30'N");
    assert_eq!(AngleFormat::default().format(-angle, None), "-12d30'");
    assert!(AngleFormat::new(9, false).is_none());
}
