// Upstream: PROJ/src/iso19111/factory.cpp

//! Rows to objects, shared by both catalogs.
//!
//! Everything here reads through [`RowSource`], so `SqliteRows` and
//! `CompactRows` give the same objects. There is no SQL in this module.

mod base;
mod crs;
mod datum;
mod datum_name;
mod meta;
mod names;
mod operation;
mod planning;
mod planning_datums;
mod planning_joins;
mod projected;
mod source;
mod system;

use std::collections::HashMap;
use std::hash::Hash;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use projrs_core::catalog::{AuthorityCode, Catalog, CatalogError, ObjectKind};
use projrs_core::coordinate_metadata::CoordinateMetadata;
use projrs_core::crs::{Crs, DatumRef, GeodeticCrs};

use crate::DatabaseError;
use crate::row::{Row, RowSource, TableId, Value};
use crate::search::{NameLists, Search};
use crate::values::{code_value, is_set, number, opt_string, opt_text, text};

pub use crs::ObjectValue;
pub(crate) use datum::ensemble_to_datum_name;

/// Objects by authority and code, read from rows.
///
/// Clones share the caches, so looking up the same object twice returns the
/// same value without reading the rows again. The caches are behind a mutex,
/// so the catalog can be shared between threads.
#[derive(Debug)]
pub struct ObjectCatalog<R> {
    rows: Arc<R>,
    cache: Arc<Mutex<Cache>>,
    names: Arc<NameLists>,
    /// The operations with their CRSs, read when a search needs them.
    operations: Arc<OnceLock<planning::OperationList>>,
    /// How many text definitions are being read around this lookup.
    depth: usize,
}

// A derived `Clone` would ask the rows to have one too.
impl<R> Clone for ObjectCatalog<R> {
    fn clone(&self) -> Self {
        Self {
            rows: Arc::clone(&self.rows),
            cache: Arc::clone(&self.cache),
            names: Arc::clone(&self.names),
            operations: Arc::clone(&self.operations),
            depth: self.depth,
        }
    }
}

/// Upstream's `RecursionDetector`. A text definition may name another object
/// with a text definition, but not without end.
const MAX_DEPTH: usize = 2;

impl<R: RowSource> ObjectCatalog<R> {
    /// Creates a catalog over rows.
    #[must_use]
    pub fn new(rows: R) -> Self {
        Self {
            rows: Arc::new(rows),
            cache: Arc::new(Mutex::new(Cache::default())),
            names: Arc::default(),
            operations: Arc::default(),
            depth: 0,
        }
    }

    /// The same catalog for the objects that a text definition names, or `None`
    /// if there are too many definitions inside each other.
    fn inside_definition(&self) -> Option<Self> {
        (self.depth < MAX_DEPTH).then(|| Self {
            depth: self.depth + 1,
            ..self.clone()
        })
    }

    /// The rows.
    #[must_use]
    pub fn rows(&self) -> &R {
        &self.rows
    }

    /// Lists and name search, limited to an authority unless it is empty.
    #[must_use]
    pub fn search<'a>(&'a self, authority: &'a str) -> Search<'a, R> {
        Search::new(&*self.rows, authority).with_names(&self.names)
    }

    fn builder<'a>(&'a self, authority: &'a str) -> Builder<'a, R> {
        Builder {
            catalog: self,
            rows: &self.rows,
            cache: &self.cache,
            authority,
        }
    }
}

/// One lookup with a fixed authority.
#[derive(Clone, Copy)]
struct Builder<'a, R> {
    /// For text definitions, which may name other objects.
    catalog: &'a ObjectCatalog<R>,
    rows: &'a R,
    cache: &'a Mutex<Cache>,
    authority: &'a str,
}

impl<'a, R: RowSource> Builder<'a, R> {
    /// The same lookup for another authority.
    fn at<'b>(&'b self, authority: &'b str) -> Builder<'b, R> {
        Builder {
            catalog: self.catalog,
            rows: self.rows,
            cache: self.cache,
            authority,
        }
    }

    fn id(&self, code: &str) -> AuthorityCode {
        AuthorityCode::new(self.authority, code)
    }

    fn missing(&self, code: &str, kind: &'static str) -> CatalogError {
        CatalogError::NotFound {
            id: self.id(code),
            kind,
        }
    }

    fn invalid(&self, code: &str, kind: &'static str, reason: impl ToString) -> CatalogError {
        CatalogError::Invalid {
            id: self.id(code),
            kind,
            reason: reason.to_string(),
        }
    }

    /// The row of a code, or `None`.
    fn find(&self, table: TableId, code: &str) -> Result<Option<Row>, CatalogError> {
        self.rows
            .row(table, &[Value::text(self.authority), code_value(code)])
            .map_err(source)
    }

    /// The row of a code that must be there.
    fn need(&self, table: TableId, code: &str, kind: &'static str) -> Result<Row, CatalogError> {
        self.find(table, code)?
            .ok_or_else(|| self.missing(code, kind))
    }

    /// Returns the stored object, or builds and stores it.
    ///
    /// When a part of the object is missing, the object itself is broken, not
    /// missing, so that error changes its kind.
    fn cached<T: Clone>(
        &self,
        code: &str,
        kind: &'static str,
        field: impl Fn(&mut Cache) -> &mut HashMap<Key, T>,
        build: impl FnOnce() -> Result<T, CatalogError>,
    ) -> Result<T, CatalogError> {
        let key = key(self.authority, code);
        if let Some(object) = field(&mut lock(self.cache)).get(&key) {
            return Ok(object.clone());
        }
        // The lock is free while building, because parts are stored too.
        let object = build().map_err(|error| match error {
            CatalogError::NotFound { id, kind: part } if part != kind || id != self.id(code) => {
                self.invalid(code, kind, format!("no {part} found for {id}"))
            }
            other => other,
        })?;
        field(&mut lock(self.cache)).insert(key, object.clone());
        Ok(object)
    }
}

/// Opens the caches. A panic of another thread cannot leave them half done.
fn lock(cache: &Mutex<Cache>) -> MutexGuard<'_, Cache> {
    cache.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Objects kept in memory, by `(authority, code)`.
#[derive(Debug, Default)]
struct Cache {
    extent: HashMap<Key, projrs_core::metadata::Extent>,
    unit: HashMap<Key, projrs_core::unit::UnitOfMeasure>,
    meridian: HashMap<Key, projrs_core::datum::PrimeMeridian>,
    ellipsoid: HashMap<Key, projrs_core::datum::EllipsoidDefinition>,
    geodetic_datum: HashMap<Key, Arc<projrs_core::datum::GeodeticDatum>>,
    geodetic_pair: HashMap<Key, DatumRef<projrs_core::datum::GeodeticDatum>>,
    vertical_datum: HashMap<Key, Arc<projrs_core::datum::VerticalDatum>>,
    vertical_pair: HashMap<Key, DatumRef<projrs_core::datum::VerticalDatum>>,
    engineering_datum: HashMap<Key, Arc<projrs_core::datum::EngineeringDatum>>,
    system: HashMap<Key, projrs_core::coordinate_system::CoordinateSystem>,
    conversion: HashMap<Key, Arc<projrs_core::conversion::Conversion>>,
    geodetic_crs: HashMap<Key, Arc<GeodeticCrs>>,
    vertical_crs: HashMap<Key, Arc<projrs_core::crs::VerticalCrs>>,
    engineering_crs: HashMap<Key, Arc<projrs_core::crs::EngineeringCrs>>,
    projected_crs: HashMap<Key, Arc<projrs_core::crs::ProjectedCrs>>,
    derived_crs: HashMap<Key, Arc<projrs_core::crs::DerivedProjectedCrs>>,
    compound_crs: HashMap<Key, Arc<projrs_core::crs::CompoundCrs>>,
    /// The geodetic CRSs on a datum, by the authority of the search and the
    /// datum.
    crs_on_datum: HashMap<(String, AuthorityCode), Vec<AuthorityCode>>,
    /// The aliases of the datum with a name.
    datum_aliases: HashMap<String, Vec<String>>,
}

/// How many results of a search are kept. Their keys can come from a user.
const MAX_CACHED_SEARCHES: usize = 4096;

impl<R: RowSource> ObjectCatalog<R> {
    /// The geodetic CRSs on a datum, of any kind.
    fn crs_ids_on_datum(
        &self,
        authority: &str,
        datum: &AuthorityCode,
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        cached_search(
            &self.cache,
            (authority.to_owned(), datum.clone()),
            |cache| &mut cache.crs_on_datum,
            || self.search(authority).geodetic_ids_from_datum(datum, ""),
        )
        .map_err(source)
    }
}

/// Returns the stored result of a search, or runs it.
fn cached_search<K: Eq + Hash, T: Clone>(
    cache: &Mutex<Cache>,
    key: K,
    field: impl Fn(&mut Cache) -> &mut HashMap<K, T>,
    search: impl FnOnce() -> Result<T, DatabaseError>,
) -> Result<T, DatabaseError> {
    if let Some(found) = field(&mut lock(cache)).get(&key) {
        return Ok(found.clone());
    }
    let found = search()?;
    let mut cache = lock(cache);
    let entries = field(&mut cache);
    if entries.len() >= MAX_CACHED_SEARCHES {
        entries.clear();
    }
    entries.insert(key, found.clone());
    Ok(found)
}

/// A cache key.
type Key = (String, String);

pub(super) fn key(authority: &str, code: &str) -> Key {
    (authority.to_owned(), code.to_owned())
}

/// Maps a database failure to [`CatalogError::Source`].
pub(super) fn source(error: DatabaseError) -> CatalogError {
    CatalogError::Source(Box::new(error))
}

impl<R: RowSource> Catalog for ObjectCatalog<R> {
    fn crs(&self, id: &AuthorityCode) -> Result<Crs, CatalogError> {
        self.builder(id.authority()).crs(id.code())
    }

    fn coordinate_metadata(&self, id: &AuthorityCode) -> Result<CoordinateMetadata, CatalogError> {
        self.builder(id.authority()).coordinate_metadata(id.code())
    }

    fn non_deprecated(
        &self,
        kind: ObjectKind,
        id: &AuthorityCode,
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        self.builder(id.authority()).non_deprecated(kind, id.code())
    }

    fn correct_towgs84(&self, values: &mut [f64; 7]) -> Result<(), CatalogError> {
        self.corrected_towgs84(values)
    }

    fn metadata(&self, key: &str) -> Result<Option<String>, CatalogError> {
        self.search("").metadata(key).map_err(source)
    }

    fn authority_and_version(
        &self,
        versioned: &str,
    ) -> Result<Option<(String, String)>, CatalogError> {
        self.search("")
            .authority_and_version(versioned)
            .map_err(source)
    }

    fn versioned_authority(
        &self,
        authority: &str,
        version: &str,
    ) -> Result<Option<String>, CatalogError> {
        self.search("")
            .versioned_authority(authority, version)
            .map_err(source)
    }

    fn versioned_authorities_from_name(
        &self,
        authority: &str,
    ) -> Result<Vec<String>, CatalogError> {
        self.search("")
            .versioned_authorities(authority)
            .map_err(source)
    }
}

impl<R: RowSource> ObjectCatalog<R> {
    /// An extent.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn extent(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<projrs_core::metadata::Extent, CatalogError> {
        self.builder(authority).extent(code)
    }

    /// A unit of measure.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn unit_of_measure(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<projrs_core::unit::UnitOfMeasure, CatalogError> {
        self.builder(authority).unit(code)
    }

    /// A prime meridian.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn prime_meridian(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<projrs_core::datum::PrimeMeridian, CatalogError> {
        self.builder(authority).prime_meridian(code)
    }

    /// An ellipsoid.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn ellipsoid(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<projrs_core::datum::EllipsoidDefinition, CatalogError> {
        self.builder(authority).ellipsoid(code)
    }

    /// A geodetic datum, with an ensemble turned into a plain datum.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn geodetic_datum(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<Arc<projrs_core::datum::GeodeticDatum>, CatalogError> {
        self.builder(authority).geodetic_datum(code)
    }

    /// A vertical datum, with an ensemble turned into a plain datum.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn vertical_datum(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<Arc<projrs_core::datum::VerticalDatum>, CatalogError> {
        self.builder(authority).vertical_datum(code)
    }

    /// An engineering datum.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn engineering_datum(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<Arc<projrs_core::datum::EngineeringDatum>, CatalogError> {
        self.builder(authority).engineering_datum(code)
    }

    /// A datum of any geodetic, vertical, or engineering kind.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn datum(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<projrs_core::datum::Datum, CatalogError> {
        self.builder(authority).datum(code)
    }

    /// A datum ensemble of a known table, or of either kind.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn datum_ensemble(
        &self,
        authority: &str,
        code: &str,
        table: &str,
    ) -> Result<Arc<projrs_core::datum::DatumEnsemble>, CatalogError> {
        self.builder(authority).datum_ensemble(code, table)
    }

    /// A coordinate system.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn coordinate_system(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<projrs_core::coordinate_system::CoordinateSystem, CatalogError> {
        self.builder(authority).coordinate_system(code)
    }

    /// A conversion.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn conversion(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<Arc<projrs_core::conversion::Conversion>, CatalogError> {
        self.builder(authority).conversion(code)
    }

    /// A coordinate operation: a conversion or a transformation, also a
    /// concatenated one.
    ///
    /// With `use_proj_grid_names`, the grid file names of the authority are
    /// replaced with those of the files that PROJ distributes.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken, or if the parts of the
    /// operation do not fit together.
    pub fn coordinate_operation(
        &self,
        authority: &str,
        code: &str,
        use_proj_grid_names: bool,
    ) -> Result<projrs_core::conversion::CoordinateOperation, CatalogError> {
        self.builder(authority).coordinate_operation(
            code,
            operation::Place::Alone,
            use_proj_grid_names,
        )
    }

    /// A geodetic CRS.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn geodetic_crs(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<Arc<GeodeticCrs>, CatalogError> {
        self.builder(authority).geodetic_crs(code)
    }

    /// A geographic CRS: a geodetic CRS of a geographic type.
    ///
    /// # Errors
    /// Returns an error if the row is missing, not geographic, or broken.
    pub fn geographic_crs(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<Arc<GeodeticCrs>, CatalogError> {
        self.builder(authority).geographic_crs_by_code(code)
    }

    /// A vertical CRS.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn vertical_crs(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<Arc<projrs_core::crs::VerticalCrs>, CatalogError> {
        self.builder(authority).vertical_crs(code)
    }

    /// An engineering CRS.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn engineering_crs(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<Arc<projrs_core::crs::EngineeringCrs>, CatalogError> {
        self.builder(authority).engineering_crs(code)
    }

    /// A projected CRS.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn projected_crs(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<Arc<projrs_core::crs::ProjectedCrs>, CatalogError> {
        self.builder(authority).projected_crs(code)
    }

    /// A derived projected CRS.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn derived_projected_crs(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<Arc<projrs_core::crs::DerivedProjectedCrs>, CatalogError> {
        self.builder(authority).derived_projected_crs(code)
    }

    /// A compound CRS.
    ///
    /// # Errors
    /// Returns an error if the row is missing or broken.
    pub fn compound_crs(
        &self,
        authority: &str,
        code: &str,
    ) -> Result<Arc<projrs_core::crs::CompoundCrs>, CatalogError> {
        self.builder(authority).compound_crs(code)
    }

    /// An arbitrary object by code.
    ///
    /// # Errors
    /// Returns an error if the row is missing, ambiguous, or broken.
    pub fn object(&self, authority: &str, code: &str) -> Result<ObjectValue, CatalogError> {
        self.builder(authority).object(code)
    }

    /// The `text_definition` column of a table.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn text_definition(
        &self,
        authority: &str,
        table: &str,
        code: &str,
    ) -> Result<String, CatalogError> {
        self.builder(authority).text_definition(table, code)
    }
}
