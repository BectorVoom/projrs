//! Changes from one datum to another.

mod affine;
mod helmert;
mod horner;
mod molodensky;
mod vertoffset;

pub use affine::Affine;
pub use helmert::{Helmert, RotationConvention, SevenParameters};
pub use horner::{ComplexPolynomial, Horner, RealPolynomial};
pub use molodensky::{Molodensky, MolodenskyForm};
pub use vertoffset::VerticalOffset;

use crate::registry::RegisteredOperation;

/// The transformations that `+proj` can name.
pub(crate) const OPERATIONS: &[RegisteredOperation] = &[
    RegisteredOperation::without_ellipsoid("affine", "Affine transformation", affine::create),
    RegisteredOperation::without_ellipsoid(
        "geogoffset",
        "Geographic Offset",
        affine::create_geographic_offset,
    ),
    RegisteredOperation::without_ellipsoid(
        "helmert",
        "3- and 7-parameter Helmert shift",
        helmert::create,
    ),
    RegisteredOperation::new("horner", "Horner polynomial evaluation", horner::create),
    RegisteredOperation::without_ellipsoid(
        "molobadekas",
        "Molodensky-Badekas transform",
        helmert::create_molodensky_badekas,
    ),
    RegisteredOperation::new("molodensky", "Molodensky transform", molodensky::create),
    RegisteredOperation::new(
        "vertoffset",
        "Vertical Offset and Slope",
        vertoffset::create,
    ),
];
