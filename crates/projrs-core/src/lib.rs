//! Coordinates, ellipsoids, and scalar math shared by all projrs crates.

#![deny(unsafe_code)]

pub mod catalog;
pub mod chunk_store;
pub mod compute_settings;
pub mod conversion;
mod coord;
pub mod coordinate_metadata;
pub mod coordinate_system;
pub mod crs;
pub mod datum;
pub mod device_program;
mod ellipsoid;
mod error;
pub mod file_system;
pub mod float_math;
pub mod geodesic;
pub mod identification;
pub mod latitude;
mod longitude;
pub mod metadata;
pub mod network_settings;
pub mod number_format;
pub mod object;
pub mod operation;
pub mod parse_error;
pub mod proj_string;
pub mod projjson;
pub mod settings;
pub mod sexagesimal;
pub mod triangulation;
pub mod unit;
pub mod user_input;
pub mod wkt;

pub use coord::Coord;
pub use ellipsoid::{Ellipsoid, EllipsoidParts};
pub use error::{CoreError, ExportProblem, TransformError};
pub use longitude::normalize_longitude;
pub use operation::{IoUnits, Operation};
pub use parse_error::{Outcome, ParseError, ParseErrorKind, TextFormat};

/// Radians per degree, with the same digits as upstream's `DEG_TO_RAD`.
pub const DEG_TO_RAD: f64 = 0.017_453_292_519_943_296;

/// Degrees per radian, with the digits of upstream. Dividing by [`DEG_TO_RAD`]
/// can give another last digit.
pub const RAD_TO_DEG: f64 = 57.295_779_513_082_32;
