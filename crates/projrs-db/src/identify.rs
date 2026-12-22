// Upstream: PROJ/src/iso19111/factory.cpp
// Upstream: PROJ/src/iso19111/crs.cpp

//! A catalog view for identification.
//!
//! [`AuthorityCatalog`] reads through [`RowSource`], with the searches of
//! [`Search`] and the objects of [`ObjectCatalog`]. It implements
//! [`IdentifyCatalog`], so the rules in `projrs-core` work with both row
//! sources. There is no SQL in this module.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use projrs_core::catalog::{AuthorityCode, CatalogError};
use projrs_core::crs::{CompoundCrs, GeodeticCrs, ProjectedCrs, VerticalCrs};
use projrs_core::datum::{EllipsoidDefinition, GeodeticDatum};
use projrs_core::identification::{IdentifyCatalog, NamedId};
use projrs_core::metadata::Identifier;
use projrs_core::object::AliasSource;

use crate::DatabaseError;
use crate::object_builder::ObjectCatalog;
use crate::row::RowSource;

/// A catalog limited to one authority, or to all of them when empty.
///
/// It remembers the datum aliases that it read, because identification asks
/// for the same ones many times.
#[derive(Debug)]
pub struct AuthorityCatalog<'a, R> {
    catalog: &'a ObjectCatalog<R>,
    authority: &'a str,
    aliases_by_name: Mutex<BTreeMap<String, Vec<String>>>,
}

impl<'a, R> AuthorityCatalog<'a, R> {
    /// Searches the objects of an authority.
    #[must_use]
    pub const fn new(catalog: &'a ObjectCatalog<R>, authority: &'a str) -> Self {
        Self {
            catalog,
            authority,
            aliases_by_name: Mutex::new(BTreeMap::new()),
        }
    }

    /// Searches the objects of all authorities.
    #[must_use]
    pub const fn all(catalog: &'a ObjectCatalog<R>) -> Self {
        Self::new(catalog, "")
    }

    /// The authority, with the known names in their usual case.
    fn authority_of(id: &AuthorityCode) -> (&str, &str) {
        let authority = id.authority();
        for known in [Identifier::EPSG, "ESRI", "PROJ"] {
            if authority.eq_ignore_ascii_case(known) {
                return (known, id.code());
            }
        }
        (authority, id.code())
    }
}

impl<R: RowSource> AliasSource for AuthorityCatalog<'_, R> {
    fn datum_name(&self, id: &Identifier) -> Option<String> {
        self.catalog.datum_name(id)
    }

    fn datum_aliases(&self, id: &Identifier) -> Vec<String> {
        self.catalog.datum_aliases(id)
    }

    fn datum_aliases_by_name(&self, name: &str) -> Vec<String> {
        // Only whole answers are stored, so a poisoned lock is still good.
        let known = || {
            self.aliases_by_name
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
        };
        if let Some(aliases) = known().get(name) {
            return aliases.clone();
        }
        let aliases = self.catalog.datum_aliases_by_name(name);
        known().insert(name.to_owned(), aliases.clone());
        aliases
    }
}

fn source(error: DatabaseError) -> CatalogError {
    CatalogError::Source(Box::new(error))
}

impl<R: RowSource> IdentifyCatalog for AuthorityCatalog<'_, R> {
    fn authority(&self) -> &str {
        self.authority
    }

    fn geodetic_by_id(&self, id: &AuthorityCode) -> Result<Arc<GeodeticCrs>, CatalogError> {
        let (authority, code) = Self::authority_of(id);
        self.catalog.geodetic_crs(authority, code)
    }

    fn vertical_by_id(&self, id: &AuthorityCode) -> Result<Arc<VerticalCrs>, CatalogError> {
        let (authority, code) = Self::authority_of(id);
        self.catalog.vertical_crs(authority, code)
    }

    fn projected_by_id(&self, id: &AuthorityCode) -> Result<Arc<ProjectedCrs>, CatalogError> {
        let (authority, code) = Self::authority_of(id);
        self.catalog.projected_crs(authority, code)
    }

    fn compound_by_id(&self, id: &AuthorityCode) -> Result<Arc<CompoundCrs>, CatalogError> {
        let (authority, code) = Self::authority_of(id);
        self.catalog.compound_crs(authority, code)
    }

    fn geodetic_datum_by_id(&self, id: &AuthorityCode) -> Result<Arc<GeodeticDatum>, CatalogError> {
        let (authority, code) = Self::authority_of(id);
        self.catalog.geodetic_datum(authority, code)
    }

    fn geodetic_ids_from_datum(
        &self,
        datum: &AuthorityCode,
        crs_type: &str,
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        self.catalog
            .search(self.authority)
            .geodetic_ids_from_datum(datum, crs_type)
            .map_err(source)
    }

    fn geodetic_ids_from_ellipsoid(
        &self,
        ellipsoid: &AuthorityCode,
        crs_type: &str,
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        self.catalog
            .search(self.authority)
            .geodetic_ids_from_ellipsoid(ellipsoid, crs_type)
            .map_err(source)
    }

    fn vertical_ids_from_datum(
        &self,
        datum: &AuthorityCode,
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        self.catalog
            .search(self.authority)
            .vertical_ids_from_datum(datum)
            .map_err(source)
    }

    fn ellipsoid_ids_like(
        &self,
        ellipsoid: &EllipsoidDefinition,
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        self.catalog
            .search(self.authority)
            .ellipsoid_ids_like(
                ellipsoid.semi_major_axis().si_value(),
                ellipsoid.computed_semi_minor_axis().si_value(),
                ellipsoid.computed_inverse_flattening(),
            )
            .map_err(source)
    }

    fn geodetic_datums_by_name(&self, name: &str) -> Result<Vec<Arc<GeodeticDatum>>, CatalogError> {
        let ids = self
            .catalog
            .search(self.authority)
            .geodetic_datum_ids_by_name(name)
            .map_err(source)?;
        let mut out = Vec::new();
        for id in ids {
            match self.geodetic_datum_by_id(&id) {
                Ok(datum) => out.push(datum),
                Err(CatalogError::Source(error)) => return Err(CatalogError::Source(error)),
                Err(_) => continue,
            }
        }
        Ok(out)
    }

    fn geodetic_ids_by_name(
        &self,
        name: &str,
        approximate: bool,
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        self.catalog
            .search(self.authority)
            .geodetic_ids_by_name(name, approximate)
            .map_err(source)
    }

    fn vertical_ids_by_name(
        &self,
        name: &str,
        approximate: bool,
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        self.catalog
            .search(self.authority)
            .vertical_ids_by_name(name, approximate)
            .map_err(source)
    }

    fn projected_ids_by_name(
        &self,
        name: &str,
        approximate: bool,
    ) -> Result<Vec<NamedId>, CatalogError> {
        self.catalog
            .search(self.authority)
            .projected_ids_by_name(name, approximate)
            .map_err(source)
    }

    fn compound_ids_by_name(
        &self,
        name: &str,
        approximate: bool,
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        self.catalog
            .search(self.authority)
            .compound_ids_by_name(name, approximate)
            .map_err(source)
    }

    fn projected_ids_from_existing(
        &self,
        crs: &ProjectedCrs,
        base: &[AuthorityCode],
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        self.catalog
            .search(self.authority)
            .projected_ids_from_existing(crs, base)
            .map_err(source)
    }

    fn compound_ids_from_existing(
        &self,
        horizontal: &[AuthorityCode],
        vertical: &[AuthorityCode],
    ) -> Result<Vec<AuthorityCode>, CatalogError> {
        self.catalog
            .search(self.authority)
            .compound_ids_from_existing(horizontal, vertical)
            .map_err(source)
    }
}
