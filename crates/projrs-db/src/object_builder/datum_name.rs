// Upstream: PROJ/src/iso19111/c_api.cpp

//! The name of a datum as the database writes it.

use projrs_core::catalog::{AuthorityCode, CatalogError};
use projrs_core::metadata::is_equivalent_name;

use super::{ObjectCatalog, source};
use crate::row::{RowSource, TableId};
use crate::search::{NameQuery, NameTable, ObjectType};

impl<R: RowSource> ObjectCatalog<R> {
    /// Gives the official name of a geodetic datum for a name from WKT 1, such
    /// as `North_American_Datum_1983`.
    ///
    /// A name without `_` comes back as it is, and so does a name that is not
    /// known.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn official_geodetic_datum_name(&self, name: &str) -> Result<String, CatalogError> {
        if name == "WGS_1984" {
            return Ok("World Geodetic System 1984".to_owned());
        }
        if !name.contains('_') {
            return Ok(name.to_owned());
        }
        let search = self.search("");
        let query = NameQuery {
            types: &[ObjectType::GeodeticDatum],
            approximate: true,
            limit: Some(1),
            ..NameQuery::default()
        };
        let found = search.objects_by_name(name, &query).map_err(source)?;
        let Some(datum) = found.first() else {
            return Ok(name.to_owned());
        };
        if is_equivalent_name(name, &datum.name) {
            return Ok(datum.name.clone());
        }
        let id = AuthorityCode::new(datum.id.authority(), datum.id.code());
        let table = NameTable::Table(TableId::GeodeticDatum);
        let aliases = search.aliases(table, &id, None).map_err(source)?;
        if aliases.iter().any(|alias| is_equivalent_name(name, alias)) {
            return Ok(datum.name.clone());
        }
        Ok(name.to_owned())
    }
}
