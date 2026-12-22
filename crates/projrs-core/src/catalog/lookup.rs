// Upstream: PROJ/src/iso19111/io.cpp

//! A catalog while one text is read.
//!
//! Upstream ignores most exceptions of its database. Here a thing that is not
//! there is ignored too, but a database that fails is remembered, and the
//! reader reports it at the end.

use std::sync::{Mutex, PoisonError};

use super::{AuthorityCode, CatalogError, NameCatalog, NameSearch, NameType, ObjectKind};
use crate::conversion::{OperationParameterValue, ParameterValue, codes};
use crate::crs::{Crs, CrsKind, CrsSource, GeodeticCrs};
use crate::datum::{CelestialBodySource, EllipsoidDefinition};
use crate::metadata::Identifier;
use crate::object::AliasSource;

/// A catalog and whether it failed.
pub(crate) struct Lookup<'a> {
    catalog: &'a dyn NameCatalog,
    failure: Mutex<Option<CatalogError>>,
}

/// The identifier of an object as the catalog wants it.
pub(crate) fn authority_code(id: &Identifier) -> Option<AuthorityCode> {
    Some(AuthorityCode::new(id.code_space()?, id.code()))
}

impl<'a> Lookup<'a> {
    pub(crate) fn new(catalog: &'a dyn NameCatalog) -> Self {
        Self {
            catalog,
            failure: Mutex::new(None),
        }
    }

    pub(crate) const fn catalog(&self) -> &'a dyn NameCatalog {
        self.catalog
    }

    /// The answer, or `None` if there is none or the database failed.
    pub(crate) fn get<T>(&self, answer: Result<T, CatalogError>) -> Option<T> {
        match answer {
            Ok(value) => Some(value),
            Err(CatalogError::Source(problem)) => {
                self.failure
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .get_or_insert(CatalogError::Source(problem));
                None
            }
            Err(_) => None,
        }
    }

    /// The first failure of the database.
    pub(crate) fn into_failure(self) -> Option<CatalogError> {
        self.failure
            .into_inner()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The official name that a source has for an alias, with its identifier.
    pub(crate) fn official(
        &self,
        alias: &str,
        kind: ObjectKind,
        source: &str,
    ) -> Option<super::Official> {
        self.get(self.catalog.official_name(alias, kind, source))?
    }

    /// The official ESRI name for an alias.
    pub(crate) fn esri(&self, alias: &str, kind: ObjectKind) -> Option<super::Official> {
        self.official(alias, kind, "ESRI")
    }

    /// The objects with a name.
    pub(crate) fn find(
        &self,
        authority: &str,
        name: &str,
        types: &[NameType],
        is_approximate: bool,
        limit: Option<usize>,
    ) -> Vec<super::NameHit> {
        let search = NameSearch {
            name,
            types,
            is_approximate,
            limit,
        };
        self.get(self.catalog.find_by_name(authority, &search))
            .unwrap_or_default()
    }

    /// Takes the parameter with the EPSG code of an interpolation CRS out of
    /// the values, and returns that CRS.
    pub(crate) fn take_interpolation_crs(
        &self,
        values: &mut Vec<OperationParameterValue>,
    ) -> Option<Crs> {
        for (index, value) in values.iter().enumerate() {
            let is_code = matches!(
                value.parameter.epsg_code(),
                Some(
                    codes::PARAMETER_EPSG_CODE_FOR_INTERPOLATION_CRS
                        | codes::PARAMETER_EPSG_CODE_FOR_HORIZONTAL_CRS
                )
            );
            let ParameterValue::Integer(code) = value.value else {
                continue;
            };
            if !is_code {
                continue;
            }
            let id = AuthorityCode::new(Identifier::EPSG, code.to_string());
            if let Some(crs) = self.get(self.catalog.geographic_crs(&id)) {
                values.remove(index);
                return Some((*crs).clone().into());
            }
        }
        None
    }
}

impl AliasSource for Lookup<'_> {
    fn datum_name(&self, id: &Identifier) -> Option<String> {
        self.get(self.catalog.datum_name(&authority_code(id)?))?
    }

    fn datum_aliases(&self, id: &Identifier) -> Vec<String> {
        authority_code(id)
            .and_then(|id| self.get(self.catalog.datum_aliases(&id)))
            .unwrap_or_default()
    }

    fn datum_aliases_by_name(&self, name: &str) -> Vec<String> {
        self.get(self.catalog.aliases(ObjectKind::GeodeticDatum, None, name))
            .unwrap_or_default()
    }
}

impl CrsSource for Lookup<'_> {
    fn geographic_crs(&self, authority: &str, name: &str, axes: usize) -> Option<GeodeticCrs> {
        self.get(self.catalog.geographic_crs_by_name(authority, name, axes))?
    }

    fn replacements(&self, kind: CrsKind, id: &Identifier) -> Vec<Crs> {
        let kind = match kind {
            CrsKind::Geodetic => ObjectKind::GeodeticCrs,
            CrsKind::Projected => ObjectKind::ProjectedCrs,
            CrsKind::Vertical => ObjectKind::VerticalCrs,
            CrsKind::Compound => ObjectKind::CompoundCrs,
            _ => return Vec::new(),
        };
        let Some(id) = authority_code(id) else {
            return Vec::new();
        };
        self.get(self.catalog.non_deprecated(kind, &id))
            .unwrap_or_default()
            .iter()
            .filter_map(|id| self.get(self.catalog.crs(id)))
            .collect()
    }
}

impl CelestialBodySource for Lookup<'_> {
    fn ellipsoid_by_name(&self, name: &str) -> Option<EllipsoidDefinition> {
        let hits = self.find("", name, &[NameType::Ellipsoid], true, Some(1));
        self.get(self.catalog.ellipsoid(&hits.first()?.id))
    }

    fn body_by_radius(&self, radius: f64, max_relative_difference: f64) -> Option<String> {
        self.get(self.catalog.body_by_radius(radius, max_relative_difference))?
    }
}
