//! Pure-Rust coordinate transformations, ported from PROJ.
//!
//! This is an early development version: it offers three map projections and no
//! CRS support. `docs/DESIGN.md` describes the plan.

#![deny(unsafe_code)]

mod error;

pub use error::Error;
pub use projrs_core::{Coord, DEG_TO_RAD, Ellipsoid, IoUnits, Operation, TransformError};
pub use projrs_ops::projection;

/// Compiles and runs the example in the README.
#[cfg(doctest)]
#[doc = include_str!("../../../README.md")]
struct Readme;
