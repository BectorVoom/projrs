//! Errors from opening and reading databases.

use std::error::Error;
use std::path::PathBuf;

use thiserror::Error;

use crate::row::TableId;

/// A failure to open or read a database.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum DatabaseError {
    /// The file is missing, or it is not a database.
    #[error("cannot open database {path}")]
    Open {
        /// The database file.
        path: PathBuf,
        /// The reason.
        source: Box<dyn Error + Send + Sync>,
    },
    /// The tables have another layout than this version expects.
    #[error(
        "database {path} has layout version {major}.{minor}, \
         but {expected_major}.{expected_minor} or a later minor version is needed"
    )]
    UnsupportedLayout {
        /// The database file.
        path: PathBuf,
        /// Major layout version of the file.
        major: i64,
        /// Minor layout version of the file.
        minor: i64,
        /// Major layout version that is needed.
        expected_major: i64,
        /// Lowest minor layout version that is accepted.
        expected_minor: i64,
    },
    /// The file does not say which layout version it has.
    #[error("database {path} has no layout version")]
    MissingLayout {
        /// The database file.
        path: PathBuf,
    },
    /// Reading rows failed.
    #[error("cannot read table {}", table.name())]
    Query {
        /// The table that was read.
        table: TableId,
        /// The reason.
        source: Box<dyn Error + Send + Sync>,
    },
    /// Reading the table definitions failed.
    #[error("cannot read the table definitions")]
    Structure {
        /// The reason.
        source: Box<dyn Error + Send + Sync>,
    },
    /// A key has the wrong number of values.
    #[error("a key of table {} has {expected} values, not {found}", table.name())]
    InvalidKey {
        /// The table that was searched.
        table: TableId,
        /// Number of key columns.
        expected: usize,
        /// Number of values in the key.
        found: usize,
    },
    /// The compact catalog has a format that this version cannot read.
    #[error("the compact catalog has format version {found}, but {expected} is needed")]
    UnsupportedFormat {
        /// Format version of the file.
        found: u32,
        /// Format version that is needed.
        expected: u32,
    },
    /// The compact catalog is damaged.
    #[error("the compact catalog is damaged: wrong {part}")]
    Damaged {
        /// The part of the file that is wrong.
        part: &'static str,
    },
    /// An alias belongs to a table that does not exist.
    #[error("there is no table `{name}`")]
    UnknownTable {
        /// The name of the table.
        name: String,
    },
    /// The limits of an area are not valid.
    #[error("the area is not valid")]
    InvalidArea {
        /// The reason.
        source: projrs_core::CoreError,
    },
    /// No object matches.
    #[error("no match found")]
    NoMatch,
    /// Objects with different names match.
    #[error("more than one match found")]
    SeveralMatches,
    /// The rows do not fit into a compact catalog.
    #[error("table {} is too large for a compact catalog", table.name())]
    TooLarge {
        /// The table that does not fit.
        table: TableId,
    },
    /// A value is not valid for this operation.
    #[error("{reason}")]
    Invalid {
        /// What is not valid.
        reason: String,
    },
}
