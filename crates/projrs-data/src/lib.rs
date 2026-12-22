//! The compact CRS catalog of projrs as data.
//!
//! The file has the format of `docs/design/phase1.md` section 5.2. It is made
//! from the SQL files of PROJ by `cargo xtask build-db`, and holds data of the
//! EPSG dataset and of the other authorities of `proj.db`.

#![deny(unsafe_code)]

/// The bytes of `projrs.catalog`.
#[cfg(feature = "catalog")]
pub static CATALOG: &[u8] = include_bytes!("../data/projrs.catalog");
