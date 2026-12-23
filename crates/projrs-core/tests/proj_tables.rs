// Upstream: PROJ/src/ellps.cpp
// Upstream: PROJ/src/units.cpp
// Upstream: PROJ/src/datums.cpp

//! The tables of names in PROJ strings, compared with the source of upstream.

#![allow(clippy::unwrap_used)]

use std::path::Path;

use projrs_core::datum::{ELLIPSOIDS, PRIME_MERIDIANS, ProjShape};
use projrs_core::unit::{ANGULAR_UNITS, LINEAR_UNITS, ProjUnit};

/// The texts of each row between two marks in a source file of upstream.
fn rows(file: &str, start: &str) -> Vec<Vec<String>> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../PROJ/src");
    let source = std::fs::read_to_string(root.join(file)).unwrap();
    let (_, table) = source.split_once(start).unwrap();
    let (table, _) = table.split_once("};").unwrap();
    table
        .split("{\"")
        .skip(1)
        .map(|row| {
            let row = format!("\"{}", row.replace("\\\"", "\u{1}"));
            let texts = row.split('"').skip(1).step_by(2);
            texts.map(|text| text.replace('\u{1}', "\"")).collect()
        })
        .collect()
}

// Upstream: gie_self_tests.cpp gie.list_functions
#[test]
fn ellipsoids() {
    let expected = rows("ellps.cpp", "pj_ellps[] =");
    assert_eq!(expected.len(), ELLIPSOIDS.len());
    let number = |text: &str| -> f64 { text.split_once('=').unwrap().1.parse().unwrap() };
    for (row, (id, a, shape, name)) in expected.iter().zip(ELLIPSOIDS) {
        assert_eq!(
            (row[0].as_str(), number(&row[1]), row[3].as_str()),
            (id, a, name)
        );
        let shape = match shape {
            ProjShape::InverseFlattening(value) => ("rf", value),
            ProjShape::SemiMinorAxis(value) => ("b", value),
        };
        let key = row[2].split_once('=').unwrap().0;
        assert_eq!((key, number(&row[2])), shape, "{id}");
    }
}

// Upstream: gie_self_tests.cpp gie.list_functions
#[test]
fn prime_meridians() {
    let expected = rows("datums.cpp", "pj_prime_meridians[] =");
    assert_eq!(expected.len(), PRIME_MERIDIANS.len());
    for (row, (id, longitude)) in expected.iter().zip(PRIME_MERIDIANS) {
        assert_eq!((row[0].as_str(), row[1].as_str()), (id, longitude));
    }
}

#[track_caller]
fn check_units(expected: &[Vec<String>], units: &[ProjUnit]) {
    assert_eq!(expected.len(), units.len());
    for (row, unit) in expected.iter().zip(units) {
        assert_eq!(row[..3], [unit.id, unit.to_meter, unit.name]);
        let factor = match unit.to_meter.split_once('/') {
            Some((one, other)) => one.parse::<f64>().unwrap() / other.parse::<f64>().unwrap(),
            None => unit.to_meter.parse().unwrap(),
        };
        assert!((unit.factor / factor - 1.0).abs() < 1e-14, "{unit:?}");
    }
}

#[test]
fn units() {
    check_units(&rows("units.cpp", "pj_units[] ="), LINEAR_UNITS);
    check_units(&rows("units.cpp", "pj_angular_units[] ="), ANGULAR_UNITS);
}
