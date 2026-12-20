//! Tests for reading angles.

#![allow(clippy::unwrap_used)]

use projrs_core::sexagesimal::parse_angle;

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
