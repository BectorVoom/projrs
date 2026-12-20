//! The rows of `proj.db`, from `SQLite` or from a compact file.

#![deny(unsafe_code)]

pub mod compact;
mod error;
#[cfg(any(feature = "sqlite", feature = "testing"))]
mod pool;
pub mod row;
#[cfg(feature = "sqlite")]
pub mod sqlite;

pub use error::DatabaseError;

/// Private items for tests.
#[cfg(feature = "testing")]
#[doc(hidden)]
pub mod testing {
    pub use crate::pool::Pool;
}
