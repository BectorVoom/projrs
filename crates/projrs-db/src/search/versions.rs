// Upstream: PROJ/src/iso19111/factory.cpp

//! Authorities with a version, such as `IAU_2015`.

use crate::DatabaseError;
use crate::row::{IndexId, Row, RowSource, TableId, Value};
use crate::values::{row_text, text};

use super::Search;

impl<R: RowSource + ?Sized> Search<'_, R> {
    /// Splits a name such as `IAU_2015` into authority and version.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn authority_and_version(
        &self,
        versioned: &str,
    ) -> Result<Option<(String, String)>, DatabaseError> {
        let key = [Value::text(versioned)];
        let row = self.rows.row(TableId::VersionedAuthNameMapping, &key)?;
        Ok(row.map(|row| (text(row.value(1)).to_owned(), row_text(row.value(2)))))
    }

    /// Finds the name for an authority and a version.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn versioned_authority(
        &self,
        authority: &str,
        version: &str,
    ) -> Result<Option<String>, DatabaseError> {
        let rows = self.versions(authority)?;
        let row = rows.iter().find(|row| row_text(row.value(2)) == version);
        Ok(row.map(|row| text(row.value(0)).to_owned()))
    }

    /// Lists the names of all versions of an authority, in rising priority.
    ///
    /// The comment of upstream says falling, but its code sorts this way.
    ///
    /// # Errors
    /// Returns an error if reading the rows fails.
    pub fn versioned_authorities(&self, authority: &str) -> Result<Vec<String>, DatabaseError> {
        let mut rows = self.versions(authority)?;
        rows.sort_by(|a, b| a.value(3).compare(b.value(3)));
        let names = rows.iter().map(|row| text(row.value(0)).to_owned());
        Ok(names.collect())
    }

    fn versions(&self, authority: &str) -> Result<Vec<Row>, DatabaseError> {
        self.rows
            .rows_by(IndexId::VersionedAuthNameByName, &[Value::text(authority)])
    }
}
