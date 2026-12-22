// Upstream: PROJ/src/iso19111/io.cpp
//
// Merges two neighboring `helmert` steps in `PROJStringFormatter::toString`.

use super::formatter::WriterStep;
use super::simplify::{PairResult, erase_pair};
use crate::number_format::format_number;

/// Returns whether the step holds the key.
fn has_key(step: &WriterStep, key: &str) -> bool {
    step.params.iter().any(|(other, _)| other == key)
}

/// The value held under the key, if there is one.
fn number<'a>(step: &'a WriterStep, key: &str) -> Option<&'a str> {
    step.params
        .iter()
        .find(|(other, _)| *other == key)
        .map(|(_, value)| value.as_str())
}

/// Merges two neighboring `helmert` steps.
pub(super) fn merge_helmert(
    steps: &mut Vec<WriterStep>,
    prev: usize,
    current: usize,
) -> PairResult {
    let (Some(a), Some(b)) = (steps.get(prev), steps.get(current)) else {
        return PairResult::Skip;
    };
    if a.name != "helmert" || b.name != "helmert" || a.params.len() != b.params.len() {
        return PairResult::Skip;
    }
    // Combines two translations into one, looking up each axis by key.
    if a.params.len() == 3
        && ["x", "y", "z"]
            .iter()
            .all(|key| has_key(a, key) && has_key(b, key))
    {
        let mut sums = [0.0; 3];
        for (index, key) in ["x", "y", "z"].iter().enumerate() {
            let (Some(left), Some(right)) = (number(a, key), number(b, key)) else {
                return PairResult::Skip;
            };
            let (Ok(left), Ok(right)) = (left.parse::<f64>(), right.parse::<f64>()) else {
                return PairResult::Abort;
            };
            let left_sign = if a.is_inverted { -1.0 } else { 1.0 };
            let right_sign = if b.is_inverted { -1.0 } else { 1.0 };
            sums[index] = left_sign * left + right_sign * right;
        }
        if sums == [0.0, 0.0, 0.0] {
            return PairResult::Merged(erase_pair(steps, prev));
        }
        if let Some(step) = steps.get_mut(prev) {
            step.is_inverted = false;
            step.params = vec![
                ("x".to_owned(), format_number(sums[0])),
                ("y".to_owned(), format_number(sums[1])),
                ("z".to_owned(), format_number(sums[2])),
            ];
        }
        steps.remove(current);
        return PairResult::Merged(current);
    }
    match opposite_convention_no_op(steps, prev, current) {
        Some(true) => PairResult::Merged(erase_pair(steps, prev)),
        Some(false) => match same_params_inverse_no_op(steps, prev, current) {
            Some(true) => PairResult::Merged(erase_pair(steps, prev)),
            Some(false) => PairResult::Skip,
            None => PairResult::Abort,
        },
        None => PairResult::Abort,
    }
}

/// `helmert` followed by its inverse with the opposite convention is a no-op,
///
/// such as position vector against coordinate frame with mirrored rotations.
/// `None` means a number does not parse, which stops the whole pass.
fn opposite_convention_no_op(steps: &[WriterStep], prev: usize, current: usize) -> Option<bool> {
    let (Some(a), Some(b)) = (steps.get(prev), steps.get(current)) else {
        return Some(false);
    };
    if a.is_inverted == b.is_inverted {
        return Some(false);
    }
    helmert_params_match(a, b, true)
}

/// `helmert` followed by its inverse with the same convention is a no-op.
/// `None` means a number does not parse, which stops the whole pass.
fn same_params_inverse_no_op(steps: &[WriterStep], prev: usize, current: usize) -> Option<bool> {
    let (Some(a), Some(b)) = (steps.get(prev), steps.get(current)) else {
        return Some(false);
    };
    if a.is_inverted != b.is_inverted {
        return Some(false);
    }
    helmert_params_match(a, b, false)
}

/// Returns whether two `helmert` steps cancel each other.
fn helmert_params_match(
    a: &WriterStep,
    b: &WriterStep,
    needs_opposite_convention: bool,
) -> Option<bool> {
    let mut left: Vec<(&str, &str)> = a
        .params
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    let mut right: Vec<(&str, &str)> = b
        .params
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    left.sort();
    right.sort();
    if left.len() != right.len() || !left.iter().zip(&right).all(|((k, _), (ok, _))| k == ok) {
        return Some(false);
    }
    let mut matches = true;
    for ((key, value), (_, other)) in left.iter().zip(&right) {
        if *key == "convention" {
            matches &= (*value == *other) != needs_opposite_convention;
        } else if needs_opposite_convention
            && matches!(*key, "rx" | "ry" | "rz" | "drx" | "dry" | "drz")
        {
            matches &= is_opposite_number(value, other)?;
        } else if needs_opposite_convention || matches!(*key, "t_epoch" | "t_obs") {
            matches &= value == other;
        } else {
            matches &= is_opposite_number(value, other)?;
        }
    }
    Some(matches)
}

/// Returns whether the texts name opposite numbers.
fn is_opposite_number(left: &str, right: &str) -> Option<bool> {
    match (left.parse::<f64>(), right.parse::<f64>()) {
        (Ok(a), Ok(b)) => Some(a == -b),
        _ => None,
    }
}
