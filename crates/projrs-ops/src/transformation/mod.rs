//! Changes from one datum to another.

mod affine;
pub mod defmodel;
mod deformation;
mod grid_shift;
mod gridshift;
mod helmert;
mod horner;
mod molodensky;
mod tinshift;
mod vertoffset;
mod xyzgridshift;

pub use affine::Affine;
pub use grid_shift::{HorizontalGridShift, VerticalGridShift};
pub use helmert::{Helmert, RotationConvention, SevenParameters};
pub use horner::{ComplexPolynomial, Horner, RealPolynomial};
pub use molodensky::{Molodensky, MolodenskyForm};
pub use vertoffset::VerticalOffset;

use crate::registry::RegisteredOperation;

/// The transformations that `+proj` can name.
pub(crate) const OPERATIONS: &[RegisteredOperation] = &[
    RegisteredOperation::without_ellipsoid("affine", "Affine transformation", affine::create),
    RegisteredOperation::with_files("defmodel", "Deformation model", defmodel::create),
    RegisteredOperation::with_files("deformation", "Kinematic grid shift", deformation::create),
    RegisteredOperation::without_ellipsoid(
        "geogoffset",
        "Geographic Offset",
        affine::create_geographic_offset,
    ),
    RegisteredOperation::without_ellipsoid(
        "helmert",
        "3(6)-, 4(8)- and 7(14)-parameter Helmert shift",
        helmert::create,
    ),
    RegisteredOperation::with_files("gridshift", "Generic grid shift", gridshift::create),
    RegisteredOperation::with_files(
        "hgridshift",
        "Horizontal grid shift",
        grid_shift::create_horizontal,
    ),
    RegisteredOperation::new("horner", "Horner polynomial evaluation", horner::create),
    RegisteredOperation::without_ellipsoid(
        "molobadekas",
        "Molodensky-Badekas transformation",
        helmert::create_molodensky_badekas,
    ),
    RegisteredOperation::new("molodensky", "Molodensky transform", molodensky::create),
    RegisteredOperation::with_files(
        "tinshift",
        "Triangulation based transformation",
        tinshift::create,
    ),
    RegisteredOperation::new(
        "vertoffset",
        "Vertical Offset and Slope",
        vertoffset::create,
    ),
    RegisteredOperation::with_files(
        "vgridshift",
        "Vertical grid shift",
        grid_shift::create_vertical,
    ),
    RegisteredOperation::with_files(
        "xyzgridshift",
        "Geocentric grid shift",
        xyzgridshift::create,
    ),
];
