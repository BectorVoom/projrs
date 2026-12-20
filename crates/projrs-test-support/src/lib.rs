//! Reference files and tolerance checks shared by projrs tests.

#![deny(unsafe_code)]

mod reference;
mod tolerance;

pub use reference::{Direction, Reference, ReferencePoint};
pub use tolerance::{Deviation, Tolerance, linear_tolerance_scale, longitude_difference};
