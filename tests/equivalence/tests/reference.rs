//! Compares projrs with the committed upstream references.

#![allow(clippy::unwrap_used, clippy::panic)]

use projrs_core::Operation;
use projrs_equivalence::{apply, build_operation, components, deviations, load_references};
use projrs_test_support::{Reference, ReferencePoint};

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
        for point in &reference.points {
            if let Some(reason) = mismatch(operation.as_ref(), reference, point) {
                failures.push(format!("{name}: {point:?}: {reason}"));
            }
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
