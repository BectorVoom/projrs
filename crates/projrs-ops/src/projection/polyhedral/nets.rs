// Upstream: PROJ/src/projections/polyhedral/nets/parent_tree.h
// Upstream: PROJ/src/projections/polyhedral/nets/tsea/tsea.h
// Upstream: PROJ/src/projections/polyhedral/nets/dsea/dsea.h
// Upstream: PROJ/src/projections/polyhedral/nets/isea/isea.h

//! Unfolding trees. For each face, the number of its parent face counted from
//! 1, or 0 for the root.

pub(super) const TSEA: &[usize] = &[2, 3, 0, 3];
pub(super) const TRIANGLE: &[usize] = &[3, 3, 0, 3];
/// Snyder's two rows of five.
pub(super) const DSEA: &[usize] = &[4, 7, 8, 0, 9, 10, 3, 4, 4, 5, 6, 9];
/// Rooted as in the A5 code base.
pub(super) const A5: &[usize] = &[4, 6, 8, 9, 6, 0, 2, 12, 10, 5, 7, 11];
pub(super) const CRESCENT: &[usize] = &[4, 3, 4, 0, 4, 5, 8, 9, 4, 9, 10, 9];
pub(super) const FLOWER: &[usize] = &[4, 1, 1, 0, 1, 1, 12, 12, 4, 12, 12, 9];
pub(super) const ISEA: &[usize] = &[
    6, 7, 8, 9, 10, // north cap
    11, 12, 0, 13, 14, // upper band, F8 is the root
    7, 8, 8, 9, 10, // lower band
    11, 12, 13, 14, 15, // south cap
];
