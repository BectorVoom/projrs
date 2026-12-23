// Upstream: PROJ/src/iso19111/factory.cpp

//! What planning an operation needs from a catalog.

use super::{AuthorityCode, CatalogError, NameCatalog};
use crate::conversion::CoordinateOperation;
use crate::crs::{CrsSource, GeodeticCrs};
use crate::metadata::Extent;
use crate::object::AliasSource;

/// Which operations a search returns.
#[derive(Clone, Debug, Default)]
pub struct OperationQuery {
    /// Only operations of this authority. Empty means all.
    pub authority: String,
    /// Whether grid files have the names that PROJ uses.
    pub use_proj_grid_names: bool,
    /// Whether to leave out operations that another one replaces.
    pub discard_superseded: bool,
    /// Areas that each result must intersect.
    pub extents: Vec<Extent>,
}

/// What a catalog knows about a grid file.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GridFacts {
    /// The package that has the file.
    pub package_name: String,
    /// Where to get the file.
    pub url: String,
    /// Whether the licence of the file is open.
    pub open_license: bool,
}

/// Two operations that are used one after the other.
pub type OperationPair = (CoordinateOperation, CoordinateOperation);

/// What the CRS between two operations may be.
#[derive(Clone, Copy, Debug)]
pub struct Intermediates<'a> {
    /// One of these CRSs, if the list is not empty.
    pub only: &'a [AuthorityCode],
    /// A geographic CRS.
    pub geographic_only: bool,
}

/// A catalog that the operation planner can search.
///
/// The results are in the order of upstream's queries.
pub trait OperationCatalog: NameCatalog + CrsSource + AliasSource {
    /// The authorities whose operations are used between CRSs of two
    /// authorities. `any` means all authorities.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn allowed_authorities(&self, source: &str, target: &str) -> Result<Vec<String>, CatalogError>;

    /// The operations between two CRSs, in either direction. Without `source`,
    /// those from any CRS to `target`, with only results that intersect the
    /// areas of the query.
    ///
    /// Upstream: `createFromCoordinateReferenceSystemCodes`.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn operations(
        &self,
        source: Option<&AuthorityCode>,
        target: &AuthorityCode,
        query: &OperationQuery,
    ) -> Result<Vec<CoordinateOperation>, CatalogError>;

    /// Pairs of operations that lead from `source` to `target` over a CRS.
    ///
    /// `intermediates` limits that CRS. With `any_extent` the areas of
    /// the two operations need not intersect.
    ///
    /// Upstream: `createFromCRSCodesWithIntermediates`.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn operations_with_intermediates(
        &self,
        source: &AuthorityCode,
        target: &AuthorityCode,
        query: &OperationQuery,
        authorities: &[String],
        intermediates: Intermediates<'_>,
        any_extent: bool,
    ) -> Result<Vec<OperationPair>, CatalogError>;

    /// Pairs of operations from a CRS on the datum of `source` and to a CRS on
    /// the datum of `target`, that have a datum in the middle. The caller
    /// links the ends and the middle.
    ///
    /// Upstream: `createBetweenGeodeticCRSWithDatumBasedIntermediates`.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn operations_over_datums(
        &self,
        source: &AuthorityCode,
        target: &AuthorityCode,
        query: &OperationQuery,
        authorities: &[String],
        any_extent: bool,
    ) -> Result<Vec<OperationPair>, CatalogError>;

    /// The geodetic CRSs on a datum, without the deprecated ones.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn geodetic_ids_on_datum(
        &self,
        authority: &str,
        datum: &AuthorityCode,
    ) -> Result<Vec<AuthorityCode>, CatalogError>;

    /// The vertical CRSs on a datum, without the deprecated ones.
    ///
    /// Upstream: `createVerticalCRSFromDatum`.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn vertical_ids_on_datum(
        &self,
        authority: &str,
        datum: &AuthorityCode,
    ) -> Result<Vec<AuthorityCode>, CatalogError>;

    /// The operations that are the geoid model with this name.
    ///
    /// Upstream: `getTransformationsForGeoid`.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn transformations_for_geoid(
        &self,
        model: &str,
        use_proj_grid_names: bool,
    ) -> Result<Vec<CoordinateOperation>, CatalogError>;

    /// The transformations that use a grid file with this PROJ name, in the
    /// order of authority and code.
    ///
    /// Upstream: `DatabaseContext::getTransformationsForGridName`.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn transformations_for_grid(
        &self,
        name: &str,
    ) -> Result<Vec<CoordinateOperation>, CatalogError>;

    /// The point motions of the CRSs on the datum of a CRS, without the
    /// deprecated ones. An empty authority means all.
    ///
    /// Upstream: `getPointMotionOperationsFor`.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn point_motions_for(
        &self,
        crs: &GeodeticCrs,
        authority: &str,
        use_proj_grid_names: bool,
    ) -> Result<Vec<CoordinateOperation>, CatalogError>;

    /// What is known about a grid file with this name, if anything.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn grid_facts(&self, name: &str) -> Result<Option<GridFacts>, CatalogError>;
}
