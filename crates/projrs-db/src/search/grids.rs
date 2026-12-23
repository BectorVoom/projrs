// Upstream: PROJ/src/iso19111/factory.cpp

//! What the database knows about a grid file.

use std::path::PathBuf;

use super::Search;
use crate::DatabaseError;
use crate::row::{IndexId, RowSource, TableId, Value};
use crate::values::{is_set, opt_text, text};

/// What is known about a grid file.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct GridRecord {
    /// The path of the file, if it was found.
    pub full_name: Option<PathBuf>,
    /// The package that has the file, or empty.
    pub package_name: String,
    /// Where the file can be downloaded, or empty.
    pub url: String,
    /// Whether `url` is the file itself, not a page about it.
    pub direct_download: bool,
    /// Whether the license is open.
    pub open_license: bool,
    /// Whether the file is on hand.
    pub is_available: bool,
}

impl<R: RowSource + ?Sized> Search<'_, R> {
    /// The other name of a grid file: the new one if `name` is the old one, and the old
    /// one otherwise.
    ///
    /// Upstream: `getProjGridName` for names without `.tif`, and `getOldProjGridName`
    /// for the others.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn other_grid_name(&self, name: &str) -> Result<Option<String>, DatabaseError> {
        let (index, column) = if name.contains(".tif") {
            (IndexId::GridByProjName, 2)
        } else {
            (IndexId::GridByOldProjName, 1)
        };
        let rows = self.rows.rows_by(index, &[Value::text(name)])?;
        let other = rows.first().map(|row| text(row.value(column)).to_owned());
        Ok(other.filter(|other| !other.is_empty()))
    }

    /// Looks up a grid by its PROJ name or its old PROJ name. `None` if the
    /// database does not know it. The grid `null` needs no file.
    ///
    /// `find` gives the path of a file that is on this computer. Unlike
    /// upstream, nothing is looked up on the network; `Context::grid_record` of the
    /// facade adds that.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn grid(
        &self,
        name: &str,
        find: &dyn Fn(&str) -> Option<PathBuf>,
    ) -> Result<Option<GridRecord>, DatabaseError> {
        if name == "null" {
            return Ok(Some(GridRecord {
                open_license: true,
                is_available: true,
                ..GridRecord::default()
            }));
        }
        let key = [Value::text(name)];
        let mut rows = self.rows.rows_by(IndexId::GridByProjName, &key)?;
        if rows.is_empty() {
            rows = self.rows.rows_by(IndexId::GridByOldProjName, &key)?;
        }
        let Some(row) = rows.first() else {
            return Ok(None);
        };
        let package_name = text(row.value(6)).to_owned();
        let package = if package_name.is_empty() {
            None
        } else {
            let key = [Value::text(package_name.as_str())];
            self.rows.row(TableId::GridPackages, &key)?
        };
        // The value of the grid, or of its package if the grid has none.
        let pick = |column: usize, package_column: usize| {
            opt_text(row.value(column))
                .filter(|value| !value.is_empty())
                .or_else(|| {
                    let package = package.as_ref()?;
                    opt_text(package.value(package_column))
                })
                .unwrap_or_default()
        };
        let is_yes = |column: usize, package_column: usize| match row.value(column) {
            Value::Null => package
                .as_ref()
                .is_some_and(|package| is_set(package.value(package_column))),
            value => is_set(value),
        };
        let (current, old) = (text(row.value(1)), text(row.value(2)));
        let full_name = if current != old && old == name {
            find(current)
        } else {
            None
        };
        let full_name = full_name.or_else(|| find(name));
        Ok(Some(GridRecord {
            is_available: full_name.is_some(),
            full_name,
            package_name,
            url: pick(7, 2),
            direct_download: is_yes(8, 3),
            open_license: is_yes(9, 4),
        }))
    }
}
