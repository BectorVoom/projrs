//! Datum grid formats, interpolation, and file access.
//!
//! A [`GridList`] holds the grid files that one `+grids` parameter names. It opens
//! them through [`GridFiles`], finds the grid for a point, and interpolates.

#![deny(unsafe_code)]

mod cache;
mod device_table;
mod error;
mod extent;
mod file;
mod format;
mod grid;
mod interpolation;
mod list;
pub mod network;
mod vfs;

pub use cache::{BlockCache, BlockKey, DEFAULT_CACHE_BYTES};
pub use device_table::DeviceTableError;
pub use error::GridError;
pub use extent::Extent;
pub use file::{GridFile, GridFiles, LocalFile, MemoryFile, read_exact_at, read_whole};
pub use grid::{
    Generic, GenericValues, Grid, GridKind, Hierarchy, Horizontal, HorizontalValues, Shift,
    Vertical, VerticalValues,
};
pub use list::{FoundGrid, GridList, GridSet};
#[cfg(feature = "mmap")]
pub use vfs::mmap::MappedFile;
