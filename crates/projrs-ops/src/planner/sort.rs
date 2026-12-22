// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! The order of the results.

use std::cmp::Ordering;

/// What upstream's `SortFunction` looks at.
#[derive(Debug)]
#[allow(clippy::struct_excessive_bools)] // One flag for each of upstream's rules.
pub(super) struct Facts {
    pub name: String,
    pub source_name: String,
    pub target_name: String,
    pub area: f64,
    pub accuracy: f64,
    pub is_exportable: bool,
    pub has_grids: bool,
    pub grids_available: bool,
    pub grids_known: bool,
    pub step_count: usize,
    pub proj_step_count: usize,
    pub is_ballpark: bool,
    pub has_ballpark_vertical: bool,
    pub is_null: bool,
    pub has_xyz_grid: bool,
}

/// `Less` if the one with the flag comes first.
fn with_flag_first((a, b): (bool, bool)) -> Ordering {
    b.cmp(&a)
}

fn accuracy_and_area(a: &Facts, b: &Facts) -> Ordering {
    let (x, y) = (a.accuracy, b.accuracy);
    let known = with_flag_first((x >= 0.0, y >= 0.0));
    if known != Ordering::Equal {
        return known;
    }
    if x < 0.0 && y < 0.0 && a.has_grids != b.has_grids {
        return with_flag_first((a.has_grids, b.has_grids));
    }
    if a.area > 0.0 {
        if a.area > b.area {
            return Ordering::Less;
        }
        if a.area < b.area {
            return Ordering::Greater;
        }
    } else if b.area > 0.0 {
        return Ordering::Greater;
    }
    if x >= 0.0 && x < y {
        return Ordering::Less;
    }
    if y >= 0.0 && y < x {
        return Ordering::Greater;
    }
    if x >= 0.0 && x == y {
        return with_flag_first((!a.has_grids, !b.has_grids));
    }
    Ordering::Equal
}

/// Whether one CRS of a ballpark offset in a name begins like the other.
fn joins_similar_crs(name: &str) -> Option<bool> {
    const START: &str = "Ballpark geographic offset from ";
    let rest = name.split_once(START)?.1;
    let (from, rest) = rest.split_once(" to ")?;
    let to = rest.split_once(" + ").map_or(rest, |(to, _)| to);
    Some(from.starts_with(to) || to.starts_with(from))
}

fn by_names(a: &str, b: &str) -> Ordering {
    if let (Some(x), Some(y)) = (joins_similar_crs(a), joins_similar_crs(b))
        && x != y
    {
        return with_flag_first((x, y));
    }
    if a.len() != b.len() {
        return a.len().cmp(&b.len());
    }
    let pairs = [
        ["NTF (Paris) to NTF (1)", "NTF (Paris) to NTF (2)"],
        [
            "NTF (Paris) to ETRS89-FRA [RGF93 v1] (1)",
            "NTF (Paris) to ETRS89-FRA [RGF93 v1] (2)",
        ],
    ];
    for [first, second] in pairs {
        if a.contains(first) && b.contains(second) {
            return Ordering::Less;
        }
        if a.contains(second) && b.contains(first) {
            return Ordering::Greater;
        }
    }
    b.cmp(a)
}

/// Whether `a` comes before `b`.
pub(super) fn comes_before(a: &Facts, b: &Facts) -> bool {
    let first = with_flag_first((a.is_exportable, b.is_exportable))
        .then_with(|| with_flag_first((!a.is_ballpark, !b.is_ballpark)))
        .then_with(|| with_flag_first((!a.has_ballpark_vertical, !b.has_ballpark_vertical)))
        .then_with(|| with_flag_first((!a.is_null, !b.is_null)))
        .then_with(|| with_flag_first((a.grids_available, b.grids_available)))
        .then_with(|| with_flag_first((a.grids_known, b.grids_known)))
        .then_with(|| accuracy_and_area(a, b))
        .then_with(|| with_flag_first((a.has_xyz_grid, b.has_xyz_grid)));
    if first != Ordering::Equal {
        return first == Ordering::Less;
    }
    // Upstream's rule for ETRS89 realizations: an operation with a generic
    // step does not come before one over ETRF2000.
    let is_national = |facts: &Facts| {
        facts.source_name.starts_with("ETRS89-") && facts.target_name.starts_with("ETRS89-")
    };
    let uses_etrf2000 = |facts: &Facts| facts.name.contains("ETRF2000");
    let is_generic = |facts: &Facts| facts.name.contains("ETRS89 to ETRS89-");
    if is_national(a)
        && is_national(b)
        && uses_etrf2000(b)
        && !is_generic(b)
        && !uses_etrf2000(a)
        && is_generic(a)
    {
        return false;
    }
    let steps = a.step_count.cmp(&b.step_count).then_with(|| {
        if a.proj_step_count != 0 && b.proj_step_count != 0 {
            a.proj_step_count.cmp(&b.proj_step_count)
        } else {
            Ordering::Equal
        }
    });
    steps.then_with(|| by_names(&a.name, &b.name)) == Ordering::Less
}

/// Upstream sorts with `std::sort`, and its rules are not a total order. Then
/// the result depends on the steps of the sorting, so these are the steps of
/// GCC's library.
struct Sorting<T> {
    items: Vec<(Facts, T)>,
}

/// Parts of up to this length are left to the insertions at the end.
const SHORT: usize = 16;

impl<T> Sorting<T> {
    fn is_less(&self, a: usize, b: usize) -> bool {
        match (self.items.get(a), self.items.get(b)) {
            (Some(a), Some(b)) => comes_before(&a.0, &b.0),
            _ => false,
        }
    }

    /// Puts the median of three items at `result`.
    fn median_to(&mut self, result: usize, a: usize, b: usize, c: usize) {
        let median = if self.is_less(a, b) {
            if self.is_less(b, c) {
                b
            } else if self.is_less(a, c) {
                c
            } else {
                a
            }
        } else if self.is_less(a, c) {
            a
        } else if self.is_less(b, c) {
            c
        } else {
            b
        };
        self.items.swap(result, median);
    }

    /// Splits a part at the median of three items. Returns where the second
    /// half starts.
    fn split(&mut self, start: usize, end: usize) -> usize {
        self.median_to(start, start + 1, start + (end - start) / 2, end - 1);
        let (mut low, mut high) = (start + 1, end);
        loop {
            while low < end && self.is_less(low, start) {
                low += 1;
            }
            high -= 1;
            while high > start && self.is_less(start, high) {
                high -= 1;
            }
            if low >= high {
                return low;
            }
            self.items.swap(low, high);
            low += 1;
        }
    }

    /// Splits the long parts. GCC changes to a heap sort after `depth` steps,
    /// which only bad input reaches. Here the insertions do that work.
    fn split_long_parts(&mut self, start: usize, end: usize, depth: u32) {
        let (mut end, mut depth) = (end, depth);
        while end - start > SHORT && depth > 0 {
            depth -= 1;
            let middle = self.split(start, end);
            self.split_long_parts(middle, end, depth);
            end = middle;
        }
    }

    fn insert_all(&mut self) {
        for at in 1..self.items.len() {
            let mut place = at;
            if at < SHORT && self.is_less(at, 0) {
                place = 0;
            } else {
                while place > 0 && self.is_less(at, place - 1) {
                    place -= 1;
                }
            }
            if let Some(part) = self.items.get_mut(place..=at) {
                part.rotate_right(1);
            }
        }
    }
}

/// Sorts with [`comes_before`].
pub(super) fn sort<T>(items: Vec<(Facts, T)>) -> Vec<T> {
    let count = items.len();
    let mut sorting = Sorting { items };
    if count > SHORT {
        sorting.split_long_parts(0, count, 2 * count.ilog2());
    }
    sorting.insert_all();
    sorting.items.into_iter().map(|(_, item)| item).collect()
}
