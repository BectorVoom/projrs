// Upstream: PROJ/src/iso19111/factory.cpp

//! Lists and name search over rows.
//!
//! Upstream does this with SQL. Here it is Rust code on top of [`RowSource`],
//! so both catalogs share it and give the same results in the same order.

mod aliases;
mod candidates;
mod candidates_projected;
mod codes;
mod crs_list;
mod grids;
mod lists;
mod name_lists;
mod names;
mod text;
mod towgs84;
mod versions;

use projrs_core::catalog::AuthorityCode;

use crate::DatabaseError;
use crate::row::{Row, RowSource, TableId, Value};
use crate::values::{code_value, row_text, text};

pub use aliases::{AliasOrigin, NameTable, OfficialName};
pub use codes::ObjectType;
pub use crs_list::{AreaFilter, AreaRelation, CrsFilter, CrsInfo};
pub use grids::GridRecord;
pub use lists::{BodyInfo, UnitInfo, pseudo_area};
pub(crate) use name_lists::NameLists;
pub use names::{NameMatch, NameQuery};

/// Lists and name search, for one authority or all of them.
#[derive(Debug)]
pub struct Search<'a, R: RowSource + ?Sized> {
    rows: &'a R,
    authority: &'a str,
    names: Option<&'a NameLists>,
}

impl<R: RowSource + ?Sized> Clone for Search<'_, R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R: RowSource + ?Sized> Copy for Search<'_, R> {}

impl<'a, R: RowSource + ?Sized> Search<'a, R> {
    /// Searches the objects of `authority`, or of all authorities if it is
    /// empty or `any`.
    #[must_use]
    pub const fn new(rows: &'a R, authority: &'a str) -> Self {
        Self {
            rows,
            authority,
            names: None,
        }
    }

    /// Keeps the names that are read, for rows that do not change.
    pub(crate) const fn with_names(mut self, names: &'a NameLists) -> Self {
        self.names = Some(names);
        self
    }

    /// Whether the authority of a row is searched.
    fn allows(&self, authority: &str) -> bool {
        matches!(self.authority, "" | "any") || self.authority == authority
    }

    /// The rows of a table that start with a searched authority.
    fn allowed_rows(&self, table: TableId) -> Result<Vec<Row>, DatabaseError> {
        let mut rows = self.rows.scan(table)?;
        rows.retain(|row| self.allows(text(row.value(0))));
        Ok(rows)
    }

    /// The row of an object, whatever the authority of the search is.
    fn object_row(&self, table: TableId, id: &AuthorityCode) -> Result<Option<Row>, DatabaseError> {
        self.rows.row(table, &key_of(id))
    }
}

fn key_of(id: &AuthorityCode) -> [Value; 2] {
    [Value::text(id.authority()), code_value(id.code())]
}

/// The identifier in two neighboring columns.
fn id_at(row: &Row, column: usize) -> AuthorityCode {
    AuthorityCode::new(text(row.value(column)), row_text(row.value(column + 1)))
}

/// Finds a table by its SQL name or the name of its view.
fn table_called(name: &str) -> Result<TableId, DatabaseError> {
    TableId::ALL
        .iter()
        .copied()
        .find(|table| table.view_name() == name || table.name() == name)
        .ok_or_else(|| DatabaseError::UnknownTable {
            name: name.to_owned(),
        })
}
