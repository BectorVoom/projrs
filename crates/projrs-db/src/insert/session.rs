// Upstream: PROJ/src/iso19111/factory.cpp
//
//! Owned insert session over a row source.

use crate::DatabaseError;
use crate::row::{IndexId, Row, RowSource, TableId, Value, sort_rows};

/// A row to add to a table during a session.
#[derive(Clone, Debug, PartialEq)]
pub struct InsertRow {
    /// The table.
    pub table: TableId,
    /// The row values, in table column order.
    pub row: Row,
}

/// A session that collects rows for inserted objects.
///
/// New rows are visible through [`RowSource`] on top of the base source.
/// Each insert function returns its SQL statements and keeps only the rows.
/// Upstream runs the statements on an in-memory database; the rows are the
/// same data.
pub struct InsertSession<'a, R: ?Sized> {
    base: &'a R,
    rows: Vec<InsertRow>,
}

impl<'a, R: RowSource + ?Sized> InsertSession<'a, R> {
    /// Creates an empty session over `base`.
    #[must_use]
    pub fn new(base: &'a R) -> Self {
        Self {
            base,
            rows: Vec::new(),
        }
    }

    /// The rows written in this session.
    #[must_use]
    pub fn rows(&self) -> &[InsertRow] {
        &self.rows
    }

    /// Adds a row. The matching SQL statement is returned by the caller.
    pub fn push_row(&mut self, table: TableId, row: Row) {
        self.rows.push(InsertRow { table, row });
    }

    fn matching_rows(&self, table: TableId) -> Vec<Row> {
        let mut rows: Vec<Row> = self
            .rows
            .iter()
            .filter(|entry| entry.table == table)
            .map(|entry| entry.row.clone())
            .collect();
        sort_rows(table, &mut rows);
        rows
    }
}

impl<R: RowSource + ?Sized> RowSource for InsertSession<'_, R> {
    fn row(&self, table: TableId, key: &[Value]) -> Result<Option<Row>, DatabaseError> {
        let wanted = table.key_columns().len();
        if key.len() != wanted {
            return Err(DatabaseError::InvalidKey {
                table,
                expected: wanted,
                found: key.len(),
            });
        }
        // Upstream attaches the in-memory database LAST, so existing rows from
        // the base source are seen before session rows with the same key.
        if let Some(row) = self.base.row(table, key)? {
            return Ok(Some(row));
        }
        let key_positions = table.positions(table.key_columns());
        Ok(self.matching_rows(table).into_iter().find(|row| {
            key_positions
                .iter()
                .copied()
                .zip(key)
                .all(|(column, wanted)| row.value(column).compare(wanted).is_eq())
        }))
    }

    fn rows_by(&self, index: IndexId, key: &[Value]) -> Result<Vec<Row>, DatabaseError> {
        let wanted = index.columns().len();
        if key.len() > wanted {
            return Err(DatabaseError::InvalidKey {
                table: index.table(),
                expected: wanted,
                found: key.len(),
            });
        }
        let positions = index.table().positions(index.columns());
        let mut rows = self.base.rows_by(index, key)?;
        let mut extra: Vec<Row> = self
            .matching_rows(index.table())
            .into_iter()
            .filter(|row| {
                positions
                    .iter()
                    .copied()
                    .zip(key)
                    .all(|(column, wanted)| row.value(column).compare(wanted).is_eq())
            })
            .collect();
        // Session rows come after rows of the main/additional databases with the same key.
        rows.append(&mut extra);
        Ok(rows)
    }

    fn scan(&self, table: TableId) -> Result<Vec<Row>, DatabaseError> {
        let mut rows = self.base.scan(table)?;
        rows.extend(self.matching_rows(table));
        sort_rows(table, &mut rows);
        Ok(rows)
    }
}
