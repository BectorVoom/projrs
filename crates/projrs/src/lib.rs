//! Pure-Rust coordinate transformations, ported from PROJ.
//!
//! A [`Transformer`] changes coordinates from one coordinate reference system
//! (CRS) to another. It finds the CRSs and the operations between them in the
//! catalog of a [`Context`].
//!
//! This is an early development version. `docs/DESIGN.md` describes the plan.

#![deny(unsafe_code)]

mod context;
mod crs_factors;
mod error;
mod grid_files;
mod info;
mod network;
mod resources;
mod transformer;

/// The crates behind this one, for everything that has no shorter name here.
pub use {projrs_core, projrs_db, projrs_grids, projrs_ops};

pub use context::{Context, ContextBuilder};

/// Private items for tests.
#[cfg(feature = "testing")]
#[doc(hidden)]
pub mod testing {
    pub use crate::context::builder_from_env;
    pub use crate::transformer::{bounds, candidates};
}
pub use crs_factors::CrsFactors;
pub use error::Error;
pub use info::{GridFileInfo, InitInfo, PROJ_VERSION};
pub use projrs_compute::{BatchReport, ComputeError, FallbackReason, Unavailable};
pub use projrs_core::compute_settings::{
    Backend, BackendChoice, ComputeSettings, Fallback, InvalidVariable, Precision,
};
pub use projrs_core::file_system::{Access, File, FileFinder, FileSystem, StdFileSystem};
pub use projrs_core::network_settings::{GridCacheSettings, NetworkSettings};
pub use projrs_core::{Coord, DEG_TO_RAD, Ellipsoid, IoUnits, Operation, TransformError};
pub use projrs_db::search::GridRecord;
pub use projrs_grids::network::{NetworkClient, NetworkError, RemoteHandle};
pub use projrs_grids::{Extent as GridExtent, GridError};
pub use projrs_ops::{Factors, NoResources, ProjOperation, Resources, projection};
pub use transformer::bounds::Bounds;
pub use transformer::{
    AreaOfInterest, BatchError, Direction, PlannedOperation, Transformer, TransformerBuilder,
    with_crs_type,
};

/// Compiles and runs the example in the README.
#[cfg(doctest)]
#[doc = include_str!("../../../README.md")]
struct Readme;
