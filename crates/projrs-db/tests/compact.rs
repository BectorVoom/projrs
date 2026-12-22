//! The compact file gives the same rows as its source, and damage is found.

#![allow(clippy::indexing_slicing, clippy::unwrap_used)]

use std::cmp::Ordering;
use std::path::Path;

use projrs_db::DatabaseError;
use projrs_db::compact::{CompactRows, encode};
use projrs_db::row::{IndexId, Row, RowSource, TableId, Value, sort_rows};
use proptest::prelude::*;
use sha2::{Digest, Sha256};

const MD5: [u8; 16] = *b"0123456789abcdef";
const HEADER: usize = 128;

/// Looks at every row, so it is simple enough to be trusted.
#[derive(Debug)]
struct MemoryRows(Vec<Vec<Row>>);

impl MemoryRows {
    fn new(mut create: impl FnMut(TableId) -> Vec<Row>) -> Self {
        let tables = TableId::ALL.iter().map(|table| {
            let mut rows = create(*table);
            sort_rows(*table, &mut rows);
            rows
        });
        Self(tables.collect())
    }

    fn matching(&self, table: TableId, columns: &[&str], key: &[Value]) -> Vec<Row> {
        let position = |name| table.columns().iter().position(|column| *column == name);
        let rows = self.0[table as usize].iter().filter(|row| {
            columns.iter().zip(key).all(|(column, value)| {
                row.value(position(*column).unwrap()).compare(value) == Ordering::Equal
            })
        });
        rows.cloned().collect()
    }
}

impl RowSource for MemoryRows {
    fn row(&self, table: TableId, key: &[Value]) -> Result<Option<Row>, DatabaseError> {
        Ok(self
            .matching(table, table.key_columns(), key)
            .into_iter()
            .next())
    }

    fn rows_by(&self, index: IndexId, key: &[Value]) -> Result<Vec<Row>, DatabaseError> {
        Ok(self.matching(index.table(), &index.columns()[..key.len()], key))
    }

    fn scan(&self, table: TableId) -> Result<Vec<Row>, DatabaseError> {
        Ok(self.0[table as usize].clone())
    }
}

/// Few different values, so that many rows have the same key.
fn value() -> impl Strategy<Value = Value> {
    prop_oneof![
        Just(Value::Null),
        (-2_i64..3).prop_map(Value::Integer),
        (-2_i32..3).prop_map(|value| Value::Real(f64::from(value) / 2.0)),
        Just(Value::Integer(i64::MAX)),
        "[a-b\u{e9}\u{1f30d}]{0,2}".prop_map(|text| Value::text(&text)),
    ]
}

/// Up to 40 rows per table, made from a list of values.
fn memory_rows() -> impl Strategy<Value = MemoryRows> {
    let values = prop::collection::vec(value(), 50..400);
    let counts = prop::collection::vec(0_usize..40, TableId::ALL.len());
    (values, counts).prop_map(|(values, counts)| {
        let mut next = values.iter().cycle().cloned();
        MemoryRows::new(|table| {
            (0..counts[table as usize])
                .map(|_| next.by_ref().take(table.columns().len()).collect())
                .collect()
        })
    })
}

fn small_file() -> Vec<u8> {
    let rows = MemoryRows::new(|table| {
        let row = |number: i64| {
            let values = (0..table.columns().len()).map(|column| match column % 4 {
                0 => Value::text("EPSG"),
                1 => Value::Integer(number),
                2 => Value::text(&format!("name {number} \u{e9}")),
                _ => Value::Real(0.5),
            });
            values.collect()
        };
        (1..4).map(row).collect()
    });
    encode(&rows, MD5).unwrap()
}

/// Makes the checksum right again after a change.
fn sign(file: &mut [u8]) {
    let mut digest = Sha256::new();
    digest.update(&file[..72]);
    digest.update(&file[104..]);
    file[72..104].copy_from_slice(&digest.finalize());
}

fn error_of(file: Vec<u8>) -> String {
    CompactRows::from_bytes(file).unwrap_err().to_string()
}

fn read_everything(rows: &CompactRows) {
    for table in TableId::ALL {
        rows.scan(*table).unwrap();
    }
    for index in IndexId::ALL {
        rows.rows_by(*index, &[Value::text("EPSG")]).unwrap();
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn all_rows_are_found_as_in_a_full_scan(
        source in memory_rows(),
        key in prop::collection::vec(value(), 4),
    ) {
        let file = encode(&source, MD5).unwrap();
        let rows = CompactRows::from_bytes(file).unwrap();
        for table in TableId::ALL.iter().copied() {
            let expected = source.scan(table).unwrap();
            prop_assert_eq!(&rows.scan(table).unwrap(), &expected);
            let columns = table.key_columns();
            if columns.is_empty() {
                rows.row(table, &[]).unwrap_err();
                continue;
            }
            let mut keys = vec![key[..columns.len()].to_vec()];
            keys.extend(expected.iter().map(|row| key_of(table, columns, row)));
            for key in keys {
                prop_assert_eq!(rows.row(table, &key).unwrap(), source.row(table, &key).unwrap());
            }
        }
        for index in IndexId::ALL.iter().copied() {
            let table = index.table();
            for length in 1..=index.columns().len() {
                let columns = &index.columns()[..length];
                let mut keys = vec![key[..length].to_vec()];
                let all = source.scan(table).unwrap();
                keys.extend(all.iter().map(|row| key_of(table, columns, row)));
                for key in keys {
                    prop_assert_eq!(
                        rows.rows_by(index, &key).unwrap(),
                        source.rows_by(index, &key).unwrap()
                    );
                }
            }
        }
    }

    /// Even with a right checksum, a wrong file gives an error and no panic.
    #[test]
    fn wrong_files_with_a_right_checksum_are_safe(
        position in 0_usize..1_000_000,
        number in prop_oneof![any::<u64>(), 0_u64..300, Just(u64::MAX), Just(1 << 63)],
        width in 1_usize..9,
        in_front in any::<bool>(),
    ) {
        let mut file = small_file();
        // The header and the directory are the most delicate parts.
        let size = if in_front { HEADER + 24 * 60 } else { file.len() - 8 };
        let position = position % size;
        file[position..position + width].copy_from_slice(&number.to_le_bytes()[..width]);
        sign(&mut file);
        if let Ok(rows) = CompactRows::from_bytes(file) {
            read_everything(&rows);
        }
    }
}

fn key_of(table: TableId, columns: &[&str], row: &Row) -> Vec<Value> {
    let position = |name| table.columns().iter().position(|column| *column == name);
    let values = columns
        .iter()
        .map(|column| row.value(position(*column).unwrap()));
    values.cloned().collect()
}

#[test]
fn keys_need_the_right_length() {
    let rows = CompactRows::from_bytes(small_file()).unwrap();
    let key = vec![Value::text("EPSG"); 5];
    rows.row(TableId::Ellipsoid, &key[..1]).unwrap_err();
    rows.row(TableId::Ellipsoid, &key[..3]).unwrap_err();
    rows.rows_by(IndexId::UsageByObject, &[]).unwrap_err();
    rows.rows_by(IndexId::UsageByObject, &key[..4]).unwrap_err();
}

#[test]
fn the_same_rows_give_the_same_file() {
    let file = small_file();
    assert_eq!(file, small_file());
    let rows = CompactRows::from_bytes(file).unwrap();
    assert_eq!(rows.sql_md5(), &MD5);
    assert_eq!(encode(&rows, MD5).unwrap(), small_file());
}

#[test]
fn any_changed_byte_is_found() {
    let file = small_file();
    // Debug builds need long for the checksum, so this skips most of the rows.
    let positions = (0..HEADER + 24 * 8).chain((HEADER..file.len()).step_by(97));
    for position in positions {
        let mut changed = file.clone();
        changed[position] ^= 1;
        assert!(CompactRows::from_bytes(changed).is_err(), "byte {position}");
    }
}

#[test]
fn any_missing_end_is_found() {
    let file = small_file();
    for length in (0..HEADER + 8).chain((HEADER..file.len()).step_by(97)) {
        assert!(CompactRows::from_bytes(file[..length].to_vec()).is_err());
    }
    let mut longer = file;
    longer.push(0);
    assert_eq!(
        error_of(longer),
        "the compact catalog is damaged: wrong file length"
    );
}

#[test]
fn other_formats_are_rejected() {
    let mut file = small_file();
    file[8] = 3;
    assert_eq!(
        error_of(file),
        "the compact catalog has format version 3, but 2 is needed"
    );
    let mut file = small_file();
    file[0] = b'p';
    sign(&mut file);
    assert_eq!(
        error_of(file),
        "the compact catalog is damaged: wrong header"
    );
    assert_eq!(
        error_of(b"SQLite format 3\0".to_vec()),
        "the compact catalog is damaged: wrong header"
    );
}

#[test]
fn each_wrong_part_is_named() {
    let number = |file: &[u8], at: usize| {
        usize::try_from(u64::from_le_bytes(file[at..at + 8].try_into().unwrap())).unwrap()
    };
    let check = |expected: &str, change: &dyn Fn(&mut Vec<u8>)| {
        let mut file = small_file();
        change(&mut file);
        assert_eq!(
            error_of(file.clone()),
            "the compact catalog is damaged: wrong checksum"
        );
        sign(&mut file);
        let expected = format!("the compact catalog is damaged: wrong {expected}");
        assert_eq!(error_of(file), expected);
    };
    let ellipsoid = HEADER + 24 * TableId::Ellipsoid as usize;
    let first_index = HEADER + 24 * TableId::ALL.len();
    let cells = move |file: &[u8]| number(file, ellipsoid + 16);
    let width = TableId::Ellipsoid.columns().len() * 9;

    check("header", &|file| file[12] += 1);
    check("header", &|file| file[16] += 1);
    check("text area", &|file| file[40] += 1);
    check("text area", &|file| file[40..48].fill(0xff));
    check("text area", &|file| file[32..40].fill(0xff));
    check("directory", &|file| file[48..56].fill(0xff));
    check("directory", &|file| file[ellipsoid] += 1);
    check("directory", &|file| file[ellipsoid + 4] += 1);
    check("directory", &|file| {
        file[ellipsoid + 8..ellipsoid + 16].fill(0xff)
    });
    check("directory", &|file| file[first_index + 4] = 1);
    check("value", &|file| {
        let at = cells(file);
        file[at] = 4;
    });
    check("value", &|file| {
        let at = cells(file) + 3 * 9 + 1;
        file[at..at + 8].copy_from_slice(&f64::NAN.to_le_bytes());
    });
    check("text", &|file| {
        let at = cells(file) + 1;
        file[at..at + 4].fill(0xff);
    });
    check("text", &|file| {
        // Ends in the middle of a character.
        let at = cells(file) + 2 * 9 + 5;
        file[at] -= 1;
    });
    check("row order", &|file| {
        let at = cells(file);
        let first = file[at..at + width].to_vec();
        file.copy_within(at + width..at + 2 * width, at);
        file[at + width..at + 2 * width].copy_from_slice(&first);
    });
    check("index", &|file| file[first_index + 8] -= 1);
    check("index", &|file| {
        let at = number(file, first_index + 16);
        file[at] = 3;
    });
    check("index order", &|file| {
        let at = number(file, first_index + 16);
        file.copy_within(at..at + 4, at + 4);
    });
}

#[test]
fn rows_with_equal_keys_keep_their_order() {
    // `alias_name` has no key, so the file keeps scan order, and `rows_by`
    // gives that same table order back.
    let mut source = MemoryRows::new(|_| Vec::new());
    let row = |alt: &str| {
        [
            Value::text("geodetic_datum"),
            Value::text("EPSG"),
            Value::Integer(6326),
            Value::text(alt),
            Value::text("EPSG"),
        ]
        .into_iter()
        .collect::<Row>()
    };
    source.0[TableId::AliasName as usize] = vec![row("b"), row("a"), row("c")];
    let rows = CompactRows::from_bytes(encode(&source, MD5).unwrap()).unwrap();
    let expected = source.0[TableId::AliasName as usize].clone();
    assert_eq!(rows.scan(TableId::AliasName).unwrap(), expected);
    let key = [
        Value::text("geodetic_datum"),
        Value::text("EPSG"),
        Value::Integer(6326),
    ];
    assert_eq!(
        rows.rows_by(IndexId::AliasByObject, &key).unwrap(),
        expected
    );
    assert_eq!(
        rows.rows_by(IndexId::AliasByObject, &key[..1]).unwrap(),
        expected
    );
    // Rows with equal keys in a keyed table keep their order too.
    let mut source = MemoryRows::new(|_| Vec::new());
    let unit = |name: &str| {
        [
            Value::text("EPSG"),
            Value::Integer(9001),
            Value::text(name),
            Value::text("length"),
            Value::Real(1.0),
            Value::Null,
            Value::Integer(0),
        ]
        .into_iter()
        .collect::<Row>()
    };
    source.0[TableId::UnitOfMeasure as usize] = vec![unit("b"), unit("a")];
    let rows = CompactRows::from_bytes(encode(&source, MD5).unwrap()).unwrap();
    let expected = source.0[TableId::UnitOfMeasure as usize].clone();
    assert_eq!(rows.scan(TableId::UnitOfMeasure).unwrap(), expected);
    assert_eq!(
        rows.row(
            TableId::UnitOfMeasure,
            &[Value::text("EPSG"), Value::Integer(9001)]
        )
        .unwrap(),
        expected.first().cloned()
    );
}

#[test]
fn files_are_opened_by_path() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("projrs.catalog");
    std::fs::write(&path, small_file()).unwrap();
    read_everything(&CompactRows::open(&path).unwrap());
    let error = CompactRows::open(Path::new("/no/such/file")).unwrap_err();
    assert!(matches!(error, DatabaseError::Open { .. }));
}

#[test]
fn each_text_is_stored_once() {
    let file = small_file();
    let text = "EPSG".len() + 3 * "name 1 \u{e9}".len();
    assert_eq!(file[40..48], u64::try_from(text).unwrap().to_le_bytes());
}
