// Upstream: PROJ/src/iso19111/io.cpp
//
// The simplifications of `PROJStringFormatter::toString`: steps that cancel
// each other are merged or removed, inversions are resolved, and pipelines
// are shortened.

use super::formatter::WriterStep;

/// After erasing at `prev`, the pair to look at next.
fn next_after_erase(len: usize, prev: usize) -> usize {
    let next = prev.saturating_sub(1);
    if next == 0 || len <= 1 { 1 } else { next }
}

/// Removes the steps at `prev` and `prev + 1`.
pub(super) fn erase_pair(steps: &mut Vec<WriterStep>, prev: usize) -> usize {
    steps.drain(prev..prev + 2);
    next_after_erase(steps.len(), prev)
}

/// Removes the step at `prev`. The step after it is now there.
fn erase_prev(steps: &mut Vec<WriterStep>, prev: usize) -> usize {
    steps.remove(prev);
    next_after_erase(steps.len(), prev)
}

/// What a pair rule found.
pub(super) enum PairResult {
    /// The rule does not apply.
    Skip,
    /// The pair is merged; look at this pair next.
    Merged(usize),
    /// Stop the whole pass, as upstream does on a bad number.
    Abort,
}

/// How steps are simplified.
pub(super) struct SimplifyOptions {
    /// Sorts the keys of each step.
    pub(super) normalize: bool,
    /// Removes conversions that change nothing.
    pub(super) coord_operation_optimizations: bool,
}

/// Runs all simplifications on the steps.
pub(super) fn simplify(steps: &mut Vec<WriterStep>, options: &SimplifyOptions) {
    if options.normalize {
        for step in steps.iter_mut() {
            step.params.sort_by(|a, b| a.0.cmp(&b.0));
        }
    }
    remove_no_ops(steps, options.coord_operation_optimizations);
    resolve_inversions(steps);
    merge_loop(steps);
    super::shorten::shorten(steps);
}

pub(super) fn param(step: &WriterStep, index: usize) -> Option<(&str, &str)> {
    step.params
        .get(index)
        .map(|(key, value)| (key.as_str(), value.as_str()))
}

/// Removes steps that do nothing.
fn remove_no_ops(steps: &mut Vec<WriterStep>, coord_operation_optimizations: bool) {
    let mut index = 0;
    while index < steps.len() {
        let Some(step) = steps.get(index) else {
            break;
        };
        let is_empty_helmert = step.name == "helmert"
            && (step.params.len() == 3 || step.params.len() == 8)
            && param(step, 0) == Some(("x", "0"))
            && param(step, 1) == Some(("y", "0"))
            && param(step, 2) == Some(("z", "0"))
            && (step.params.len() == 3
                || (param(step, 3) == Some(("rx", "0"))
                    && param(step, 4) == Some(("ry", "0"))
                    && param(step, 5) == Some(("rz", "0"))
                    && param(step, 6) == Some(("s", "0"))
                    && step
                        .params
                        .get(7)
                        .is_some_and(|(key, _)| key == "convention")));
        let is_empty_convert = coord_operation_optimizations
            && step.name == "unitconvert"
            && step.params.len() == 2
            && param(step, 0).is_some_and(|(key, _)| key == "xy_in")
            && param(step, 1).is_some_and(|(key, _)| key == "xy_out")
            && step.params[0].1 == step.params[1].1;
        if is_empty_helmert || is_empty_convert {
            steps.remove(index);
            continue;
        }
        let inverted = step.is_inverted;
        if step.name == "push" && inverted {
            if let Some(step) = steps.get_mut(index) {
                step.name = "pop".to_owned();
                step.is_inverted = false;
            }
            index += 1;
        } else if step.name == "pop" && inverted {
            if let Some(step) = steps.get_mut(index) {
                step.name = "push".to_owned();
                step.is_inverted = false;
            }
            index += 1;
        } else if step.name == "noop" && steps.len() > 1 {
            steps.remove(index);
        } else {
            index += 1;
        }
    }
}

/// Resolves the inversion of single steps where possible.
fn resolve_inversions(steps: &mut [WriterStep]) {
    for step in steps.iter_mut() {
        if !step.is_inverted {
            continue;
        }
        if step.name == "axisswap" && step.params.len() == 1 {
            if step.has("order", "2,1") || step.has("order", "1,-2") || step.has("order", "1,2,-3")
            {
                step.is_inverted = false;
                continue;
            }
            if step.has("order", "2,-1") {
                step.is_inverted = false;
                step.params[0] = ("order".to_owned(), "-2,1".to_owned());
                continue;
            }
        }
        if step.name == "unitconvert" && step.params.len() == 2 {
            let is_xy = param(step, 0).is_some_and(|(key, _)| key == "xy_in")
                && param(step, 1).is_some_and(|(key, _)| key == "xy_out");
            let is_z = param(step, 0).is_some_and(|(key, _)| key == "z_in")
                && param(step, 1).is_some_and(|(key, _)| key == "z_out");
            if is_xy || is_z {
                let first = step.params[0].1.clone();
                step.params[0].1 = step.params[1].1.clone();
                step.params[1].1 = first;
                step.is_inverted = false;
                continue;
            }
        }
        if step.name == "unitconvert"
            && step.params.len() == 4
            && param(step, 0).is_some_and(|(key, _)| key == "xy_in")
            && param(step, 1).is_some_and(|(key, _)| key == "z_in")
            && param(step, 2).is_some_and(|(key, _)| key == "xy_out")
            && param(step, 3).is_some_and(|(key, _)| key == "z_out")
        {
            let first = step.params[0].1.clone();
            let second = step.params[1].1.clone();
            step.params[0].1 = step.params[2].1.clone();
            step.params[1].1 = step.params[3].1.clone();
            step.params[2].1 = first;
            step.params[3].1 = second;
            step.is_inverted = false;
            continue;
        }
        if step.name == "set" {
            step.is_inverted = false;
        }
    }
}

/// Merges and removes pairs of neighboring steps.
fn merge_loop(steps: &mut Vec<WriterStep>) {
    let mut current = 1;
    while current < steps.len() {
        let prev = current - 1;
        // A step that only holds an ellipsoid does nothing inside a pipeline.
        if current + 1 < steps.len()
            && steps[current].name == "longlat"
            && steps[current].params.len() == 1
            && steps[current].params[0].0 == "ellps"
        {
            steps.remove(current);
            continue;
        }
        match merge_at(steps, prev) {
            PairResult::Merged(next) => current = next,
            PairResult::Abort => break,
            PairResult::Skip => current += 1,
        }
    }
}

/// Merges the pair at `prev` once.
fn merge_at(steps: &mut Vec<WriterStep>, prev: usize) -> PairResult {
    let current = prev + 1;
    if push_pop_no_op(steps, prev, current) {
        return PairResult::Merged(erase_pair(steps, prev));
    }
    if unitconvert_inverse_no_op(steps, prev, current) {
        return PairResult::Merged(erase_pair(steps, prev));
    }
    if let Some(result) = combine_unitconvert(steps, prev, current) {
        return result;
    }
    if move_unitconvert_past_axisswap(steps, prev, current) {
        return PairResult::Merged(current + 1);
    }
    merge_named_pairs(steps, prev, current)
}

/// `push` followed by `pop` with the same key, or the reverse, is a no-op.
fn push_pop_no_op(steps: &[WriterStep], prev: usize, current: usize) -> bool {
    let (Some(a), Some(b)) = (steps.get(prev), steps.get(current)) else {
        return false;
    };
    let is_push_pop = a.name == "push" && b.name == "pop";
    let is_pop_push = a.name == "pop" && b.name == "push";
    (is_push_pop || is_pop_push)
        && !a.is_inverted
        && !b.is_inverted
        && a.params.len() == 1
        && b.params.len() == 1
        && a.params[0].0 == b.params[0].0
}

/// `unitconvert` followed by its inverse is a no-op.
fn unitconvert_inverse_no_op(steps: &[WriterStep], prev: usize, current: usize) -> bool {
    let (Some(a), Some(b)) = (steps.get(prev), steps.get(current)) else {
        return false;
    };
    if a.name != "unitconvert"
        || b.name != "unitconvert"
        || a.is_inverted
        || b.is_inverted
        || a.params.len() != b.params.len()
    {
        return false;
    }
    let keys: Vec<&str> = match a.params.len() {
        2 if param(a, 0).is_some_and(|(key, _)| key == "xy_in")
            && param(a, 1).is_some_and(|(key, _)| key == "xy_out") =>
        {
            vec!["xy_in", "xy_out"]
        }
        2 if param(a, 0).is_some_and(|(key, _)| key == "z_in")
            && param(a, 1).is_some_and(|(key, _)| key == "z_out") =>
        {
            vec!["z_in", "z_out"]
        }
        4 if param(a, 0).is_some_and(|(key, _)| key == "xy_in")
            && param(a, 1).is_some_and(|(key, _)| key == "z_in")
            && param(a, 2).is_some_and(|(key, _)| key == "xy_out")
            && param(a, 3).is_some_and(|(key, _)| key == "z_out") =>
        {
            vec!["xy_in", "z_in", "xy_out", "z_out"]
        }
        _ => return false,
    };
    if !keys
        .iter()
        .enumerate()
        .all(|(index, key)| param(b, index).is_some_and(|(other, _)| other == *key))
    {
        return false;
    }
    match a.params.len() {
        2 => b.params[0].1 == a.params[1].1 && b.params[1].1 == a.params[0].1,
        _ => {
            b.params[0].1 == a.params[2].1
                && b.params[1].1 == a.params[3].1
                && b.params[2].1 == a.params[0].1
                && b.params[3].1 == a.params[1].1
        }
    }
}

/// Merges two neighboring `unitconvert` steps.
fn combine_unitconvert(
    steps: &mut Vec<WriterStep>,
    prev: usize,
    current: usize,
) -> Option<PairResult> {
    let (Some(a), Some(b)) = (steps.get(prev), steps.get(current)) else {
        return None;
    };
    if a.name != "unitconvert" || b.name != "unitconvert" || a.is_inverted || b.is_inverted {
        return None;
    }
    let is_xy = |step: &WriterStep| {
        step.params.len() == 2
            && param(step, 0).is_some_and(|(key, _)| key == "xy_in")
            && param(step, 1).is_some_and(|(key, _)| key == "xy_out")
    };
    let is_z = |step: &WriterStep| {
        step.params.len() == 2
            && param(step, 0).is_some_and(|(key, _)| key == "z_in")
            && param(step, 1).is_some_and(|(key, _)| key == "z_out")
    };
    let is_xyz = |step: &WriterStep| {
        step.params.len() == 4
            && param(step, 0).is_some_and(|(key, _)| key == "xy_in")
            && param(step, 1).is_some_and(|(key, _)| key == "z_in")
            && param(step, 2).is_some_and(|(key, _)| key == "xy_out")
            && param(step, 3).is_some_and(|(key, _)| key == "z_out")
    };
    // Combines `unitconvert` with only `xy` and one with only `z`.
    for first_is_current in [true, false] {
        let (first, second) = if first_is_current { (b, a) } else { (a, b) };
        if is_z(first) && is_xy(second) {
            let merged = vec![
                ("xy_in".to_owned(), second.params[0].1.clone()),
                ("z_in".to_owned(), first.params[0].1.clone()),
                ("xy_out".to_owned(), second.params[1].1.clone()),
                ("z_out".to_owned(), first.params[1].1.clone()),
            ];
            if let Some(step) = steps.get_mut(current) {
                step.params = merged;
            }
            return Some(PairResult::Merged(erase_prev(steps, prev)));
        }
    }
    // Keeps only the heights when the `xy` parts cancel each other.
    for first_is_current in [true, false] {
        let (first, second) = if first_is_current { (b, a) } else { (a, b) };
        if is_xyz(first)
            && is_xy(second)
            && first.params[0].1 == second.params[1].1
            && first.params[2].1 == second.params[0].1
        {
            let z_in = first.params[1].1.clone();
            let z_out = first.params[3].1.clone();
            if z_in != z_out {
                if let Some(step) = steps.get_mut(current) {
                    step.params = vec![("z_in".to_owned(), z_in), ("z_out".to_owned(), z_out)];
                }
                return Some(PairResult::Merged(erase_prev(steps, prev)));
            }
            return Some(PairResult::Merged(erase_pair(steps, prev)));
        }
    }
    // Folds a `z` conversion into a neighboring `xyz` one.
    if is_xyz(a) && is_z(b) && a.params[3].1 == b.params[0].1 {
        let merged = vec![
            ("xy_in".to_owned(), a.params[0].1.clone()),
            ("z_in".to_owned(), a.params[1].1.clone()),
            ("xy_out".to_owned(), a.params[2].1.clone()),
            ("z_out".to_owned(), b.params[1].1.clone()),
        ];
        if let Some(step) = steps.get_mut(current) {
            step.params = merged;
        }
        return Some(PairResult::Merged(erase_prev(steps, prev)));
    }
    if is_z(a) && is_xyz(b) && a.params[1].1 == b.params[1].1 {
        let merged = vec![
            ("xy_in".to_owned(), b.params[0].1.clone()),
            ("z_in".to_owned(), a.params[0].1.clone()),
            ("xy_out".to_owned(), b.params[2].1.clone()),
            ("z_out".to_owned(), b.params[3].1.clone()),
        ];
        if let Some(step) = steps.get_mut(current) {
            step.params = merged;
        }
        return Some(PairResult::Merged(erase_prev(steps, prev)));
    }
    // Folds an `xy` conversion into a preceding `xyz` one.
    if is_xyz(a) && is_xy(b) && a.params[2].1 == b.params[0].1 {
        let merged = vec![
            ("xy_in".to_owned(), a.params[0].1.clone()),
            ("z_in".to_owned(), a.params[1].1.clone()),
            ("xy_out".to_owned(), b.params[1].1.clone()),
            ("z_out".to_owned(), a.params[3].1.clone()),
        ];
        if let Some(step) = steps.get_mut(current) {
            step.params = merged;
        }
        return Some(PairResult::Merged(erase_prev(steps, prev)));
    }
    // Two `xyz` conversions that only differ in `xy`.
    if is_xyz(a) && is_xyz(b) && a.params[2].1 == b.params[0].1 && b.params[1].1 == b.params[3].1 {
        let merged = vec![
            ("xy_in".to_owned(), a.params[0].1.clone()),
            ("z_in".to_owned(), a.params[1].1.clone()),
            ("xy_out".to_owned(), b.params[2].1.clone()),
            ("z_out".to_owned(), a.params[3].1.clone()),
        ];
        if let Some(step) = steps.get_mut(current) {
            step.params = merged;
        }
        return Some(PairResult::Merged(erase_prev(steps, prev)));
    }
    // Two `xyz` conversions that only differ in `z`.
    if is_xyz(a) && is_xyz(b) && a.params[1].1 == a.params[3].1 && b.params[0].1 == a.params[2].1 {
        let merged = vec![
            ("xy_in".to_owned(), a.params[0].1.clone()),
            ("z_in".to_owned(), b.params[1].1.clone()),
            ("xy_out".to_owned(), b.params[2].1.clone()),
            ("z_out".to_owned(), b.params[3].1.clone()),
        ];
        if let Some(step) = steps.get_mut(current) {
            step.params = merged;
        }
        return Some(PairResult::Merged(erase_prev(steps, prev)));
    }
    None
}

/// Moves `unitconvert` past `axisswap order=2,1` towards the next conversion.
fn move_unitconvert_past_axisswap(steps: &mut [WriterStep], prev: usize, current: usize) -> bool {
    let (Some(a), Some(b)) = (steps.get(prev), steps.get(current)) else {
        return false;
    };
    if a.name != "unitconvert"
        || b.name != "axisswap"
        || b.params.len() != 1
        || !b.has("order", "2,1")
    {
        return false;
    }
    if steps
        .get(current + 1)
        .is_none_or(|next| next.name != "unitconvert")
    {
        return false;
    }
    steps.swap(prev, current);
    true
}

/// Merges pairs with the same name.
fn merge_named_pairs(steps: &mut Vec<WriterStep>, prev: usize, current: usize) -> PairResult {
    if let Some(result) = merge_axisswap(steps, prev, current) {
        return result;
    }
    if let Some(result) = merge_set(steps, prev, current) {
        return result;
    }
    if cart_round_trip_no_op(steps, prev, current) {
        return PairResult::Merged(erase_pair(steps, prev));
    }
    match super::helmert::merge_helmert(steps, prev, current) {
        PairResult::Skip => {}
        result => return result,
    }
    if krovak_to_axisswap(steps, prev, current) {
        return PairResult::Merged(erase_prev(steps, prev));
    }
    if step_inverse_no_op(steps, prev, current) {
        return PairResult::Merged(erase_pair(steps, prev));
    }
    PairResult::Skip
}

/// Merges two neighboring `axisswap` steps.
fn merge_axisswap(steps: &mut Vec<WriterStep>, prev: usize, current: usize) -> Option<PairResult> {
    let (Some(a), Some(b)) = (steps.get(prev), steps.get(current)) else {
        return None;
    };
    // `axisswap order=2,1` around `unitconvert` cancels out.
    if a.name == "axisswap"
        && b.name == "unitconvert"
        && a.params.len() == 1
        && a.has("order", "2,1")
        && steps.get(current + 1).is_some_and(|step| {
            step.name == "axisswap" && step.params.len() == 1 && step.has("order", "2,1")
        })
    {
        steps.remove(prev);
        // The step after `unitconvert` moved to `current`.
        steps.remove(current);
        return Some(PairResult::Merged(next_after_erase(steps.len(), prev)));
    }
    if a.name != "axisswap" || b.name != "axisswap" || a.params.len() != 1 || b.params.len() != 1 {
        return None;
    }
    // `order=2,1` followed by itself is a no-op.
    if a.has("order", "2,1") && b.has("order", "2,1") {
        return Some(PairResult::Merged(erase_pair(steps, prev)));
    }
    if a.is_inverted || b.is_inverted {
        return None;
    }
    // `order=2,-1` followed by `order=-2,1` is a no-op.
    if a.has("order", "2,-1") && b.has("order", "-2,1") {
        return Some(PairResult::Merged(erase_pair(steps, prev)));
    }
    // `order=2,-1` followed by `order=1,-2` is `order=2,1`.
    if a.has("order", "2,-1") && b.has("order", "1,-2") {
        if let Some(step) = steps.get_mut(prev) {
            step.is_inverted = false;
            step.params[0] = ("order".to_owned(), "2,1".to_owned());
        }
        steps.remove(current);
        return Some(PairResult::Merged(current));
    }
    // `order=2,1` followed by `order=2,-1`, or `order=-2,1` followed by
    // `order=2,1`, is `order=1,-2`.
    let folds_to_one_minus_two = a.has("order", "2,1") && b.has("order", "2,-1")
        || a.has("order", "-2,1") && b.has("order", "2,1");
    if folds_to_one_minus_two {
        if let Some(step) = steps.get_mut(prev) {
            step.is_inverted = false;
            step.params[0] = ("order".to_owned(), "1,-2".to_owned());
        }
        steps.remove(current);
        return Some(PairResult::Merged(current));
    }
    None
}

/// Merges two neighboring `set` steps.
fn merge_set(steps: &mut Vec<WriterStep>, prev: usize, current: usize) -> Option<PairResult> {
    let (Some(a), Some(b)) = (steps.get(prev), steps.get(current)) else {
        return None;
    };
    if a.name != "set" || b.name != "set" || a.is_inverted || b.is_inverted {
        return None;
    }
    // `+v_4=X` followed by `+v_4=X +omit_fwd` keeps the first.
    if b.params.len() == 2
        && a.params.len() == 1
        && param(b, 0) == param(a, 0)
        && param(b, 0).is_some_and(|(key, _)| key == "v_4")
        && param(b, 1).is_some_and(|(key, _)| key == "omit_fwd")
    {
        steps.remove(current);
        return Some(PairResult::Merged(current));
    }
    // `+v_4=X +omit_inv` followed by `+v_4=X` keeps the second.
    if b.params.len() == 1
        && a.params.len() == 2
        && param(b, 0).is_some_and(|(key, _)| key == "v_4")
        && param(b, 0) == param(a, 0)
        && param(a, 1).is_some_and(|(key, _)| key == "omit_inv")
    {
        return Some(PairResult::Merged(erase_prev(steps, prev)));
    }
    None
}

/// A `cart` round trip between the WGS 84 and GRS 80 ellipsoids is a no-op.
fn cart_round_trip_no_op(steps: &[WriterStep], prev: usize, current: usize) -> bool {
    let (Some(a), Some(b)) = (steps.get(prev), steps.get(current)) else {
        return false;
    };
    a.name == "cart"
        && b.name == "cart"
        && b.is_inverted != a.is_inverted
        && a.params.len() == 1
        && b.params.len() == 1
        && ((b.has("ellps", "WGS84") && a.has("ellps", "GRS80"))
            || (b.has("ellps", "GRS80") && a.has("ellps", "WGS84")))
}

/// `krovak` with `axis=swu` against the same projection without it folds into
/// one `axisswap`.
fn krovak_to_axisswap(steps: &mut [WriterStep], prev: usize, current: usize) -> bool {
    let (Some(a), Some(b)) = (steps.get(prev), steps.get(current)) else {
        return false;
    };
    if a.is_inverted == b.is_inverted || a.name != b.name || a.params.len() == b.params.len() {
        return false;
    }
    let sw_has_axis = a.params.len() == b.params.len() + 1 && param(a, 0) == Some(("axis", "swu"));
    let cur_has_axis = b.params.len() == a.params.len() + 1 && param(b, 0) == Some(("axis", "swu"));
    if !sw_has_axis && !cur_has_axis {
        return false;
    }
    let (sw, plain) = if sw_has_axis { (a, b) } else { (b, a) };
    let plain_len = plain.params.len();
    let same = (0..plain_len).all(|index| {
        param(plain, index)
            == sw
                .params
                .get(index + 1)
                .map(|(key, value)| (key.as_str(), value.as_str()))
    });
    if !same {
        return false;
    }
    if let Some(step) = steps.get_mut(current) {
        step.is_inverted = false;
        step.name = "axisswap".to_owned();
        step.params = vec![("order".to_owned(), "-2,-1".to_owned())];
    }
    true
}

/// A step followed by its inverse with the same parameters is a no-op.
fn step_inverse_no_op(steps: &[WriterStep], prev: usize, current: usize) -> bool {
    let (Some(a), Some(b)) = (steps.get(prev), steps.get(current)) else {
        return false;
    };
    a.is_inverted != b.is_inverted
        && a.name == b.name
        && a.params.len() == b.params.len()
        && a.params == b.params
}
