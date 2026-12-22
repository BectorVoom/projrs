// Upstream: PROJ/src/iso19111/factory.cpp

//! Finding objects by authority and code.
//!
//! [`Catalog`] gives out CRSs and small facts from a database. The two
//! database readers share it through `projrs-db`, so both give the same
//! answers for the same rows.

use std::fmt;
use std::str::FromStr;

use thiserror::Error;

use crate::crs::Crs;

pub(crate) mod lookup;
mod names;
mod operations;
pub use names::{NameCatalog, NameHit, NameSearch, NameType, Official};
pub use operations::{GridFacts, Intermediates, OperationCatalog, OperationPair, OperationQuery};

/// An authority and a code, such as `EPSG:4326`.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct AuthorityCode {
    authority: String,
    code: String,
}

impl AuthorityCode {
    /// Creates an identifier from its two parts.
    #[must_use]
    pub fn new(authority: impl Into<String>, code: impl Into<String>) -> Self {
        Self {
            authority: authority.into(),
            code: code.into(),
        }
    }

    /// The authority, such as `EPSG`.
    #[must_use]
    pub fn authority(&self) -> &str {
        &self.authority
    }

    /// The code within the authority, such as `4326`.
    #[must_use]
    pub fn code(&self) -> &str {
        &self.code
    }
}

impl fmt::Display for AuthorityCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.authority, self.code)
    }
}

/// The error of [`FromStr`] for [`AuthorityCode`].
#[derive(Clone, Copy, Debug, Error, PartialEq)]
#[error("an identifier needs the form AUTHORITY:CODE")]
pub struct ParseAuthorityCode;

impl FromStr for AuthorityCode {
    type Err = ParseAuthorityCode;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let (authority, code) = text.split_once(':').ok_or(ParseAuthorityCode)?;
        if authority.is_empty() || code.is_empty() {
            return Err(ParseAuthorityCode);
        }
        Ok(Self::new(authority, code))
    }
}

/// The kind of an object, for messages and table names.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ObjectKind {
    /// A named area with an optional bounding box.
    Extent,
    /// A unit of measure.
    UnitOfMeasure,
    /// A prime meridian.
    PrimeMeridian,
    /// An ellipsoid.
    Ellipsoid,
    /// A geodetic datum.
    GeodeticDatum,
    /// A vertical datum.
    VerticalDatum,
    /// An engineering datum.
    EngineeringDatum,
    /// A datum ensemble.
    DatumEnsemble,
    /// A coordinate system.
    CoordinateSystem,
    /// A geodetic CRS.
    GeodeticCrs,
    /// A vertical CRS.
    VerticalCrs,
    /// An engineering CRS.
    EngineeringCrs,
    /// A map projection or other conversion.
    Conversion,
    /// A projected CRS.
    ProjectedCrs,
    /// A CRS derived from a projected CRS.
    DerivedProjectedCrs,
    /// A compound CRS.
    CompoundCrs,
    /// A CRS with a coordinate epoch.
    CoordinateMetadata,
    /// Any CRS.
    Crs,
}

impl ObjectKind {
    /// The name for messages, such as `projected CRS`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Extent => "extent",
            Self::UnitOfMeasure => "unit of measure",
            Self::PrimeMeridian => "prime meridian",
            Self::Ellipsoid => "ellipsoid",
            Self::GeodeticDatum => "geodetic datum",
            Self::VerticalDatum => "vertical datum",
            Self::EngineeringDatum => "engineering datum",
            Self::DatumEnsemble => "datum ensemble",
            Self::CoordinateSystem => "coordinate system",
            Self::GeodeticCrs => "geodetic CRS",
            Self::VerticalCrs => "vertical CRS",
            Self::EngineeringCrs => "engineering CRS",
            Self::Conversion => "conversion",
            Self::ProjectedCrs => "projected CRS",
            Self::DerivedProjectedCrs => "derived projected CRS",
            Self::CompoundCrs => "compound CRS",
            Self::CoordinateMetadata => "coordinate metadata",
            Self::Crs => "CRS",
        }
    }
}

/// What is wrong with a catalog lookup.
#[derive(Debug, Error)]
#[non_exhaustive]
pub enum CatalogError {
    /// No object has this identifier.
    #[error("no {kind} found for {id}")]
    NotFound {
        /// The identifier that was looked up.
        id: AuthorityCode,
        /// What was looked up.
        kind: &'static str,
    },
    /// The object is of another kind.
    #[error("{id} is not a {expected}")]
    WrongKind {
        /// The identifier that was looked up.
        id: AuthorityCode,
        /// The kind that was wanted.
        expected: &'static str,
    },
    /// The row cannot become an object.
    #[error("cannot build {kind} {id}: {reason}")]
    Invalid {
        /// The identifier that was looked up.
        id: AuthorityCode,
        /// What was looked up.
        kind: &'static str,
        /// Why the row does not work.
        reason: String,
    },
    /// Reading the rows failed.
    #[error("cannot read the catalog: {0}")]
    Source(#[from] Box<dyn std::error::Error + Send + Sync>),
}

/// A CRS with its coordinate epoch.
pub use crate::coordinate_metadata::CoordinateMetadata;

/// One operation between two CRSs.
///
/// Phase 2 fills in the operation itself. The catalog only lists what exists.
#[derive(Clone, Debug, PartialEq)]
pub struct OperationRecord {
    /// The authority of the operation.
    pub authority: String,
    /// The code of the operation.
    pub code: String,
    /// The name of the operation.
    pub name: String,
}

/// Facts about a grid file.
///
/// Phase 3 fills this in from grid files and the network.
#[derive(Clone, Debug, PartialEq)]
pub struct GridInfo {
    /// The file name.
    pub name: String,
    /// Whether the file is on hand.
    pub is_available: bool,
}

/// Objects by authority and code.
///
/// All methods take plain values and return owned objects, so both database
/// readers share the code that turns rows into objects.
pub trait Catalog: Send + Sync {
    /// The CRS with an identifier.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the CRS is missing or its row is broken.
    fn crs(&self, id: &AuthorityCode) -> Result<Crs, CatalogError>;

    /// The CRS and epoch of a coordinate metadata row, as plain values.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the row is missing or broken.
    fn coordinate_metadata(&self, id: &AuthorityCode) -> Result<CoordinateMetadata, CatalogError>;

    /// The replacements of a deprecated object, newest first.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if reading the rows fails.
    fn non_deprecated(
        &self,
        kind: ObjectKind,
        id: &AuthorityCode,
    ) -> Result<Vec<AuthorityCode>, CatalogError>;

    /// The text in `metadata` for a key.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if reading the rows fails.
    fn metadata(&self, key: &str) -> Result<Option<String>, CatalogError>;

    /// Splits a versioned name like `IAU_2015` into authority and version.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if reading the rows fails.
    fn authority_and_version(
        &self,
        versioned: &str,
    ) -> Result<Option<(String, String)>, CatalogError>;

    /// Finds the versioned name of an authority and version.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if reading the rows fails.
    fn versioned_authority(
        &self,
        authority: &str,
        version: &str,
    ) -> Result<Option<String>, CatalogError>;

    /// All versioned names of an authority, in increasing priority.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if reading the rows fails.
    fn versioned_authorities_from_name(&self, authority: &str)
    -> Result<Vec<String>, CatalogError>;

    /// The operations between two CRSs. Phase 2 fills this in.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if reading the rows fails.
    fn operations_between(
        &self,
        _source: &AuthorityCode,
        _target: &AuthorityCode,
    ) -> Result<Vec<OperationRecord>, CatalogError> {
        Ok(Vec::new())
    }

    /// Changes the signs of the rotations of `TOWGS84` values if only the
    /// opposite signs are in the database.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn correct_towgs84(&self, _values: &mut [f64; 7]) -> Result<(), CatalogError> {
        Ok(())
    }

    /// Facts about a grid file. Phase 3 fills this in.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if reading the rows fails.
    fn grid_info(&self, _name: &str) -> Result<Option<GridInfo>, CatalogError> {
        Ok(None)
    }
}
