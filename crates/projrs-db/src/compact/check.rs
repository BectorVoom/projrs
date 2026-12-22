//! Checks a compact file when it is opened.

use std::borrow::Cow;
use std::cmp::Ordering;

use sha2::{Digest, Sha256};

use super::{
    CELL, CompactRows, DIRECTORY_ENTRY, FORMAT_VERSION, MAGIC, Part, ROW_NUMBER, array, damaged,
    header, u32_at, u64_at,
};
use crate::DatabaseError;
use crate::row::{IndexId, TableId, ValueView};

pub(super) fn read(file: Cow<'static, [u8]>) -> Result<CompactRows, DatabaseError> {
    if array(&file, header::MAGIC) != Some(MAGIC) || file.len() < header::LENGTH {
        return Err(damaged("header"));
    }
    let number = |offset| u32_at(&file, offset).ok_or(damaged("header"));
    let version = number(header::FORMAT_VERSION)?;
    if version != FORMAT_VERSION {
        return Err(DatabaseError::UnsupportedFormat {
            found: version,
            expected: FORMAT_VERSION,
        });
    }
    let large_number = |offset| u64_at(&file, offset).ok_or(damaged("header"));
    if usize::try_from(large_number(header::FILE_LENGTH)?) != Ok(file.len()) {
        return Err(damaged("file length"));
    }
    if array(&file, header::CHECKSUM) != Some(checksum(&file)) {
        return Err(damaged("checksum"));
    }
    if usize::try_from(number(header::TABLE_COUNT)?) != Ok(TableId::ALL.len())
        || usize::try_from(number(header::INDEX_COUNT)?) != Ok(IndexId::ALL.len())
    {
        return Err(damaged("header"));
    }
    let part = |offset, count, width| part(file.len(), offset, count, width);
    let text = part(
        large_number(header::TEXT_OFFSET)?,
        large_number(header::TEXT_LENGTH)?,
        1,
    )
    .ok_or(damaged("text area"))?;
    let sql_md5 = array(&file, header::SQL_MD5).ok_or(damaged("header"))?;

    let mut entry = usize::try_from(large_number(header::DIRECTORY_OFFSET)?)
        .map_err(|_| damaged("directory"))?;
    let mut directory_part = |id: usize, detail: usize, width: usize| {
        let bytes: [u8; DIRECTORY_ENTRY] = array(&file, entry)?;
        entry += DIRECTORY_ENTRY;
        let is_expected = |offset, expected| {
            u32_at(&bytes, offset).and_then(|found| usize::try_from(found).ok()) == Some(expected)
        };
        if is_expected(0, id) && is_expected(4, detail) {
            part(u64_at(&bytes, 16)?, u64_at(&bytes, 8)?, width)
        } else {
            None
        }
    };
    let mut tables = Vec::new();
    for (id, table) in TableId::ALL.iter().enumerate() {
        let columns = table.columns().len();
        let part = directory_part(id, columns, columns * CELL);
        tables.push(part.ok_or(damaged("directory"))?);
    }
    let mut indexes = Vec::new();
    for id in 0..IndexId::ALL.len() {
        indexes.push(directory_part(id, 0, ROW_NUMBER).ok_or(damaged("directory"))?);
    }

    let rows = CompactRows {
        file,
        text,
        tables,
        indexes,
        sql_md5,
    };
    for table in TableId::ALL {
        check_table(&rows, *table)?;
    }
    for (index, part) in IndexId::ALL.iter().zip(&rows.indexes) {
        check_index(&rows, *index, part.count)?;
    }
    Ok(rows)
}

/// The SHA-256 checksum of the file without the checksum itself.
pub(super) fn checksum(file: &[u8]) -> [u8; header::CHECKSUM_LENGTH] {
    let end = header::CHECKSUM + header::CHECKSUM_LENGTH;
    let mut digest = Sha256::new();
    digest.update(file.get(..header::CHECKSUM).unwrap_or_default());
    digest.update(file.get(end..).unwrap_or_default());
    digest.finalize().into()
}

/// Makes sure that `count` items of `width` bytes are inside the file.
///
/// `docs/design/lean/Projrs/Bounds.lean` has the proof that this check is right
/// for any numbers.
fn part(size: usize, offset: u64, count: u64, width: usize) -> Option<Part> {
    let offset = usize::try_from(offset).ok()?;
    let count = usize::try_from(count).ok()?;
    let available = size.checked_sub(offset)?.checked_div(width)?;
    (count <= available).then_some(Part { offset, count })
}

/// Every value must be readable, and the rows must be in key order.
///
/// Rows with equal keys keep database order, which no check can see, so the
/// check only asks for ascending keys.
fn check_table(rows: &CompactRows, table: TableId) -> Result<(), DatabaseError> {
    let columns = table.columns().len();
    let order: Vec<usize> = table.positions(table.key_columns());
    for row in 0..rows.table(table)?.count {
        for column in 0..columns {
            // `SQLite` has no such number, and it has no place in an order.
            if matches!(rows.cell(table, row, column)?, ValueView::Real(value) if value.is_nan()) {
                return Err(damaged("value"));
            }
        }
        if row > 0 && compare_rows(rows, table, row - 1, row, &order)?.is_gt() {
            return Err(damaged("row order"));
        }
    }
    Ok(())
}

/// An index must contain each row once, in order.
fn check_index(rows: &CompactRows, index: IndexId, count: usize) -> Result<(), DatabaseError> {
    let table = index.table();
    let row_count = rows.table(table)?.count;
    if count != row_count {
        return Err(damaged("index"));
    }
    let columns = table.positions(index.columns());
    let mut previous = None;
    for entry in 0..count {
        let row = rows.row_number(index, entry)?;
        if row >= row_count {
            return Err(damaged("index"));
        }
        // Because no two entries are equal, no row is missing.
        if let Some(previous) = previous
            && compare_rows(rows, table, previous, row, &columns)?
                .then(previous.cmp(&row))
                .is_ge()
        {
            return Err(damaged("index order"));
        }
        previous = Some(row);
    }
    Ok(())
}

fn compare_rows(
    rows: &CompactRows,
    table: TableId,
    a: usize,
    b: usize,
    columns: &[usize],
) -> Result<Ordering, DatabaseError> {
    for column in columns {
        let order = rows
            .cell(table, a, *column)?
            .compare(rows.cell(table, b, *column)?);
        if order.is_ne() {
            return Ok(order);
        }
    }
    Ok(Ordering::Equal)
}
