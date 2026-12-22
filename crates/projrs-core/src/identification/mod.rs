// Upstream: PROJ/src/iso19111/crs.cpp
// Upstream: PROJ/src/iso19111/factory.cpp

//! Finding catalog entries for a CRS.
//!
//! Each kind of CRS has an `identify` method that lists catalog entries with
//! a confidence from 0 to 100. Without a catalog only the hard-coded
//! answers are found. The rules and the confidence values live here and use
//! the catalog only through [`IdentifyCatalog`], so both database readers
//! share them. There is no SQL in this module.

mod bound;
mod compound;
mod crs;
mod geodetic;
mod projected;
mod vertical;

use std::sync::Arc;

use crate::catalog::{AuthorityCode, CatalogError};
use crate::crs::{CompoundCrs, GeodeticCrs, ProjectedCrs, VerticalCrs};
use crate::datum::{EllipsoidDefinition, GeodeticDatum};
use crate::metadata::Identifier;
use crate::object::AliasSource;

/// A catalog entry found for a CRS, with its confidence from 0 to 100.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    /// The entry.
    pub crs: crate::crs::Crs,
    /// How much the entry matches, from 0 to 100.
    pub confidence: u8,
}

impl Found {
    /// A result with a confidence.
    #[must_use]
    pub fn new(crs: impl Into<crate::crs::Crs>, confidence: u8) -> Self {
        Self {
            crs: crs.into(),
            confidence,
        }
    }
}

/// An identifier found by name, with the name that matched.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NamedId {
    /// The identifier.
    pub id: AuthorityCode,
    /// The name that matched. This can be an alias.
    pub matched: String,
}

impl NamedId {
    /// An identifier with the name that matched.
    #[must_use]
    pub const fn new(id: AuthorityCode, matched: String) -> Self {
        Self { id, matched }
    }
}

/// What `identify` needs from a catalog.
///
/// Identifiers keep the order of the search. A missing or broken entry is an
/// error only for `*_by_id`; searches give the identifiers of entries that
/// read well enough to list, and `identify` skips the ones that do not build.
pub trait IdentifyCatalog: AliasSource {
    /// The authority to search, or empty for all of them.
    fn authority(&self) -> &str;

    /// The geodetic CRS with an identifier.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the entry is missing or broken, or if the
    /// rows cannot be read.
    fn geodetic_by_id(&self, id: &AuthorityCode) -> Result<Arc<GeodeticCrs>, CatalogError>;

    /// The vertical CRS with an identifier.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the entry is missing or broken, or if the
    /// rows cannot be read.
    fn vertical_by_id(&self, id: &AuthorityCode) -> Result<Arc<VerticalCrs>, CatalogError>;

    /// The projected CRS with an identifier.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the entry is missing or broken, or if the
    /// rows cannot be read.
    fn projected_by_id(&self, id: &AuthorityCode) -> Result<Arc<ProjectedCrs>, CatalogError>;

    /// The compound CRS with an identifier.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the entry is missing or broken, or if the
    /// rows cannot be read.
    fn compound_by_id(&self, id: &AuthorityCode) -> Result<Arc<CompoundCrs>, CatalogError>;

    /// The geodetic datum with an identifier.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the entry is missing or broken, or if the
    /// rows cannot be read.
    fn geodetic_datum_by_id(&self, id: &AuthorityCode) -> Result<Arc<GeodeticDatum>, CatalogError>;

    /// The geodetic CRSs on a datum, oldest authority and code first.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn geodetic_ids_from_datum(
        &self,
        datum: &AuthorityCode,
        crs_type: &str,
    ) -> Result<Vec<AuthorityCode>, CatalogError>;

    /// The geodetic CRSs whose datum uses an ellipsoid.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn geodetic_ids_from_ellipsoid(
        &self,
        ellipsoid: &AuthorityCode,
        crs_type: &str,
    ) -> Result<Vec<AuthorityCode>, CatalogError>;

    /// The vertical CRSs on a datum.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn vertical_ids_from_datum(
        &self,
        datum: &AuthorityCode,
    ) -> Result<Vec<AuthorityCode>, CatalogError>;

    /// The ellipsoids with nearly the same shape.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn ellipsoid_ids_like(
        &self,
        ellipsoid: &EllipsoidDefinition,
    ) -> Result<Vec<AuthorityCode>, CatalogError>;

    /// The geodetic datums with exactly this name.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn geodetic_datums_by_name(&self, name: &str) -> Result<Vec<Arc<GeodeticDatum>>, CatalogError>;

    /// The geodetic CRSs with this name.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn geodetic_ids_by_name(
        &self,
        name: &str,
        approximate: bool,
    ) -> Result<Vec<AuthorityCode>, CatalogError>;

    /// The vertical CRSs with this name.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn vertical_ids_by_name(
        &self,
        name: &str,
        approximate: bool,
    ) -> Result<Vec<AuthorityCode>, CatalogError>;

    /// The projected CRSs with this name, with the name that matched.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn projected_ids_by_name(
        &self,
        name: &str,
        approximate: bool,
    ) -> Result<Vec<NamedId>, CatalogError>;

    /// The compound CRSs with this name.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn compound_ids_by_name(
        &self,
        name: &str,
        approximate: bool,
    ) -> Result<Vec<AuthorityCode>, CatalogError>;

    /// The projected CRSs with the same method and nearly the same shape.
    ///
    /// `base` holds the identifiers of the base CRS found by `identify`.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn projected_ids_from_existing(
        &self,
        crs: &ProjectedCrs,
        base: &[AuthorityCode],
    ) -> Result<Vec<AuthorityCode>, CatalogError>;

    /// The compound CRSs with the same horizontal and vertical parts.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn compound_ids_from_existing(
        &self,
        horizontal: &[AuthorityCode],
        vertical: &[AuthorityCode],
    ) -> Result<Vec<AuthorityCode>, CatalogError>;
}

/// Returns whether the CRS has an identifier of the authority.
///
/// An empty authority matches any identifier. This is upstream's first
/// `hasCodeCompatibleOfAuthorityFactory`.
#[must_use]
pub fn has_code_for(properties: &crate::object::ObjectProperties, authority: &str) -> bool {
    let ids = properties.identifiers();
    if !ids.is_empty() && authority.is_empty() {
        return true;
    }
    ids.iter().any(|id| has_id_for(id, authority))
}

/// Returns whether the identifier is of the authority.
///
/// An empty authority matches any identifier. This is upstream's second
/// `hasCodeCompatibleOfAuthorityFactory`.
#[must_use]
pub fn has_id_for(id: &Identifier, authority: &str) -> bool {
    authority.is_empty() || id.code_space() == Some(authority)
}

/// Returns whether the name is too vague to search by.
#[must_use]
pub fn is_insignificant(name: &str) -> bool {
    name.is_empty() || name.eq_ignore_ascii_case("unknown") || name.eq_ignore_ascii_case("unnamed")
}

/// The type of a geodetic CRS as stored in the catalog.
#[must_use]
pub fn geodetic_type_of(crs: &GeodeticCrs) -> &'static str {
    if crs.is_geocentric() {
        return "geocentric";
    }
    if crs.is_geographic() {
        if crs.coordinate_system().axes().len() == 2 {
            return "geographic 2D";
        }
        return "geographic 3D";
    }
    ""
}

/// The confidence of a name: 100 for the same name, 90 for an equivalent
/// one, 70 otherwise.
#[must_use]
pub fn confidence_for(name: &str, wanted: &str) -> u8 {
    if name == wanted {
        100
    } else if crate::metadata::is_equivalent_name(name, wanted) {
        90
    } else {
        70
    }
}
