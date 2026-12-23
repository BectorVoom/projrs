//! Compares projrs with the committed upstream references.

#![allow(clippy::unwrap_used, clippy::panic)]

use projrs_core::float_math::{hypot, sin_cos};
use projrs_core::{Coord, Operation};
use projrs_equivalence::{apply, build_operation, components, deviations, load_references};
use projrs_test_support::{Direction, Reference, ReferencePoint};

/// How far a singular point may be from upstream's: a part of a unit sphere, or of the
/// largest coordinate. One unit in the last place of a sine near 1 is an angle of
/// 1.5e-8, and some formulas add up a few of them. See docs/TOLERANCES.md.
const SINGULAR_LIMIT: f64 = 1e-7;

/// Files with points where the formulas lose half of the digits, and how many.
const SINGULAR: &[(&str, usize)] = &[
    ("adams_ws1-sphere.forward", 4),
    ("adams_ws2-sphere.inverse", 3),
    ("chamb-wrapped.forward", 2),
    ("dsea-a5.inverse", 2),
    ("dsea-crescent.inverse", 2),
    ("dsea-ellipsoid.inverse", 2),
    ("dsea-flower.inverse", 2),
    ("dsea-sphere.inverse", 2),
    ("gn_sinu-no-m.inverse", 1),
    ("isea-dual.inverse", 2),
    ("isea-oriented.inverse", 2),
    ("peirce_q-diamond.inverse", 11),
    ("peirce_q-square.inverse", 4),
    ("qsc-back.inverse", 1),
    ("qsc-bottom.inverse", 1),
    ("sch-default.inverse", 3),
    ("spilhaus-ellipsoid.inverse", 3),
    ("spilhaus-sphere.inverse", 3),
    ("spilhaus-turned.inverse", 5),
    ("tpeqd-europe.inverse", 2),
    ("tpeqd-south.inverse", 3),
    ("wag4-sphere.inverse", 5),
];

/// Files with points far outside of the map, where the inverse iteration of upstream
/// diverges and returns where it stopped, such as a latitude of 1e64. A last digit
/// decides where that is. See docs/TOLERANCES.md.
const DIVERGENT: &[(&str, usize)] = &[("wintri-default.inverse", 3), ("wintri-lat-1.inverse", 4)];

/// No map of the Earth in metres reaches this far.
const FAR_OUTSIDE: f64 = 2.9e7;

/// The count that a list has for a file.
fn listed(list: &[(&str, usize)], name: &str) -> usize {
    let entry = list.iter().find(|(known, _)| *known == name);
    entry.map_or(0, |(_, count)| *count)
}

/// The distance from upstream's result, as [`SINGULAR_LIMIT`] measures it.
fn distance(operation: &dyn Operation, reference: &Reference, point: &ReferencePoint) -> f64 {
    let Ok(actual) = apply(operation, reference.direction, point.input) else {
        return f64::INFINITY;
    };
    let expected = point.expected;
    if reference.direction == Direction::Inverse {
        let vector = |coord: Coord| {
            let (sin_lat, cos_lat) = sin_cos(coord.y);
            let (sin_lon, cos_lon) = sin_cos(coord.x);
            [cos_lat * cos_lon, cos_lat * sin_lon, sin_lat]
        };
        let pairs = vector(actual).into_iter().zip(vector(expected));
        return pairs.map(|(a, b)| (a - b) * (a - b)).sum::<f64>().sqrt();
    }
    let largest = expected.x.abs().max(expected.y.abs());
    hypot(actual.x - expected.x, actual.y - expected.y) / largest
}

/// Describes why a point does not match, or returns `None` if it does.
fn mismatch(
    operation: &dyn Operation,
    reference: &Reference,
    point: &ReferencePoint,
) -> Option<String> {
    let expected = point.expected;
    let actual = match apply(operation, reference.direction, point.input) {
        Ok(actual) => actual,
        Err(error) => {
            // Upstream sets no error code for infinite input in some places.
            let matches = expected.x == f64::INFINITY
                && (point.error_code == 0 || point.error_code == error.upstream_code());
            return (!matches).then(|| format!("failed with {error:?}"));
        }
    };
    let pairs = components(reference, actual)
        .into_iter()
        .zip(components(reference, expected));
    for (actual, expected) in pairs {
        if !expected.is_finite() || !actual.is_finite() {
            let matches =
                actual.is_nan() == expected.is_nan() && (actual.is_nan() || actual == expected);
            if !matches {
                return Some(format!("{actual} instead of {expected}"));
            }
        }
    }
    // A time of infinity stands for "no time", and is compared above.
    if !components(reference, expected)
        .iter()
        .take(3)
        .all(|value| value.is_finite())
    {
        return None;
    }
    let deviations = deviations(reference, operation, actual, expected);
    (!deviations.iter().all(|deviation| deviation.passes())).then(|| format!("{deviations:?}"))
}

#[test]
fn all_references_match() {
    let references = load_references().unwrap();
    assert!(!references.is_empty());
    let mut failures = Vec::new();
    for (name, reference) in &references {
        let operation = build_operation(&reference.definition).unwrap();
        let (singular, divergent) = (listed(SINGULAR, name), listed(DIVERGENT, name));
        let (mut found_singular, mut found_divergent) = (0, 0);
        for point in &reference.points {
            if let Some(reason) = mismatch(operation.as_ref(), reference, point) {
                let distance = distance(operation.as_ref(), reference, point);
                if singular > 0 && distance <= SINGULAR_LIMIT {
                    found_singular += 1;
                } else if divergent > 0 && point.input.x.abs() >= FAR_OUTSIDE {
                    found_divergent += 1;
                } else {
                    failures.push(format!("{name}: {distance:e}: {point:?}: {reason}"));
                }
            }
        }
        if (found_singular, found_divergent) != (singular, divergent) {
            failures.push(format!(
                "{name}: {found_singular} singular and {found_divergent} divergent points, \
                 but {singular} and {divergent} are listed"
            ));
        }
    }
    let shown = failures
        .iter()
        .take(20)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        failures.is_empty(),
        "{} points differ:\n{shown}",
        failures.len()
    );
}
