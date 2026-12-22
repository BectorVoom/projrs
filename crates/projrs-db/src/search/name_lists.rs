// Upstream: PROJ/src/iso19111/factory.cpp

//! The names of the objects, kept in memory between searches.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use crate::DatabaseError;
use crate::row::{IndexId, Row, RowSource, TableId, Value};
use crate::values::text;

use super::id_at;

/// The names in one table.
#[derive(Debug)]
pub(super) struct NameList {
    /// The rows of the table. The name is in column 2.
    pub(super) objects: Vec<Row>,
    /// The aliases with the row of their object, without the old names of EPSG.
    pub(super) aliases: Vec<(String, Row)>,
}

impl NameList {
    fn read<R: RowSource + ?Sized>(rows: &R, table: TableId) -> Result<Self, DatabaseError> {
        let objects = rows.scan(table)?;
        let mut by_id = HashMap::with_capacity(objects.len());
        for row in &objects {
            // The first row of an identifier counts, as in a lookup.
            by_id.entry(id_at(row, 0)).or_insert(row);
        }
        let key = [Value::text(table.view_name())];
        let aliases = rows
            .rows_by(IndexId::AliasByObject, &key)?
            .iter()
            .filter(|alias| text(alias.value(4)) != "EPSG_OLD")
            .filter_map(|alias| {
                let object = by_id.get(&id_at(alias, 1))?;
                Some((text(alias.value(3)).to_owned(), Row::clone(object)))
            })
            .collect();
        Ok(Self { objects, aliases })
    }
}

/// The lists that were already read, for rows that do not change.
#[derive(Debug, Default)]
pub(crate) struct NameLists(Mutex<HashMap<TableId, Arc<NameList>>>);

impl NameLists {
    /// The list of a table, from `kept` if it is there.
    pub(super) fn get<R: RowSource + ?Sized>(
        kept: Option<&Self>,
        rows: &R,
        table: TableId,
    ) -> Result<Arc<NameList>, DatabaseError> {
        let Some(Self(lists)) = kept else {
            return NameList::read(rows, table).map(Arc::new);
        };
        let lock = || lists.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(list) = lock().get(&table) {
            return Ok(Arc::clone(list));
        }
        // The lock is free while reading. Two threads may read the same list.
        let list = Arc::new(NameList::read(rows, table)?);
        lock().insert(table, Arc::clone(&list));
        Ok(list)
    }
}
