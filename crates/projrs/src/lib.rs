//! Pure-Rust coordinate transformations, ported from PROJ.
//!
//! This is an early development version: it offers three map projections, reads
//! CRS texts, and finds catalogs through [`Context`]. Looking up CRS objects by
//! code and planning transformations are not ported yet.
//! `docs/DESIGN.md` describes the plan.

#![deny(unsafe_code)]

mod context;
mod error;

pub use context::{Context, ContextBuilder};

/// Private items for tests.
#[cfg(feature = "testing")]
#[doc(hidden)]
pub mod testing {
    pub use crate::context::builder_from_env;
}
pub use error::Error;
pub use projrs_core::file_system::{Access, File, FileFinder, FileSystem, StdFileSystem};
pub use projrs_core::{Coord, DEG_TO_RAD, Ellipsoid, IoUnits, Operation, TransformError};
pub use projrs_ops::projection;

/// Compiles and runs the example in the README.
#[cfg(doctest)]
#[doc = include_str!("../../../README.md")]
struct Readme;
