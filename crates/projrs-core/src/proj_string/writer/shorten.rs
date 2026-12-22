// Upstream: PROJ/src/iso19111/io.cpp
//
// The grid shift pass of `PROJStringFormatter::toString`: `hgridshift` steps
// around `vgridshift` are split with `push` and `pop`, and the conversions
// around `vgridshift` are shortened.

use super::formatter::WriterStep;
use super::simplify::{PairResult, erase_pair};

/// Splits grid shifts and shortens vertical conversions, then repeats the
/// last rules, as this pass creates new neighbors.
pub(super) fn shorten(steps: &mut Vec<WriterStep>) {
    gridshift_loop(steps);
    final_loop(steps);
}

/// Splits `hgridshift` around `vgridshift`, and shortens vertical conversions.
fn gridshift_loop(steps: &mut Vec<WriterStep>) {
    let mut current = 1;
    while current < steps.len() {
        let prev = current - 1;
        if split_around_vertical(steps, prev, current) {
            current += 1;
            continue;
        }
        match shorten_vertical(steps, prev, current) {
            PairResult::Merged(next) => current = next,
            PairResult::Abort => break,
            PairResult::Skip => current += 1,
        }
    }
}

/// Wraps `hgridshift` with `push` and `pop` so it leaves heights alone.
fn split_around_vertical(steps: &mut Vec<WriterStep>, prev: usize, current: usize) -> bool {
    let (Some(a), Some(b)) = (steps.get(prev), steps.get(current)) else {
        return false;
    };
    if a.name != "hgridshift" || a.params.len() != 1 || b.name != "vgridshift" {
        return false;
    }
    let Some(next) = steps.get(current + 1) else {
        return false;
    };
    if next.name != "hgridshift"
        || next.is_inverted == a.is_inverted
        || next.params.len() != 1
        || next.params[0] != a.params[0]
    {
        return false;
    }
    let push = WriterStep {
        name: "push".to_owned(),
        params: vec![
            ("v_1".to_owned(), String::new()),
            ("v_2".to_owned(), String::new()),
        ],
        ..WriterStep::default()
    };
    let pop = WriterStep {
        name: "pop".to_owned(),
        params: push.params.clone(),
        ..WriterStep::default()
    };
    // The pair moved one step forward; look at it again.
    steps.insert(prev, push);
    if let Some(step) = steps.get_mut(prev + 1) {
        step.params.push(("omit_inv".to_owned(), String::new()));
    }
    if let Some(step) = steps.get_mut(current + 2) {
        step.params.push(("omit_fwd".to_owned(), String::new()));
    }
    steps.insert(current + 3, pop);
    true
}

/// Shortens the conversions around `vgridshift` in both directions.
fn shorten_vertical(steps: &mut Vec<WriterStep>, prev: usize, current: usize) -> PairResult {
    if let Some(next) = shorten_vertical_forward(steps, prev, current) {
        return next;
    }
    if let Some(next) = shorten_vertical_backward(steps, prev, current) {
        return next;
    }
    PairResult::Skip
}

/// Removes the conversions before `vgridshift` when they are undone after it.
fn shorten_vertical_forward(
    steps: &mut Vec<WriterStep>,
    prev: usize,
    current: usize,
) -> Option<PairResult> {
    if !is_rad_to_deg(steps, prev, current) {
        return None;
    }
    // unitconvert(rad->deg) axisswap(2,1) push axisswap(2,1)
    // unitconvert(deg->rad) vgridshift unitconvert(rad->deg) axisswap(2,1) pop
    let mut at = current + 1;
    for is_match in [
        is_push as fn(&[WriterStep], usize) -> bool,
        is_axisswap,
        is_deg_to_rad_unit,
        is_vgridshift,
        is_rad_to_deg_unit,
        is_axisswap,
        is_pop,
    ] {
        if !is_match(steps, at) {
            return None;
        }
        at += 1;
    }
    let grid_at = at - 4;
    let pop_at = at - 1;
    steps.drain(prev..grid_at);
    let shift = grid_at - prev;
    steps.remove(pop_at - shift);
    Some(PairResult::Merged(prev.max(1)))
}

/// Moves `vgridshift` before the conversions when they are undone after it.
fn shorten_vertical_backward(
    steps: &mut Vec<WriterStep>,
    prev: usize,
    current: usize,
) -> Option<PairResult> {
    if !is_deg_to_rad(steps, prev, current) {
        return None;
    }
    // axisswap(2,1) unitconvert(deg->rad) vgridshift unitconvert(rad->deg)
    // axisswap(2,1) push axisswap(2,1) unitconvert(deg->rad)
    let mut at = current + 1;
    for is_match in [
        is_vgridshift as fn(&[WriterStep], usize) -> bool,
        is_forward_rad_to_deg_unit,
        is_axisswap,
        is_push,
        is_axisswap,
        is_forward_deg_to_rad_unit,
    ] {
        if !is_match(steps, at) {
            return None;
        }
        at += 1;
    }
    let push_at = at - 3;
    let moved = steps[current + 1].clone();
    steps.drain(prev..push_at);
    let shift = push_at - prev;
    let last = at - 1 - shift;
    steps.insert(last + 1, moved);
    Some(PairResult::Merged(prev + 1))
}

/// Repeats the last two rules, as the pass above creates new neighbors.
fn final_loop(steps: &mut Vec<WriterStep>) {
    let mut current = 1;
    while current < steps.len() {
        let prev = current - 1;
        let (Some(a), Some(b)) = (steps.get(prev), steps.get(current)) else {
            break;
        };
        if a.name == "axisswap"
            && b.name == "axisswap"
            && a.params.len() == 1
            && b.params.len() == 1
            && a.has("order", "2,1")
            && b.has("order", "2,1")
        {
            current = erase_pair(steps, prev);
            continue;
        }
        if step_inverse_no_op(a, b) {
            current = erase_pair(steps, prev);
            continue;
        }
        current += 1;
    }
}

/// A step followed by its inverse with the same parameters is a no-op.
fn step_inverse_no_op(a: &WriterStep, b: &WriterStep) -> bool {
    a.is_inverted != b.is_inverted && a.name == b.name && a.params == b.params
}

/// Returns whether the pair converts radians to degrees and swaps axes.
fn is_rad_to_deg(steps: &[WriterStep], prev: usize, current: usize) -> bool {
    is_rad_to_deg_unit(steps, prev) && is_axisswap(steps, current)
}

/// Returns whether the pair swaps axes and converts degrees to radians.
fn is_deg_to_rad(steps: &[WriterStep], prev: usize, current: usize) -> bool {
    is_axisswap(steps, prev) && is_forward_deg_to_rad_unit(steps, current)
}

/// Returns whether the step swaps two axes, in any direction of travel.
fn is_axisswap(steps: &[WriterStep], index: usize) -> bool {
    steps.get(index).is_some_and(|step| {
        step.name == "axisswap" && step.params.len() == 1 && step.has("order", "2,1")
    })
}

/// Returns whether the step converts two angles from degrees to radians.
fn is_deg_to_rad_unit(steps: &[WriterStep], index: usize) -> bool {
    is_unitconvert(steps, index, "deg", "rad", false)
}

/// Returns whether the step converts two angles from radians to degrees.
fn is_rad_to_deg_unit(steps: &[WriterStep], index: usize) -> bool {
    is_unitconvert(steps, index, "rad", "deg", false)
}

/// As [`is_deg_to_rad_unit`], but the step runs forward.
fn is_forward_deg_to_rad_unit(steps: &[WriterStep], index: usize) -> bool {
    is_unitconvert(steps, index, "deg", "rad", true)
}

/// As [`is_rad_to_deg_unit`], but the step runs forward.
fn is_forward_rad_to_deg_unit(steps: &[WriterStep], index: usize) -> bool {
    is_unitconvert(steps, index, "rad", "deg", true)
}

/// Returns whether the step converts two angles between the units.
fn is_unitconvert(
    steps: &[WriterStep],
    index: usize,
    from: &str,
    to: &str,
    needs_forward: bool,
) -> bool {
    steps.get(index).is_some_and(|step| {
        step.name == "unitconvert"
            && step.params.len() == 2
            && (!needs_forward || !step.is_inverted)
            && step.has("xy_in", from)
            && step.has("xy_out", to)
    })
}

/// Returns whether the step is a grid shift of heights.
fn is_vgridshift(steps: &[WriterStep], index: usize) -> bool {
    steps
        .get(index)
        .is_some_and(|step| step.name == "vgridshift")
}

/// Returns whether the step pushes two heights.
fn is_push(steps: &[WriterStep], index: usize) -> bool {
    steps.get(index).is_some_and(|step| {
        step.name == "push" && step.params.len() == 2 && step.has_key("v_1") && step.has_key("v_2")
    })
}

/// Returns whether the step pops two heights.
fn is_pop(steps: &[WriterStep], index: usize) -> bool {
    steps.get(index).is_some_and(|step| {
        step.name == "pop" && step.params.len() == 2 && step.has_key("v_1") && step.has_key("v_2")
    })
}
