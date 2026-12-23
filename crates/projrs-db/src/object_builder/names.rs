// Upstream: PROJ/src/iso19111/factory.cpp

//! What reading a text asks of the catalog.

use std::sync::Arc;

use projrs_core::catalog::{
    AuthorityCode, CatalogError, NameCatalog, NameHit, NameSearch, NameType, ObjectKind, Official,
};
use projrs_core::conversion::{Conversion, CoordinateOperation};
use projrs_core::coordinate_system::CoordinateSystem;
use projrs_core::crs::{GeodeticCrs, ProjectedCrs};
use projrs_core::datum::{Datum, DatumEnsemble, EllipsoidDefinition, GeodeticDatum, PrimeMeridian};

use crate::DatabaseError;
use crate::row::{RowSource, TableId};
use crate::search::{AliasOrigin, NameMatch, NameQuery, NameTable, ObjectType};
use crate::values::{row_text, text};

use super::{ObjectCatalog, source};

fn table_of(kind: ObjectKind) -> Option<TableId> {
    Some(match kind {
        ObjectKind::UnitOfMeasure => TableId::UnitOfMeasure,
        ObjectKind::Ellipsoid => TableId::Ellipsoid,
        ObjectKind::PrimeMeridian => TableId::PrimeMeridian,
        ObjectKind::GeodeticDatum => TableId::GeodeticDatum,
        ObjectKind::VerticalDatum => TableId::VerticalDatum,
        ObjectKind::GeodeticCrs => TableId::GeodeticCrs,
        ObjectKind::ProjectedCrs => TableId::ProjectedCrs,
        ObjectKind::VerticalCrs => TableId::VerticalCrs,
        _ => return None,
    })
}

fn object_type(name_type: NameType) -> ObjectType {
    match name_type {
        NameType::Crs => ObjectType::Crs,
        NameType::ProjectedCrs => ObjectType::ProjectedCrs,
        NameType::Ellipsoid => ObjectType::Ellipsoid,
        NameType::Datum => ObjectType::Datum,
        NameType::GeodeticDatum => ObjectType::GeodeticDatum,
        NameType::DatumEnsemble => ObjectType::DatumEnsemble,
        NameType::CoordinateOperation => ObjectType::CoordinateOperation,
    }
}

fn hit(found: NameMatch) -> NameHit {
    let kind = match found.table {
        TableId::PrimeMeridian => Some(ObjectKind::PrimeMeridian),
        TableId::Ellipsoid => Some(ObjectKind::Ellipsoid),
        TableId::GeodeticDatum | TableId::VerticalDatum if found.is_ensemble => {
            Some(ObjectKind::DatumEnsemble)
        }
        TableId::GeodeticDatum => Some(ObjectKind::GeodeticDatum),
        TableId::VerticalDatum => Some(ObjectKind::VerticalDatum),
        TableId::EngineeringDatum => Some(ObjectKind::EngineeringDatum),
        TableId::GeodeticCrs => Some(ObjectKind::GeodeticCrs),
        TableId::ProjectedCrs => Some(ObjectKind::ProjectedCrs),
        TableId::DerivedProjectedCrs => Some(ObjectKind::DerivedProjectedCrs),
        TableId::VerticalCrs => Some(ObjectKind::VerticalCrs),
        TableId::CompoundCrs => Some(ObjectKind::CompoundCrs),
        TableId::EngineeringCrs => Some(ObjectKind::EngineeringCrs),
        TableId::ConversionTable => Some(ObjectKind::Conversion),
        _ => None,
    };
    NameHit {
        kind,
        id: found.id,
        name: found.name,
        matched: found.matched_name,
    }
}

impl<R: RowSource> NameCatalog for ObjectCatalog<R> {
    fn official_name(
        &self,
        alias: &str,
        kind: ObjectKind,
        origin: &str,
    ) -> Result<Option<Official>, CatalogError> {
        let Some(table) = table_of(kind) else {
            return Ok(None);
        };
        let found = self
            .search("")
            .official_name(alias, Some(table), Some(origin))
            .map_err(source)?;
        Ok(found.map(|found| Official {
            name: found.name,
            id: found.id,
        }))
    }

    fn aliases(
        &self,
        kind: ObjectKind,
        id: Option<&AuthorityCode>,
        name: &str,
    ) -> Result<Vec<String>, CatalogError> {
        let Some(table) = table_of(kind).map(NameTable::Table) else {
            return Ok(Vec::new());
        };
        let search = self.search("");
        match id {
            Some(id) => search.aliases(table, id, Some(AliasOrigin::NotOldEpsg)),
            None => search.aliases_of_name(table, name, None),
        }
        .map_err(source)
    }

    fn datum_name(&self, id: &AuthorityCode) -> Result<Option<String>, CatalogError> {
        let table = NameTable::Table(TableId::GeodeticDatum);
        self.search("").name(table, id).map_err(source)
    }

    fn datum_aliases(&self, id: &AuthorityCode) -> Result<Vec<String>, CatalogError> {
        let table = NameTable::Table(TableId::GeodeticDatum);
        self.search("").aliases(table, id, None).map_err(source)
    }

    fn is_known_datum_name(&self, name: &str) -> Result<bool, CatalogError> {
        self.search("")
            .is_known_name(TableId::GeodeticDatum, name)
            .map_err(source)
    }

    fn find_by_name(
        &self,
        authority: &str,
        search: &NameSearch<'_>,
    ) -> Result<Vec<NameHit>, CatalogError> {
        let types: Vec<ObjectType> = search.types.iter().copied().map(object_type).collect();
        let query = NameQuery {
            types: &types,
            approximate: search.is_approximate,
            limit: search.limit,
            use_aliases: true,
        };
        let found = self
            .search(authority)
            .objects_by_name(search.name, &query)
            .map_err(source)?;
        Ok(found.into_iter().map(hit).collect())
    }

    fn authorities(&self) -> Result<Vec<String>, CatalogError> {
        let names = self.search("").authorities().map_err(source)?;
        Ok(names.into_iter().collect())
    }

    fn geodetic_crs(&self, id: &AuthorityCode) -> Result<Arc<GeodeticCrs>, CatalogError> {
        self.builder(id.authority()).geodetic_crs(id.code())
    }

    fn geographic_crs(&self, id: &AuthorityCode) -> Result<Arc<GeodeticCrs>, CatalogError> {
        self.builder(id.authority())
            .geographic_crs_by_code(id.code())
    }

    fn projected_crs(&self, id: &AuthorityCode) -> Result<Arc<ProjectedCrs>, CatalogError> {
        self.builder(id.authority()).projected_crs(id.code())
    }

    fn geographic_crs_by_name(
        &self,
        authority: &str,
        name: &str,
        axes: usize,
    ) -> Result<Option<GeodeticCrs>, CatalogError> {
        // A broken row is not a candidate, but a failing database is an error.
        let rows = self
            .search("")
            .rows_named(TableId::GeodeticCrs, name)
            .map_err(source)?;
        for row in &rows {
            let is_candidate =
                text(row.value(0)) == authority && text(row.value(4)).starts_with("geographic");
            if !is_candidate {
                continue;
            }
            match self
                .builder(authority)
                .geodetic_crs(&row_text(row.value(1)))
            {
                Ok(crs) if crs.is_geographic() && crs.coordinate_system().axes().len() == axes => {
                    return Ok(Some((*crs).clone()));
                }
                Err(problem @ CatalogError::Source(_)) => return Err(problem),
                _ => {}
            }
        }
        Ok(None)
    }

    fn geodetic_datum(&self, id: &AuthorityCode) -> Result<Arc<GeodeticDatum>, CatalogError> {
        self.builder(id.authority()).geodetic_datum(id.code())
    }

    fn datum(&self, id: &AuthorityCode) -> Result<Datum, CatalogError> {
        self.builder(id.authority()).datum(id.code())
    }

    fn datum_ensemble(&self, id: &AuthorityCode) -> Result<Arc<DatumEnsemble>, CatalogError> {
        self.builder(id.authority()).datum_ensemble(id.code(), "")
    }

    fn ellipsoid(&self, id: &AuthorityCode) -> Result<EllipsoidDefinition, CatalogError> {
        self.builder(id.authority()).ellipsoid(id.code())
    }

    fn prime_meridian(&self, id: &AuthorityCode) -> Result<PrimeMeridian, CatalogError> {
        self.builder(id.authority()).prime_meridian(id.code())
    }

    fn coordinate_system(&self, id: &AuthorityCode) -> Result<CoordinateSystem, CatalogError> {
        self.builder(id.authority()).coordinate_system(id.code())
    }

    fn conversion(&self, id: &AuthorityCode) -> Result<Arc<Conversion>, CatalogError> {
        self.builder(id.authority()).conversion(id.code())
    }

    fn coordinate_operation(
        &self,
        id: &AuthorityCode,
        use_proj_grid_names: bool,
    ) -> Result<CoordinateOperation, CatalogError> {
        ObjectCatalog::coordinate_operation(self, id.authority(), id.code(), use_proj_grid_names)
    }

    fn body_by_radius(
        &self,
        radius: f64,
        max_relative_difference: f64,
    ) -> Result<Option<String>, CatalogError> {
        match self
            .search("")
            .body_by_radius(radius, max_relative_difference)
        {
            Ok(name) => Ok(Some(name)),
            Err(DatabaseError::NoMatch | DatabaseError::SeveralMatches) => Ok(None),
            Err(problem) => Err(source(problem)),
        }
    }

    fn has_point_motion(&self, crs: &GeodeticCrs) -> Result<bool, CatalogError> {
        Ok(!self.point_motion_list(crs, "", false)?.is_empty())
    }
}

impl<R: RowSource> ObjectCatalog<R> {
    /// Upstream's `toWGS84AutocorrectWrongValues`.
    pub(super) fn corrected_towgs84(&self, values: &mut [f64; 7]) -> Result<(), CatalogError> {
        let corrected = self.search("").towgs84_with_rotations_corrected(*values);
        if let Some(corrected) = corrected.map_err(source)? {
            *values = corrected;
        }
        Ok(())
    }
}
