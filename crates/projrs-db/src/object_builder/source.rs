// Upstream: PROJ/src/iso19111/factory.cpp

//! [`CrsSource`] and [`AliasSource`] on top of rows.
//!
//! These traits have no errors. A failure to read counts as nothing found.

use projrs_core::catalog::{AuthorityCode, Catalog, ObjectKind};
use projrs_core::crs::{Crs, CrsKind, CrsSource, GeodeticCrs, NamedKind, VerticalCrs};
use projrs_core::datum::GeodeticDatum;
use projrs_core::metadata::Identifier;
use projrs_core::object::AliasSource;

use crate::identify::AuthorityCatalog;
use crate::row::{RowSource, TableId};
use crate::search::{AliasOrigin, NameQuery, NameTable, ObjectType};

use super::{ObjectCatalog, cached_search};

const DATUMS: NameTable = NameTable::Table(TableId::GeodeticDatum);

/// Where the aliases of a kind are, and which objects a name search finds.
const fn tables(kind: NamedKind) -> (NameTable, ObjectType) {
    let (table, kind) = match kind {
        NamedKind::PrimeMeridian => (TableId::PrimeMeridian, ObjectType::PrimeMeridian),
        NamedKind::Ellipsoid => (TableId::Ellipsoid, ObjectType::Ellipsoid),
        NamedKind::GeodeticDatum => (TableId::GeodeticDatum, ObjectType::GeodeticDatum),
        NamedKind::VerticalDatum => (TableId::VerticalDatum, ObjectType::VerticalDatum),
        NamedKind::GeodeticCrs => (TableId::GeodeticCrs, ObjectType::GeodeticCrs),
        NamedKind::Geographic3dCrs => {
            return (NameTable::Geographic3dCrs, ObjectType::Geographic3dCrs);
        }
        NamedKind::ProjectedCrs => (TableId::ProjectedCrs, ObjectType::ProjectedCrs),
        NamedKind::VerticalCrs => (TableId::VerticalCrs, ObjectType::VerticalCrs),
    };
    (NameTable::Table(table), kind)
}

fn identifier(id: &AuthorityCode) -> Identifier {
    Identifier::new(id.authority(), id.code())
}

fn authority_code(id: &Identifier) -> Option<AuthorityCode> {
    Some(AuthorityCode::new(id.code_space()?, id.code()))
}

impl<R: RowSource> ObjectCatalog<R> {
    fn found_by_name(
        &self,
        kind: ObjectType,
        authority: &str,
        name: &str,
        query: NameQuery<'_>,
    ) -> Vec<AuthorityCode> {
        let types = [kind];
        let query = NameQuery {
            types: &types,
            ..query
        };
        self.search(authority)
            .objects_by_name(name, &query)
            .unwrap_or_default()
            .into_iter()
            .map(|found| found.id)
            .collect()
    }
}

impl<R: RowSource> CrsSource for ObjectCatalog<R> {
    fn split_authority(&self, versioned: &str) -> Option<(String, String)> {
        Catalog::authority_and_version(self, versioned)
            .ok()
            .flatten()
    }

    fn geographic_crs(&self, authority: &str, name: &str, axes: usize) -> Option<GeodeticCrs> {
        self.builder(authority).geographic_crs(name, axes)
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
        self.non_deprecated(kind, &id)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|target| self.crs(&target).ok())
            .collect()
    }

    fn alias_of_name(&self, kind: NamedKind, name: &str, origin: &str) -> Option<String> {
        self.search("")
            .alias_of_name(tables(kind).0, name, origin)
            .ok()?
    }

    fn aliases(&self, kind: NamedKind, id: &Identifier, origin: &str) -> Vec<String> {
        let Some(id) = authority_code(id) else {
            return Vec::new();
        };
        self.search("")
            .aliases(tables(kind).0, &id, Some(AliasOrigin::From(origin)))
            .unwrap_or_default()
    }

    fn ids_of_name(
        &self,
        kind: NamedKind,
        authority: &str,
        name: &str,
        uses_aliases: bool,
    ) -> Vec<Identifier> {
        let query = NameQuery {
            use_aliases: uses_aliases,
            ..NameQuery::default()
        };
        self.found_by_name(tables(kind).1, authority, name, query)
            .iter()
            .map(identifier)
            .collect()
    }

    fn geodetic_crs_of_name(&self, authority: &str, name: &str) -> Vec<GeodeticCrs> {
        let query = NameQuery {
            use_aliases: false,
            ..NameQuery::default()
        };
        self.found_by_name(ObjectType::GeodeticCrs, authority, name, query)
            .iter()
            .filter_map(|id| match self.crs(id) {
                Ok(Crs::Geodetic(crs)) => Some(crs),
                Ok(Crs::Bound(bound)) => match bound.base().as_ref() {
                    Crs::Geodetic(crs) => Some(crs.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    fn geodetic_datums_of_name(
        &self,
        name: &str,
        approximate: bool,
        limit: Option<usize>,
    ) -> Vec<GeodeticDatum> {
        let query = NameQuery {
            approximate,
            limit,
            ..NameQuery::default()
        };
        self.found_by_name(ObjectType::GeodeticDatum, "", name, query)
            .iter()
            .filter_map(|id| self.builder(id.authority()).geodetic_datum(id.code()).ok())
            .map(|datum| (*datum).clone())
            .collect()
    }

    fn esri_height_crs(&self, datum: &Identifier) -> Vec<VerticalCrs> {
        let Some(datum) = authority_code(datum) else {
            return Vec::new();
        };
        // The datum of such a CRS has a code that names the geodetic one.
        let code = format!("from_geogdatum_{}_{}", datum.authority(), datum.code());
        self.search("")
            .vertical_ids_from_datum(&AuthorityCode::new("ESRI", code))
            .unwrap_or_default()
            .iter()
            .filter_map(|id| self.builder(id.authority()).vertical_crs(id.code()).ok())
            .map(|crs| (*crs).clone())
            .collect()
    }

    fn esri_projected_crs(&self, code: &str) -> Option<(Crs, String)> {
        let definition = self
            .text_definition("ESRI", "projected_crs", code)
            .ok()
            .filter(|definition| definition.starts_with("PROJCS"))?;
        let crs = self.crs(&AuthorityCode::new("ESRI", code)).ok()?;
        Some((crs, definition))
    }

    fn epsg_match(&self, crs: &Crs) -> Option<Crs> {
        let catalog = AuthorityCatalog::new(self, Identifier::EPSG);
        match crs.identify(Some(&catalog)).ok()?.as_slice() {
            [found] if found.confidence == 100 => Some(found.crs.clone()),
            _ => None,
        }
    }
}

impl<R: RowSource> AliasSource for ObjectCatalog<R> {
    fn datum_name(&self, id: &Identifier) -> Option<String> {
        let id = AuthorityCode::new(id.code_space()?, id.code());
        self.search("").name(DATUMS, &id).ok()?
    }

    fn datum_aliases(&self, id: &Identifier) -> Vec<String> {
        let Some(authority) = id.code_space() else {
            return Vec::new();
        };
        self.search("")
            .aliases(DATUMS, &AuthorityCode::new(authority, id.code()), None)
            .unwrap_or_default()
    }

    fn datum_aliases_by_name(&self, name: &str) -> Vec<String> {
        cached_search(
            &self.cache,
            name.to_owned(),
            |cache| &mut cache.datum_aliases,
            || self.search("").aliases_of_name(DATUMS, name, None),
        )
        .unwrap_or_default()
    }
}
