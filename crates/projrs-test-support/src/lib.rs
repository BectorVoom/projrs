//! Reference files and tolerance checks shared by projrs tests.

#![deny(unsafe_code)]

mod gie;
mod reference;
mod tolerance;

pub use gie::{
    GieCommand, GieSection, column, errno_from_name, parse_document, read_coord, read_number,
};
pub use reference::{Direction, Reference, ReferencePoint};
pub use tolerance::{Deviation, Tolerance, linear_tolerance_scale, longitude_difference};
