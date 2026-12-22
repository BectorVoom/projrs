//! Why a text of a user could not be read.

use thiserror::Error;

use crate::catalog::CatalogError;
use crate::{CoreError, ParseError, ParseErrorKind};

/// Why a text of a user could not be read.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum UserInputError {
    /// The text has a format that could not be read.
    #[error(transparent)]
    Parse(#[from] ParseError),
    /// The catalog does not have the object, or could not be read.
    #[error(transparent)]
    Catalog(#[from] CatalogError),
    /// The parts that the text names do not fit together.
    #[error(transparent)]
    Object(#[from] CoreError),
    /// The text needs a catalog.
    #[error("no database context specified")]
    NoCatalog,
    /// The text has no known form and is no name of an object.
    #[error("unrecognized format / unknown name")]
    Unrecognized,
    /// More than one object has the name.
    #[error("several objects matching this name: {0}")]
    SeveralMatches(String),
    /// The result is a coordinate operation other than a conversion.
    #[error("coordinate operations are not supported yet")]
    NeedsOperations,
    /// The text after `@` is not a number.
    #[error("non-numeric value after @")]
    BadEpoch,
    /// An OGC CRS URL lacks a part.
    #[error("invalid OGC CRS URL")]
    BadUrl,
    /// An `AUTO:` text lacks a part or has a wrong value.
    #[error("invalid WMS AUTO CRS definition")]
    BadAutoCrs,
    /// A part of a combined URN is wrong.
    #[error("invalid {kind} component: {text}")]
    BadComponent {
        /// What the part stands for.
        kind: &'static str,
        /// The part.
        text: String,
    },
    /// A URN names a kind of object that cannot be there.
    #[error("unhandled object type: {0}")]
    ObjectType(String),
    /// The parts of a combined URN make no derived CRS.
    #[error(
        "unsupported combination of baseCRS, CS and coordinateOperation for a \
         DerivedCRS"
    )]
    DerivedCrs,
}

impl UserInputError {
    /// Whether the database failed, so that nothing else should be tried.
    pub(super) fn is_database_failure(&self) -> bool {
        match self {
            Self::Catalog(CatalogError::Source(_)) => true,
            Self::Parse(error) => error.kind() == ParseErrorKind::CatalogFailed,
            _ => false,
        }
    }
}
