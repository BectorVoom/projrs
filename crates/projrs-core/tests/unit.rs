//! Tests for units of measure and measures.
//!
//! Ported from `PROJ/test/unit/test_common.cpp`, with extra checks of the
//! constants in `PROJ/src/iso19111/static.cpp`.

#![allow(clippy::unwrap_used)]

use projrs_core::unit::{Measure, UnitKind, UnitOfMeasure};

const PI: f64 = std::f64::consts::PI;
const YEAR: f64 = 31_556_925.445;

#[test]
fn constants_match_upstream() {
    let cases = [
        (UnitOfMeasure::NONE, "", 1.0, UnitKind::None, "", ""),
        (
            UnitOfMeasure::SCALE_UNITY,
            "unity",
            1.0,
            UnitKind::Scale,
            "EPSG",
            "9201",
        ),
        (
            UnitOfMeasure::PARTS_PER_MILLION,
            "parts per million",
            1e-6,
            UnitKind::Scale,
            "EPSG",
            "9202",
        ),
        (
            UnitOfMeasure::PPM_PER_YEAR,
            "parts per million per year",
            1e-6 / YEAR,
            UnitKind::Scale,
            "EPSG",
            "1036",
        ),
        (
            UnitOfMeasure::METRE,
            "metre",
            1.0,
            UnitKind::Linear,
            "EPSG",
            "9001",
        ),
        (
            UnitOfMeasure::METRE_PER_YEAR,
            "metres per year",
            1.0 / YEAR,
            UnitKind::Linear,
            "EPSG",
            "1042",
        ),
        (
            UnitOfMeasure::FOOT,
            "foot",
            0.3048,
            UnitKind::Linear,
            "EPSG",
            "9002",
        ),
        (
            UnitOfMeasure::US_FOOT,
            "US survey foot",
            0.304_800_609_601_219_24,
            UnitKind::Linear,
            "EPSG",
            "9003",
        ),
        (
            UnitOfMeasure::RADIAN,
            "radian",
            1.0,
            UnitKind::Angular,
            "EPSG",
            "9101",
        ),
        (
            UnitOfMeasure::MICRORADIAN,
            "microradian",
            1e-6,
            UnitKind::Angular,
            "EPSG",
            "9109",
        ),
        (
            UnitOfMeasure::DEGREE,
            "degree",
            PI / 180.0,
            UnitKind::Angular,
            "EPSG",
            "9122",
        ),
        (
            UnitOfMeasure::ARC_SECOND,
            "arc-second",
            PI / 180.0 / 3600.0,
            UnitKind::Angular,
            "EPSG",
            "9104",
        ),
        (
            UnitOfMeasure::GRAD,
            "grad",
            PI / 200.0,
            UnitKind::Angular,
            "EPSG",
            "9105",
        ),
        (
            UnitOfMeasure::ARC_SECOND_PER_YEAR,
            "arc-seconds per year",
            PI / 180.0 / 3600.0 / YEAR,
            UnitKind::Angular,
            "EPSG",
            "1043",
        ),
        (
            UnitOfMeasure::SECOND,
            "second",
            1.0,
            UnitKind::Time,
            "EPSG",
            "1040",
        ),
        (
            UnitOfMeasure::YEAR,
            "year",
            YEAR,
            UnitKind::Time,
            "EPSG",
            "1029",
        ),
    ];
    for (unit, name, factor, kind, code_space, code) in cases {
        assert_eq!(unit.name(), name);
        assert_eq!(
            unit.conversion_to_si().to_bits(),
            f64::to_bits(factor),
            "{name}"
        );
        assert_eq!(unit.kind(), kind, "{name}");
        assert_eq!(unit.code_space(), code_space, "{name}");
        assert_eq!(unit.code(), code, "{name}");
    }
}

#[test]
fn units_compare_by_name_only() {
    let unit = UnitOfMeasure::new("my unit", 123.0, UnitKind::Linear);
    assert_eq!(
        unit,
        UnitOfMeasure::new("my unit", 456.0, UnitKind::Angular)
    );
    assert_ne!(unit, UnitOfMeasure::new("My unit", 123.0, UnitKind::Linear));
}

#[test]
fn equivalent_units_compare_by_factor() {
    let metre = UnitOfMeasure::new("meter", 1.0 + 5e-11, UnitKind::Linear);
    assert!(UnitOfMeasure::METRE.is_equivalent_to(&metre));
    let other = UnitOfMeasure::new("meter", 1.0 + 2e-10, UnitKind::Linear);
    assert!(!UnitOfMeasure::METRE.is_equivalent_to(&other));
}

#[test]
fn identifier_can_be_added() {
    let unit = UnitOfMeasure::new("link", 0.201_168, UnitKind::Linear).with_id("EPSG", "9098");
    assert_eq!((unit.code_space(), unit.code()), ("EPSG", "9098"));
}

// Upstream: test_common.cpp common.unit_of_measure
#[test]
fn measures_convert_between_units() {
    let kilometre = UnitOfMeasure::new("km", 1000.0, UnitKind::Linear);
    let length = Measure::new(2.0, kilometre);
    assert_eq!(length.value(), 2.0);
    assert_eq!(length.si_value(), 2000.0);
    assert_eq!(length.convert_to(&UnitOfMeasure::METRE), 2000.0);

    let angle = Measure::new(2.0, UnitOfMeasure::DEGREE);
    assert_eq!(angle.convert_to(&UnitOfMeasure::RADIAN), 2.0 * (PI / 180.0));

    // Upstream's order: multiply by the first factor, then divide by the other.
    let angle = Measure::new(2.596_921_3, UnitOfMeasure::GRAD);
    let expected = 2.596_921_3 * (PI / 200.0) / (PI / 180.0);
    assert_eq!(
        angle.convert_to(&UnitOfMeasure::DEGREE).to_bits(),
        expected.to_bits()
    );
}

// Upstream: test_common.cpp common.measure
#[test]
fn measures_compare_value_and_unit() {
    let metres = |value| Measure::new(value, UnitOfMeasure::METRE);
    assert_eq!(metres(1.0), metres(1.0));
    assert_ne!(metres(1.0), metres(2.0));
    assert_ne!(metres(1.0), Measure::new(1.0, UnitOfMeasure::FOOT));
    assert_eq!(metres(f64::INFINITY), metres(f64::INFINITY));
    assert_ne!(metres(f64::INFINITY), metres(f64::NEG_INFINITY));
    assert_ne!(metres(f64::NAN), metres(f64::NAN));
}

#[test]
fn equivalent_measures_compare_si_values() {
    let metres = |value| Measure::new(value, UnitOfMeasure::METRE);
    assert!(metres(0.3048).is_equivalent_to(&Measure::new(1.0, UnitOfMeasure::FOOT), 1e-10));
    assert!(!metres(1.0).is_equivalent_to(&metres(1.001), 1e-10));
    assert!(metres(1.0).is_equivalent_to(&metres(1.001), 1e-2));
    assert!(metres(f64::INFINITY).is_equivalent_to(&metres(f64::INFINITY), 1e-10));
    assert!(!metres(f64::INFINITY).is_equivalent_to(&metres(f64::NEG_INFINITY), 1e-10));
    // Upstream compares `inf <= inf` here, so only the order decides.
    assert!(metres(f64::INFINITY).is_equivalent_to(&metres(1.0), 1e-10));
    assert!(!metres(1.0).is_equivalent_to(&metres(f64::INFINITY), 1e-10));
}

#[test]
fn proj_names_follow_upstream_lists() {
    let name = |unit: &UnitOfMeasure| unit.proj_name();
    assert_eq!(name(&UnitOfMeasure::METRE), Some("m"));
    assert_eq!(name(&UnitOfMeasure::FOOT), Some("ft"));
    assert_eq!(name(&UnitOfMeasure::US_FOOT), Some("us-ft"));
    assert_eq!(name(&UnitOfMeasure::DEGREE), Some("deg"));
    assert_eq!(name(&UnitOfMeasure::GRAD), Some("grad"));
    assert_eq!(name(&UnitOfMeasure::RADIAN), Some("rad"));
    assert_eq!(name(&UnitOfMeasure::SCALE_UNITY), None);
    assert_eq!(
        name(&UnitOfMeasure::new("odd", 0.123, UnitKind::Linear)),
        None
    );
}
