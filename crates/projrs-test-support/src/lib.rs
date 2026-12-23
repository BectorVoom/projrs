//! Reference files and tolerance checks shared by projrs tests.

#![deny(unsafe_code)]

mod data_files;
mod reference;
mod tolerance;

pub use data_files::data_file;
pub use reference::{Direction, Reference, ReferencePoint};
pub use tolerance::{Deviation, Tolerance, linear_tolerance_scale, longitude_difference};
