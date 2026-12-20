//! Coordinates, ellipsoids, and scalar math shared by all projrs crates.

#![deny(unsafe_code)]

pub mod conversion;
mod coord;
pub mod coordinate_system;
pub mod crs;
pub mod datum;
mod ellipsoid;
mod error;
pub mod float_math;
pub mod latitude;
pub mod metadata;
pub mod number_format;
pub mod object;
pub mod operation;
pub mod parse_error;
pub mod proj_string;
pub mod projjson;
pub mod sexagesimal;
pub mod unit;
pub mod wkt;

pub use coord::Coord;
pub use ellipsoid::Ellipsoid;
pub use error::{CoreError, ExportProblem, TransformError};
pub use operation::{IoUnits, Operation};
pub use parse_error::{Outcome, ParseError, ParseErrorKind, TextFormat};

/// Radians per degree, with the same digits as upstream's `DEG_TO_RAD`.
pub const DEG_TO_RAD: f64 = 0.017_453_292_519_943_296;
