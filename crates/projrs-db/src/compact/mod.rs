//! A compact, read-only file with the rows of `proj.db`.
//!
//! Reading it needs no C code. `docs/design/phase1.md` section 5.2 describes the
//! format. [`encode`] writes a file, and [`CompactRows`] reads it.

mod check;
mod writer;

use std::borrow::Cow;
use std::cmp::Ordering;
use std::path::Path;

pub use writer::encode;

use crate::DatabaseError;
use crate::row::{IndexId, Row, RowSource, TableId, Value, ValueView};

const MAGIC: [u8; 8] = *b"PROJRSC\0";
const FORMAT_VERSION: u32 = 2;

/// Where the parts of the header start.
mod header {
    pub const MAGIC: usize = 0;
    pub const FORMAT_VERSION: usize = 8;
    pub const TABLE_COUNT: usize = 12;
    pub const INDEX_COUNT: usize = 16;
    pub const FILE_LENGTH: usize = 24;
    pub const TEXT_OFFSET: usize = 32;
    pub const TEXT_LENGTH: usize = 40;
    pub const DIRECTORY_OFFSET: usize = 48;
    pub const SQL_MD5: usize = 56;
    pub const CHECKSUM: usize = 72;
    pub const CHECKSUM_LENGTH: usize = 32;
    pub const LENGTH: usize = 128;
}

/// Bytes of one table or index in the directory.
const DIRECTORY_ENTRY: usize = 24;
/// Bytes of one value: a tag, and a number or the place of a text.
const CELL: usize = 9;
/// Bytes of one row number in an index.
const ROW_NUMBER: usize = 4;

const TAG_NULL: u8 = 0;
const TAG_INTEGER: u8 = 1;
const TAG_REAL: u8 = 2;
const TAG_TEXT: u8 = 3;

/// Rows or row numbers that follow each other in the file.
#[derive(Clone, Copy, Debug)]
struct Part {
    offset: usize,
    count: usize,
}

/// The rows of a compact file.
///
/// Opening checks the whole file, so later reads cannot find damage.
#[derive(Debug)]
pub struct CompactRows {
    file: Cow<'static, [u8]>,
    text: Part,
    /// In the order of [`TableId::ALL`].
    tables: Vec<Part>,
    /// In the order of [`IndexId::ALL`].
    indexes: Vec<Part>,
    sql_md5: [u8; 16],
}

impl CompactRows {
    /// Opens a file.
    ///
    /// # Errors
    /// Returns an error if the file cannot be read, is damaged, or has another
    /// format.
    pub fn open(path: &Path) -> Result<Self, DatabaseError> {
        let file = std::fs::read(path).map_err(|source| DatabaseError::Open {
            path: path.to_owned(),
            source: source.into(),
        })?;
        Self::from_bytes(file)
    }

    /// Reads a file that is already in memory, such as one that is part of the
    /// program.
    ///
    /// # Errors
    /// Returns an error if the file is damaged or has another format.
    pub fn from_bytes(file: impl Into<Cow<'static, [u8]>>) -> Result<Self, DatabaseError> {
        check::read(file.into())
    }

    /// The MD5 checksum of the SQL files that the rows come from. It is the one
    /// that upstream keeps in `proj.db.sql.expected.md5`.
    #[must_use]
    pub const fn sql_md5(&self) -> &[u8; 16] {
        &self.sql_md5
    }

    fn table(&self, table: TableId) -> Result<Part, DatabaseError> {
        self.tables
            .get(table as usize)
            .copied()
            .ok_or(damaged("table"))
    }

    fn cell(
        &self,
        table: TableId,
        row: usize,
        column: usize,
    ) -> Result<ValueView<'_>, DatabaseError> {
        let offset = self.table(table)?.offset + (row * table.columns().len() + column) * CELL;
        let tag = self.file.get(offset).ok_or(damaged("value"))?;
        let data: [u8; 8] = array(&self.file, offset + 1).ok_or(damaged("value"))?;
        Ok(match *tag {
            TAG_NULL => ValueView::Null,
            TAG_INTEGER => ValueView::Integer(i64::from_le_bytes(data)),
            TAG_REAL => ValueView::Real(f64::from_le_bytes(data)),
            TAG_TEXT => ValueView::Text(self.text(data).ok_or(damaged("text"))?),
            _ => return Err(damaged("value")),
        })
    }

    /// The text that a value refers to with a 32-bit offset and length.
    fn text(&self, place: [u8; 8]) -> Option<&str> {
        let offset = usize::try_from(u32_at(&place, 0)?).ok()?;
        let length = usize::try_from(u32_at(&place, 4)?).ok()?;
        let text = self.file.get(self.text.offset..)?.get(..self.text.count)?;
        std::str::from_utf8(text.get(offset..)?.get(..length)?).ok()
    }

    fn read_row(&self, table: TableId, row: usize) -> Result<Row, DatabaseError> {
        (0..table.columns().len())
            .map(|column| Ok(self.cell(table, row, column)?.to_value()))
            .collect()
    }

    /// The row that an entry of an index refers to.
    fn row_number(&self, index: IndexId, entry: usize) -> Result<usize, DatabaseError> {
        let part = self.indexes.get(index as usize).ok_or(damaged("index"))?;
        u32_at(&self.file, part.offset + entry * ROW_NUMBER)
            .and_then(|row| usize::try_from(row).ok())
            .ok_or(damaged("index"))
    }

    /// Compares the first values of `columns` in a row with a key.
    fn compare_with_key(
        &self,
        table: TableId,
        row: usize,
        columns: &[usize],
        key: &[Value],
    ) -> Result<Ordering, DatabaseError> {
        for (column, value) in columns.iter().zip(key) {
            let order = self.cell(table, row, *column)?.compare(value.view());
            if order.is_ne() {
                return Ok(order);
            }
        }
        Ok(Ordering::Equal)
    }
}

impl RowSource for CompactRows {
    fn row(&self, table: TableId, key: &[Value]) -> Result<Option<Row>, DatabaseError> {
        table.check_key(key)?;
        let columns = table.positions(table.key_columns());
        let count = self.table(table)?.count;
        let compare = |row| self.compare_with_key(table, row, &columns, key);
        let row = first_position(count, |row| Ok(compare(row)?.is_lt()))?;
        if row < count && compare(row)?.is_eq() {
            self.read_row(table, row).map(Some)
        } else {
            Ok(None)
        }
    }

    fn rows_by(&self, index: IndexId, key: &[Value]) -> Result<Vec<Row>, DatabaseError> {
        let table = index.table();
        let columns = table.positions(index.key_columns(key)?);
        let count = self.table(table)?.count;
        let compare =
            |entry| self.compare_with_key(table, self.row_number(index, entry)?, &columns, key);
        let start = first_position(count, |entry| Ok(compare(entry)?.is_lt()))?;
        let end = first_position(count, |entry| Ok(compare(entry)?.is_le()))?;
        let mut rows = (start..end)
            .map(|entry| self.row_number(index, entry))
            .collect::<Result<Vec<_>, _>>()?;
        // With a short key, the index has another order than the table.
        rows.sort_unstable();
        rows.into_iter()
            .map(|row| self.read_row(table, row))
            .collect()
    }

    fn scan(&self, table: TableId) -> Result<Vec<Row>, DatabaseError> {
        (0..self.table(table)?.count)
            .map(|row| self.read_row(table, row))
            .collect()
    }
}

/// The first position for which `is_before` is false, or `count`.
///
/// `docs/design/lean/Projrs/Lookup.lean` has the proof that this finds a key
/// exactly when a full scan does.
fn first_position(
    count: usize,
    is_before: impl Fn(usize) -> Result<bool, DatabaseError>,
) -> Result<usize, DatabaseError> {
    let (mut low, mut high) = (0, count);
    while low < high {
        let middle = low + (high - low) / 2;
        if is_before(middle)? {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    Ok(low)
}

const fn damaged(part: &'static str) -> DatabaseError {
    DatabaseError::Damaged { part }
}

fn array<const N: usize>(bytes: &[u8], offset: usize) -> Option<[u8; N]> {
    bytes.get(offset..)?.first_chunk().copied()
}

fn u32_at(bytes: &[u8], offset: usize) -> Option<u32> {
    array(bytes, offset).map(u32::from_le_bytes)
}

fn u64_at(bytes: &[u8], offset: usize) -> Option<u64> {
    array(bytes, offset).map(u64::from_le_bytes)
}
