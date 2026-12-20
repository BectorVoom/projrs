//! CRS catalogs. `CompactCatalog` and `SqliteCatalog` arrive in Phase 1.

#![deny(unsafe_code)]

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
