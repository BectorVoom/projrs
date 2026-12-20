//! Coordinates, ellipsoids, and scalar math shared by all projrs crates.

#![deny(unsafe_code)]

mod coord;
mod ellipsoid;
mod error;
pub mod float_math;
pub mod latitude;
pub mod operation;
pub mod unit;

pub use coord::Coord;
pub use ellipsoid::Ellipsoid;
pub use error::{CoreError, TransformError};
pub use operation::{IoUnits, Operation};

/// Radians per degree, with the same digits as upstream's `DEG_TO_RAD`.
pub const DEG_TO_RAD: f64 = 0.017_453_292_519_943_296;
