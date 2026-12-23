//! The rows of `proj.db`, from `SQLite` or from a compact file.

#![deny(unsafe_code)]

#[cfg(feature = "sqlite")]
pub mod chunk_database;
pub mod compact;
mod error;
#[cfg(feature = "sqlite")]
pub mod geopackage;
pub mod identify;
pub mod insert;
pub mod object_builder;
#[cfg(any(feature = "sqlite", feature = "testing"))]
mod pool;
pub mod row;
pub mod search;
#[cfg(feature = "sqlite")]
pub mod sqlite;
mod values;

pub use error::DatabaseError;

/// Private items for tests.
#[cfg(feature = "testing")]
#[doc(hidden)]
pub mod testing {
    pub use crate::pool::Pool;
}
