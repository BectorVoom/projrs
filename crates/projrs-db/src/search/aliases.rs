// Upstream: PROJ/src/iso19111/factory.cpp

//! Names, aliases, and replacements of objects.

use projrs_core::catalog::AuthorityCode;
use projrs_core::metadata::is_equivalent_name;

use crate::DatabaseError;
use crate::row::{IndexId, Row, RowSource, TableId, Value};
use crate::values::{is_set, text};

use super::{Search, id_at, key_of, table_called};

/// Where a name is looked up.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NameTable {
    /// All rows of a table. Only geographic 2D CRSs of
    /// [`TableId::GeodeticCrs`] are found by name, as in upstream.
    Table(TableId),
    /// The geographic 3D CRSs.
    Geographic3dCrs,
}

impl NameTable {
    const fn table(self) -> TableId {
        match self {
            Self::Table(table) => table,
            Self::Geographic3dCrs => TableId::GeodeticCrs,
        }
    }

    /// The CRS type that a row must have.
    const fn crs_type(self) -> Option<&'static str> {
        match self {
            Self::Table(TableId::GeodeticCrs) => Some("geographic 2D"),
            Self::Table(_) => None,
            Self::Geographic3dCrs => Some("geographic 3D"),
        }
    }
}

/// Which aliases to list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AliasOrigin<'a> {
    /// The aliases from one source, such as `ESRI`.
    From(&'a str),
    /// All aliases but the ones that EPSG no longer has.
    NotOldEpsg,
}

/// An object found by an alias.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OfficialName {
    /// The official name.
    pub name: String,
    /// The table of the object.
    pub table: TableId,
    /// The identifier of the object.
    pub id: AuthorityCode,
}

impl<R: RowSource + ?Sized> Search<'_, R> {
    /// Returns whether an object of a table has exactly this official name.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn is_known_name(&self, table: TableId, name: &str) -> Result<bool, DatabaseError> {
        Ok(!self.rows_named(table, name)?.is_empty())
    }

    /// Returns the official name of an object.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn name(
        &self,
        table: NameTable,
        id: &AuthorityCode,
    ) -> Result<Option<String>, DatabaseError> {
        let table = table.table();
        let row = self.object_row(table, id)?;
        Ok(row.map(|row| text(row.value(table.position("name"))).to_owned()))
    }

    /// Lists the aliases of an object.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn aliases(
        &self,
        table: NameTable,
        id: &AuthorityCode,
        origin: Option<AliasOrigin<'_>>,
    ) -> Result<Vec<String>, DatabaseError> {
        let [authority, code] = key_of(id);
        let key = [Value::text(table.table().view_name()), authority, code];
        let mut rows = self.rows.rows_by(IndexId::AliasByObject, &key)?;
        rows.retain(|row| {
            let source = text(row.value(4));
            match origin {
                None => true,
                Some(AliasOrigin::From(wanted)) => source == wanted,
                Some(AliasOrigin::NotOldEpsg) => source != "EPSG_OLD",
            }
        });
        let names: Vec<&str> = rows.iter().map(|row| text(row.value(3))).collect();
        if origin == Some(AliasOrigin::From("ESRI"))
            && let [first, second] = names.as_slice()
            && let Some(name) = esri_name(first, second)
        {
            return Ok(vec![name.to_owned()]);
        }
        Ok(names.into_iter().map(str::to_owned).collect())
    }

    /// Lists the aliases of the object with an official name, or with an alias
    /// of EPSG or PROJ that no other object has.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn aliases_of_name(
        &self,
        table: NameTable,
        name: &str,
        origin: Option<AliasOrigin<'_>>,
    ) -> Result<Vec<String>, DatabaseError> {
        let mut ids = self.ids_by_official_name(table, name)?;
        if ids.is_empty() {
            ids.extend(self.id_by_alias(table, name)?);
        }
        ids.first()
            .map_or_else(|| Ok(Vec::new()), |id| self.aliases(table, id, origin))
    }

    /// Returns the alias that a source has for an official name.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn alias_of_name(
        &self,
        table: NameTable,
        name: &str,
        source: &str,
    ) -> Result<Option<String>, DatabaseError> {
        let mut ids = self.ids_by_official_name(table, name)?;
        // EPSG gives the alias NAD83 to EPSG:4152, which is NAD83(HARN).
        if ids.is_empty() && !(name == "NAD83" && table == NameTable::Geographic3dCrs) {
            ids.extend(self.id_by_alias(table, name)?);
        }
        for id in ids {
            let aliases = self.aliases(table, &id, Some(AliasOrigin::From(source)))?;
            if let Some(alias) = aliases.into_iter().next() {
                return Ok(Some(alias));
            }
        }
        Ok(None)
    }

    /// Finds the object that has an alias. A current object comes before a
    /// deprecated one.
    ///
    /// The alias `source` is `ESRI` also for the older names of ESRI.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn official_name(
        &self,
        alias: &str,
        table: Option<TableId>,
        source: Option<&str>,
    ) -> Result<Option<OfficialName>, DatabaseError> {
        let rows = match table {
            Some(table) => {
                let key = [Value::text(table.view_name()), Value::text(alias)];
                self.rows.rows_by(IndexId::AliasByName, &key)?
            }
            None => self.rows.scan(TableId::AliasName)?,
        };
        let mut best: Option<(bool, OfficialName)> = None;
        for row in rows.iter().filter(|row| text(row.value(3)) == alias) {
            let origin = text(row.value(4));
            let is_wanted = source
                .is_none_or(|source| origin == source || source == "ESRI" && origin == "ESRI_OLD");
            if is_wanted
                && let Some((is_deprecated, found)) = self.aliased_object(row)?
                && best.as_ref().is_none_or(|best| best.0 && !is_deprecated)
            {
                best = Some((is_deprecated, found));
            }
        }
        Ok(best.map(|(_, found)| found))
    }

    /// Finds the first object with an alias that is equivalent to a name.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn official_name_of_similar(
        &self,
        alias: &str,
        table: Option<TableId>,
        source: Option<&str>,
    ) -> Result<Option<OfficialName>, DatabaseError> {
        let rows = self.rows.scan(TableId::AliasName)?;
        let row = rows.iter().find(|row| {
            table.is_none_or(|table| table.view_name() == text(row.value(0)))
                && source.is_none_or(|source| source == text(row.value(4)))
                && is_equivalent_name(text(row.value(3)), alias)
        });
        let Some(row) = row else {
            return Ok(None);
        };
        Ok(self.aliased_object(row)?.map(|(_, found)| found))
    }

    /// Lists the replacements of a deprecated object.
    ///
    /// If PROJ has replacements of its own, the others do not count.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn non_deprecated(
        &self,
        table: TableId,
        id: &AuthorityCode,
    ) -> Result<Vec<AuthorityCode>, DatabaseError> {
        let [authority, code] = key_of(id);
        let key = [Value::text(table.view_name()), authority, code];
        let mut rows = self.rows.rows_by(IndexId::DeprecationByObject, &key)?;
        let is_from_proj = |row: &Row| text(row.value(5)) == "PROJ";
        if rows.iter().any(is_from_proj) {
            rows.retain(is_from_proj);
        }
        Ok(rows.iter().map(|row| id_at(row, 3)).collect())
    }

    /// The authorities whose operations may connect two authorities, in order
    /// of preference.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn allowed_authorities(
        &self,
        source: &str,
        target: &str,
    ) -> Result<Vec<String>, DatabaseError> {
        const ANY: &str = "any";
        for (source, target) in [(source, target), (source, ANY), (ANY, target), (ANY, ANY)] {
            let key = [Value::text(source), Value::text(target)];
            let row = self
                .rows
                .row(TableId::AuthorityToAuthorityPreference, &key)?;
            if let Some(row) = row {
                let names = text(row.value(2)).split(',');
                return Ok(names.map(str::to_owned).collect());
            }
        }
        Ok(Vec::new())
    }

    /// The objects with an official name, current ones first.
    fn ids_by_official_name(
        &self,
        table: NameTable,
        name: &str,
    ) -> Result<Vec<AuthorityCode>, DatabaseError> {
        let rows_of = table.table();
        let [types, deprecated] = ["type", "deprecated"].map(|c| rows_of.position(c));
        let mut rows = self.rows_named(rows_of, name)?;
        rows.retain(|row| {
            table
                .crs_type()
                .is_none_or(|wanted| text(row.value(types)) == wanted)
        });
        rows.sort_by_key(|row| is_set(row.value(deprecated)));
        Ok(rows.iter().map(|row| id_at(row, 0)).collect())
    }

    /// The rows with exactly this name, in the order of the table.
    pub(crate) fn rows_named(&self, table: TableId, name: &str) -> Result<Vec<Row>, DatabaseError> {
        if let Some(index) = IndexId::by_name(table) {
            return self.rows.rows_by(index, &[Value::text(name)]);
        }
        let column = table.position("name");
        let mut rows = self.rows.scan(table)?;
        rows.retain(|row| text(row.value(column)) == name);
        Ok(rows)
    }

    /// The object with an alias of EPSG or PROJ, if it is the only one.
    fn id_by_alias(
        &self,
        table: NameTable,
        alias: &str,
    ) -> Result<Option<AuthorityCode>, DatabaseError> {
        let key = [Value::text(table.table().view_name()), Value::text(alias)];
        let mut rows = self.rows.rows_by(IndexId::AliasByName, &key)?;
        rows.retain(|row| matches!(text(row.value(4)), "EPSG" | "PROJ"));
        Ok(match rows.as_slice() {
            [row] => Some(id_at(row, 1)),
            _ => None,
        })
    }

    /// The object of a row of aliases, and whether it is deprecated.
    fn aliased_object(&self, alias: &Row) -> Result<Option<(bool, OfficialName)>, DatabaseError> {
        let table = table_called(text(alias.value(0)))?;
        let id = id_at(alias, 1);
        let Some(row) = self.object_row(table, &id)? else {
            return Ok(None);
        };
        let name = text(row.value(table.position("name"))).to_owned();
        let is_deprecated = is_set(row.value(table.position("deprecated")));
        Ok(Some((is_deprecated, OfficialName { name, table, id })))
    }
}

/// The current name if one of two names is the older spelling of the other.
///
/// The database has both for names with square brackets.
fn esri_name<'a>(first: &'a str, second: &'a str) -> Option<&'a str> {
    let (current, old) = if second.contains('[') {
        (second, first)
    } else {
        (first, second)
    };
    let spelled_as_before = current.replace(['[', ']'], "").replace('-', "_");
    (spelled_as_before == old).then_some(current)
}
