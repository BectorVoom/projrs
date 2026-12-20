//! Writes a compact file.

use std::collections::HashMap;
use std::sync::Arc;

use super::{
    DIRECTORY_ENTRY, FORMAT_VERSION, MAGIC, TAG_INTEGER, TAG_NULL, TAG_REAL, TAG_TEXT, check,
    header,
};
use crate::DatabaseError;
use crate::row::{IndexId, Row, RowSource, TableId, Value};

/// The text area. It holds each text once.
#[derive(Default)]
struct Texts {
    bytes: Vec<u8>,
    places: HashMap<Arc<str>, [u8; 8]>,
}

impl Texts {
    /// The offset and length of a text, or `None` if the area is full.
    fn place(&mut self, text: &Arc<str>) -> Option<[u8; 8]> {
        if let Some(place) = self.places.get(text) {
            return Some(*place);
        }
        let offset = u32::try_from(self.bytes.len()).ok()?;
        let length = u32::try_from(text.len()).ok()?;
        let place = (u64::from(length) << 32 | u64::from(offset)).to_le_bytes();
        self.bytes.extend_from_slice(text.as_bytes());
        self.places.insert(Arc::clone(text), place);
        Some(place)
    }
}

/// Writes all rows into the bytes of a compact file.
///
/// The same rows always give the same file. `sql_md5` is the checksum of the SQL
/// files that the rows come from.
///
/// # Errors
/// Returns an error if reading fails, or if a table is too large.
pub fn encode(rows: &dyn RowSource, sql_md5: [u8; 16]) -> Result<Vec<u8>, DatabaseError> {
    let entries = TableId::ALL.len() + IndexId::ALL.len();
    let mut texts = Texts::default();
    let mut directory = Vec::with_capacity(entries * DIRECTORY_ENTRY);
    // The header and the directory are filled in later.
    let mut file = vec![0; header::LENGTH + entries * DIRECTORY_ENTRY];
    let mut tables = Vec::with_capacity(TableId::ALL.len());

    for (id, table) in (0_u32..).zip(TableId::ALL.iter().copied()) {
        let table_rows = rows.scan(table)?;
        let columns = table.columns().len();
        add_entry(&mut directory, id, columns, table_rows.len(), file.len())
            .ok_or(DatabaseError::TooLarge { table })?;
        for row in &table_rows {
            for column in 0..columns {
                let (tag, data) = match row.value(column) {
                    Value::Null => (TAG_NULL, [0; 8]),
                    Value::Integer(value) => (TAG_INTEGER, value.to_le_bytes()),
                    Value::Real(value) => (TAG_REAL, value.to_le_bytes()),
                    Value::Text(text) => (
                        TAG_TEXT,
                        texts.place(text).ok_or(DatabaseError::TooLarge { table })?,
                    ),
                };
                file.push(tag);
                file.extend_from_slice(&data);
            }
        }
        tables.push(table_rows);
    }

    for (id, index) in (0_u32..).zip(IndexId::ALL.iter().copied()) {
        let table = index.table();
        let table_rows = tables.get(table as usize).map_or(&[][..], Vec::as_slice);
        let numbers =
            sorted_row_numbers(index, table_rows).ok_or(DatabaseError::TooLarge { table })?;
        add_entry(&mut directory, id, 0, numbers.len(), file.len())
            .ok_or(DatabaseError::TooLarge { table })?;
        for number in numbers {
            file.extend_from_slice(&number.to_le_bytes());
        }
    }

    let text_offset = file.len() as u64;
    file.extend_from_slice(&texts.bytes);
    let length = file.len() as u64;
    let mut put = |offset: usize, bytes: &[u8]| {
        if let Some(target) = file.get_mut(offset..offset + bytes.len()) {
            target.copy_from_slice(bytes);
        }
    };
    let count = |length: usize| u32::try_from(length).unwrap_or(u32::MAX).to_le_bytes();
    put(header::MAGIC, &MAGIC);
    put(header::FORMAT_VERSION, &FORMAT_VERSION.to_le_bytes());
    put(header::TABLE_COUNT, &count(TableId::ALL.len()));
    put(header::INDEX_COUNT, &count(IndexId::ALL.len()));
    put(header::FILE_LENGTH, &length.to_le_bytes());
    put(header::TEXT_OFFSET, &text_offset.to_le_bytes());
    put(
        header::TEXT_LENGTH,
        &(texts.bytes.len() as u64).to_le_bytes(),
    );
    put(
        header::DIRECTORY_OFFSET,
        &(header::LENGTH as u64).to_le_bytes(),
    );
    put(header::SQL_MD5, &sql_md5);
    put(header::LENGTH, &directory);
    let checksum = check::checksum(&file);
    if let Some(target) = file.get_mut(header::CHECKSUM..header::CHECKSUM + checksum.len()) {
        target.copy_from_slice(&checksum);
    }
    Ok(file)
}

/// Describes a table or an index. `detail` is the number of columns of a table,
/// and 0 for an index.
fn add_entry(
    directory: &mut Vec<u8>,
    id: u32,
    detail: usize,
    count: usize,
    offset: usize,
) -> Option<()> {
    directory.extend_from_slice(&id.to_le_bytes());
    directory.extend_from_slice(&u32::try_from(detail).ok()?.to_le_bytes());
    directory.extend_from_slice(&(count as u64).to_le_bytes());
    directory.extend_from_slice(&(offset as u64).to_le_bytes());
    Some(())
}

/// Row numbers in the order of the index columns, or `None` if there are too many
/// rows. Equal rows stay in the order of the table.
fn sorted_row_numbers(index: IndexId, rows: &[Row]) -> Option<Vec<u32>> {
    let columns = index.table().positions(index.columns());
    let mut numbered = rows
        .iter()
        .enumerate()
        .map(|(number, row)| Some((u32::try_from(number).ok()?, row)))
        .collect::<Option<Vec<_>>>()?;
    numbered.sort_by(|(_, a), (_, b)| {
        columns
            .iter()
            .map(|column| a.value(*column).compare(b.value(*column)))
            .find(|order| order.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Some(numbered.into_iter().map(|(number, _)| number).collect())
}
