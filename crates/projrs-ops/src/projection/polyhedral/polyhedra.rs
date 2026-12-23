// Upstream: PROJ/src/projections/polyhedral/polyhedra/tetrahedron.h
// Upstream: PROJ/src/projections/polyhedral/polyhedra/dodecahedron.h
// Upstream: PROJ/src/projections/polyhedral/polyhedra/icosahedron.h

//! The regular polyhedra, on the unit sphere. Faces run counterclockwise seen
//! from outside.

use super::vec3::{Vec3, vec3};

pub(super) struct Polyhedron {
    pub(super) vertices: &'static [Vec3],
    pub(super) faces: &'static [&'static [usize]],
}

/// `sqrt(8/9)` and `sqrt(2/3)`.
const TA: f64 = 0.942_809_041_582_063_5;
const TB: f64 = 0.816_496_580_927_726;

pub(super) const TETRAHEDRON: Polyhedron = Polyhedron {
    vertices: &[
        vec3(0.0, 0.0, 1.0),
        vec3(0.5 * TA, TB, -1.0 / 3.0),
        vec3(0.5 * TA, -TB, -1.0 / 3.0),
        vec3(-TA, 0.0, -1.0 / 3.0),
    ],
    faces: &[&[0, 3, 2], &[0, 2, 1], &[1, 2, 3], &[0, 1, 3]],
};

/// `(1 + √5) / 4 = cos 36°`.
pub(super) const DA: f64 = 0.809_016_994_374_947_5;
/// `1 / √3`.
const DB: f64 = 0.577_350_269_189_625_7;

pub(super) const DODECAHEDRON: Polyhedron = Polyhedron {
    vertices: &[
        vec3(0.0, 0.0, 1.0),
        vec3(2.0 / 3.0, 0.0, (4.0 * DA - 1.0) / 3.0),
        vec3((4.0 * DA - 1.0) / 3.0, DB, 1.0 / 3.0),
        vec3((2.0 - 2.0 * DA) / 3.0, 2.0 * DA * DB, 1.0 / 3.0),
        vec3(-1.0 / 3.0, DB, (4.0 * DA - 1.0) / 3.0),
        vec3(-1.0 / 3.0, -DB, (4.0 * DA - 1.0) / 3.0),
        vec3((4.0 * DA - 1.0) / 3.0, -DB, 1.0 / 3.0),
        vec3((1.0 + 2.0 * DA) / 3.0, (2.0 * DA - 1.0) * DB, -1.0 / 3.0),
        vec3((2.0 * DA - 2.0) / 3.0, 2.0 * DA * DB, -1.0 / 3.0),
        vec3(-(1.0 + 2.0 * DA) / 3.0, (2.0 * DA - 1.0) * DB, 1.0 / 3.0),
        vec3((2.0 - 2.0 * DA) / 3.0, -2.0 * DA * DB, 1.0 / 3.0),
        vec3((1.0 + 2.0 * DA) / 3.0, -(2.0 * DA - 1.0) * DB, -1.0 / 3.0),
        vec3(1.0 / 3.0, DB, -(4.0 * DA - 1.0) / 3.0),
        vec3(-(4.0 * DA - 1.0) / 3.0, DB, -1.0 / 3.0),
        vec3(-(1.0 + 2.0 * DA) / 3.0, -(2.0 * DA - 1.0) * DB, 1.0 / 3.0),
        vec3((2.0 * DA - 2.0) / 3.0, -2.0 * DA * DB, -1.0 / 3.0),
        vec3(1.0 / 3.0, -DB, -(4.0 * DA - 1.0) / 3.0),
        vec3(0.0, 0.0, -1.0),
        vec3(-2.0 / 3.0, 0.0, -(4.0 * DA - 1.0) / 3.0),
        vec3(-(4.0 * DA - 1.0) / 3.0, -DB, -1.0 / 3.0),
    ],
    // F1 north cap, F2-F6 upper band, F7-F11 lower band, F12 south cap.
    faces: &[
        &[0, 1, 2, 3, 4],
        &[3, 8, 13, 9, 4],
        &[0, 4, 9, 14, 5],
        &[0, 5, 10, 6, 1],
        &[1, 6, 11, 7, 2],
        &[2, 7, 12, 8, 3],
        &[9, 13, 18, 19, 14],
        &[5, 14, 19, 15, 10],
        &[6, 10, 15, 16, 11],
        &[7, 11, 16, 17, 12],
        &[8, 12, 17, 18, 13],
        &[15, 19, 18, 17, 16],
    ],
};

/// `2 / √5`, the radius of the rings, and `1 / √5`, their height.
const IA: f64 = 0.894_427_190_999_915_9;
const IB: f64 = 0.447_213_595_499_957_9;
/// Cosines and sines of 72° and 36°.
const C72: f64 = 0.309_016_994_374_947_45;
const S72: f64 = 0.951_056_516_295_153_5;
const C36: f64 = 0.809_016_994_374_947_5;
const S36: f64 = 0.587_785_252_292_473_1;

pub(super) const ICOSAHEDRON: Polyhedron = Polyhedron {
    vertices: &[
        vec3(0.0, 0.0, 1.0),
        vec3(-IA, 0.0, IB),
        vec3(-IA * C72, -IA * S72, IB),
        vec3(IA * C36, -IA * S36, IB),
        vec3(IA * C36, IA * S36, IB),
        vec3(-IA * C72, IA * S72, IB),
        vec3(-IA * C36, -IA * S36, -IB),
        vec3(IA * C72, -IA * S72, -IB),
        vec3(IA, 0.0, -IB),
        vec3(IA * C72, IA * S72, -IB),
        vec3(-IA * C36, IA * S36, -IB),
        vec3(0.0, 0.0, -1.0),
    ],
    // North cap, upper band, lower band, south cap, five faces each.
    faces: &[
        &[0, 1, 2],
        &[0, 2, 3],
        &[0, 3, 4],
        &[0, 4, 5],
        &[0, 5, 1],
        &[1, 6, 2],
        &[2, 7, 3],
        &[3, 8, 4],
        &[4, 9, 5],
        &[5, 10, 1],
        &[6, 7, 2],
        &[7, 8, 3],
        &[8, 9, 4],
        &[9, 10, 5],
        &[10, 6, 1],
        &[11, 7, 6],
        &[11, 8, 7],
        &[11, 9, 8],
        &[11, 10, 9],
        &[11, 6, 10],
    ],
};
