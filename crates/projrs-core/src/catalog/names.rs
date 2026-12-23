// Upstream: PROJ/src/iso19111/factory.cpp

//! What reading a text needs from a catalog: names, aliases, and objects.

use std::sync::Arc;

use super::{AuthorityCode, Catalog, CatalogError, ObjectKind};
use crate::conversion::{Conversion, CoordinateOperation};
use crate::coordinate_system::CoordinateSystem;
use crate::crs::{Crs, GeodeticCrs, ProjectedCrs};
use crate::datum::{Datum, DatumEnsemble, EllipsoidDefinition, GeodeticDatum, PrimeMeridian};

/// The kinds of objects that a name search looks for.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum NameType {
    /// Any CRS.
    Crs,
    /// A projected CRS.
    ProjectedCrs,
    /// An ellipsoid.
    Ellipsoid,
    /// A geodetic, vertical, or engineering datum.
    Datum,
    /// A geodetic datum.
    GeodeticDatum,
    /// A datum ensemble.
    DatumEnsemble,
    /// A conversion or transformation.
    CoordinateOperation,
}

/// A name search.
#[derive(Clone, Copy, Debug)]
pub struct NameSearch<'a> {
    /// The name, or a part of it.
    pub name: &'a str,
    /// The kinds to look for.
    pub types: &'a [NameType],
    /// Whether the name may be only a part of the full name.
    pub is_approximate: bool,
    /// The largest number of results.
    pub limit: Option<usize>,
}

/// An object found by its name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NameHit {
    /// The kind of the object, or `None` for a transformation.
    pub kind: Option<ObjectKind>,
    /// The identifier.
    pub id: AuthorityCode,
    /// The name of the object.
    pub name: String,
    /// The name that matched. This can be an alias.
    pub matched: String,
}

/// The object that an alias stands for.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Official {
    /// The official name.
    pub name: String,
    /// The identifier.
    pub id: AuthorityCode,
}

/// A catalog that reading a text can ask about names.
///
/// Every method reports a failing database as an error. A thing that is not
/// there is `None`, an empty list, or [`CatalogError::NotFound`].
pub trait NameCatalog: Catalog {
    /// The object that a source calls `alias`, such as the source `ESRI`.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn official_name(
        &self,
        alias: &str,
        kind: ObjectKind,
        source: &str,
    ) -> Result<Option<Official>, CatalogError>;

    /// The aliases of an object, without the ones that EPSG no longer has.
    /// Without an identifier, all aliases of the object with the official name
    /// `name`.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn aliases(
        &self,
        kind: ObjectKind,
        id: Option<&AuthorityCode>,
        name: &str,
    ) -> Result<Vec<String>, CatalogError>;

    /// The official name of a geodetic datum.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn datum_name(&self, id: &AuthorityCode) -> Result<Option<String>, CatalogError>;

    /// All aliases of a geodetic datum.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn datum_aliases(&self, id: &AuthorityCode) -> Result<Vec<String>, CatalogError>;

    /// Whether a geodetic datum has exactly this name.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn is_known_datum_name(&self, name: &str) -> Result<bool, CatalogError>;

    /// Finds objects by name in one authority, or in all if it is empty.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn find_by_name(
        &self,
        authority: &str,
        search: &NameSearch<'_>,
    ) -> Result<Vec<NameHit>, CatalogError>;

    /// All authorities.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn authorities(&self) -> Result<Vec<String>, CatalogError>;

    /// A geodetic CRS.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if it is missing or cannot be read.
    fn geodetic_crs(&self, id: &AuthorityCode) -> Result<Arc<GeodeticCrs>, CatalogError>;

    /// A geographic CRS.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if it is missing or cannot be read.
    fn geographic_crs(&self, id: &AuthorityCode) -> Result<Arc<GeodeticCrs>, CatalogError>;

    /// A projected CRS.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if it is missing or cannot be read.
    fn projected_crs(&self, id: &AuthorityCode) -> Result<Arc<ProjectedCrs>, CatalogError>;

    /// The first geographic CRS of an authority with a name and a number of
    /// axes.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn geographic_crs_by_name(
        &self,
        authority: &str,
        name: &str,
        axes: usize,
    ) -> Result<Option<GeodeticCrs>, CatalogError>;

    /// A geodetic datum, with an ensemble turned into a plain datum.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if it is missing or cannot be read.
    fn geodetic_datum(&self, id: &AuthorityCode) -> Result<Arc<GeodeticDatum>, CatalogError>;

    /// A datum.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if it is missing or cannot be read.
    fn datum(&self, id: &AuthorityCode) -> Result<Datum, CatalogError>;

    /// A datum ensemble.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if it is missing or cannot be read.
    fn datum_ensemble(&self, id: &AuthorityCode) -> Result<Arc<DatumEnsemble>, CatalogError>;

    /// An ellipsoid.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if it is missing or cannot be read.
    fn ellipsoid(&self, id: &AuthorityCode) -> Result<EllipsoidDefinition, CatalogError>;

    /// A prime meridian.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if it is missing or cannot be read.
    fn prime_meridian(&self, id: &AuthorityCode) -> Result<PrimeMeridian, CatalogError>;

    /// A coordinate system.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if it is missing or cannot be read.
    fn coordinate_system(&self, id: &AuthorityCode) -> Result<CoordinateSystem, CatalogError>;

    /// A conversion.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if it is missing or cannot be read.
    fn conversion(&self, id: &AuthorityCode) -> Result<Arc<Conversion>, CatalogError>;

    /// A coordinate operation, also a conversion or a concatenated operation.
    /// With `use_proj_grid_names`, grid files have the names that PROJ uses.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if it is missing, broken, or cannot be read.
    fn coordinate_operation(
        &self,
        id: &AuthorityCode,
        use_proj_grid_names: bool,
    ) -> Result<CoordinateOperation, CatalogError>;

    /// The only body with about this radius in metres.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn body_by_radius(
        &self,
        radius: f64,
        max_relative_difference: f64,
    ) -> Result<Option<String>, CatalogError>;

    /// Whether the CRSs on the datum of a geodetic CRS have a point motion
    /// operation, so a static CRS takes an epoch. Catalogs without operations
    /// answer no.
    ///
    /// Upstream: `getPointMotionOperationsFor` behind `CoordinateMetadata::create`.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn has_point_motion(&self, crs: &GeodeticCrs) -> Result<bool, CatalogError> {
        let _ = crs;
        Ok(false)
    }

    /// Whether coordinates in a CRS can have an epoch: the CRS is dynamic, or
    /// point motions apply to it.
    ///
    /// # Errors
    /// Returns [`CatalogError`] if the rows cannot be read.
    fn takes_epoch(&self, crs: &Crs) -> Result<bool, CatalogError> {
        if crs.is_dynamic(true) {
            return Ok(true);
        }
        crs.geodetic_crs()
            .map_or(Ok(false), |crs| self.has_point_motion(crs))
    }
}
