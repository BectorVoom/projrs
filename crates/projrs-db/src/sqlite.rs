// Upstream: PROJ/src/iso19111/factory.cpp

//! Rows from `proj.db`. All SQL of this crate is in this file.

use std::path::{Path, PathBuf};

use rusqlite::types::{Assign, Null, ValueRef};
use rusqlite::{Connection, OpenFlags, ToSql, params_from_iter};

use crate::DatabaseError;
use crate::pool::Pool;
use crate::row::{IndexId, Row, RowSource, TableId, Value, sort_rows};

const LAYOUT_MAJOR: i64 = 1;
const LAYOUT_MINOR: i64 = 7;

/// More threads than this are unlikely to read at the same moment, because most
/// answers are kept in memory.
const MAX_CONNECTIONS: usize = 8;

/// One statement per table and index, with room for several databases.
const CACHED_STATEMENTS: usize = 256;

/// The rows of `proj.db`, and of additional databases with the same layout.
pub struct SqliteRows {
    pool: Pool<Connection, DatabaseError>,
    /// For each database, its name in SQL and the tables that it has.
    databases: Vec<(String, Vec<TableId>)>,
}

impl SqliteRows {
    /// Opens a database. The rows of `additional` databases are added to it.
    ///
    /// Additional databases may lack tables. If they have a layout version, it
    /// must be the version of the main database.
    ///
    /// # Errors
    /// Returns an error if a file is missing, is not a database, or has another
    /// layout.
    pub fn open(path: &Path, additional: &[PathBuf]) -> Result<Self, DatabaseError> {
        Self::open_with_vfs(path, additional, None)
    }

    /// As [`Self::open`], through the SQLite VFS with a name. `None` is the
    /// default VFS.
    ///
    /// # Errors
    /// As [`Self::open`], and if SQLite has no VFS of that name.
    pub fn open_with_vfs(
        path: &Path,
        additional: &[PathBuf],
        vfs: Option<&str>,
    ) -> Result<Self, DatabaseError> {
        let files: Vec<PathBuf> = std::iter::once(path.to_owned())
            .chain(additional.iter().cloned())
            .collect();
        let opened = files.clone();
        let vfs = vfs.map(str::to_owned);
        let pool = Pool::new(MAX_CONNECTIONS, move || connect(&opened, vfs.as_deref()));
        let databases = pool.with(|connection| {
            let mut databases = Vec::new();
            let mut main_layout = None;
            for (position, file) in files.iter().enumerate() {
                let name = database_name(position);
                let tables = tables(connection, &name).map_err(open_error(file))?;
                let has_metadata = tables.contains(&TableId::Metadata);
                let layout = if has_metadata {
                    layout(connection, &name).map_err(open_error(file))?
                } else {
                    None
                };
                check_layout(file, position == 0, layout, main_layout)?;
                main_layout = main_layout.or(layout);
                databases.push((name, tables));
            }
            Ok(databases)
        })??;
        Ok(Self { pool, databases })
    }

    /// The SQL statements that create an empty database with the same layout.
    ///
    /// # Errors
    /// Returns an error if reading fails.
    pub fn structure(&self) -> Result<Vec<String>, DatabaseError> {
        let read = |connection: &Connection| {
            let mut statements = Vec::new();
            for kind in ["table", "view", "trigger"] {
                let mut statement = connection.prepare(
                    "SELECT sql || ';' FROM main.sqlite_master \
                     WHERE type = ? AND name NOT LIKE 'sqlite_stat%'",
                )?;
                for sql in statement.query_map([kind], |row| row.get(0))? {
                    statements.push(sql?);
                }
            }
            let (major, minor) = layout(connection, "main")?.unwrap_or_default();
            for (key, value) in [("MAJOR", major), ("MINOR", minor)] {
                statements.push(format!(
                    "INSERT INTO metadata VALUES('DATABASE.LAYOUT.VERSION.{key}',{value});"
                ));
            }
            Ok(statements)
        };
        self.pool
            .with(read)?
            .map_err(|source: rusqlite::Error| DatabaseError::Structure {
                source: source.into(),
            })
    }

    /// Rows of one database whose `columns` equal `key`, in any order.
    fn read(
        &self,
        database: &str,
        table: TableId,
        columns: &[&str],
        key: &[Value],
    ) -> Result<Vec<Row>, DatabaseError> {
        let mut sql = format!(
            "SELECT {} FROM {database}.{}",
            table.columns().join(", "),
            table.name()
        );
        for (position, column) in columns.iter().enumerate() {
            // `IS` also finds null.
            sql += if position == 0 { " WHERE " } else { " AND " };
            sql += column;
            sql += " IS ?";
        }
        if table.has_rowid() {
            sql += " ORDER BY rowid";
        }
        let read = |connection: &Connection| -> rusqlite::Result<Vec<Row>> {
            let mut statement = connection.prepare_cached(&sql)?;
            let mut rows = statement.query(params_from_iter(key))?;
            let mut result = Vec::new();
            while let Some(row) = rows.next()? {
                let values: rusqlite::Result<Vec<Value>> = (0..table.columns().len())
                    .map(|column| Value::try_from(row.get_ref(column)?))
                    .collect();
                result.push(values?.into_iter().collect());
            }
            Ok(result)
        };
        let mut rows = self
            .pool
            .with(read)?
            .map_err(|source| DatabaseError::Query {
                table,
                source: source.into(),
            })?;
        // SQLite converts the key to the type of the column, so that the text
        // `4326` finds the number 4326. Callers rely on an exact match.
        let positions = table.positions(columns);
        rows.retain(|row: &Row| {
            positions
                .iter()
                .zip(key)
                .all(|(&position, value)| row.value(position).compare(value).is_eq())
        });
        Ok(rows)
    }

    /// Rows of all databases, in the order that [`RowSource`] promises.
    fn read_all(
        &self,
        table: TableId,
        columns: &[&str],
        key: &[Value],
    ) -> Result<Vec<Row>, DatabaseError> {
        let mut rows = Vec::new();
        for (database, _) in self.databases_with(table) {
            rows.append(&mut self.read(database, table, columns, key)?);
        }
        sort_rows(table, &mut rows);
        if table == TableId::ConversionMethod {
            // Additional databases usually repeat the methods.
            rows.dedup();
        }
        Ok(rows)
    }

    fn databases_with(&self, table: TableId) -> impl Iterator<Item = &(String, Vec<TableId>)> {
        self.databases
            .iter()
            .filter(move |(_, tables)| tables.contains(&table))
    }
}

impl RowSource for SqliteRows {
    fn row(&self, table: TableId, key: &[Value]) -> Result<Option<Row>, DatabaseError> {
        table.check_key(key)?;
        for (database, _) in self.databases_with(table) {
            let mut rows = self
                .read(database, table, table.key_columns(), key)?
                .into_iter();
            // `read` keeps database order, so the first row wins.
            if let Some(row) = rows.next() {
                return Ok(Some(row));
            }
        }
        Ok(None)
    }

    fn rows_by(&self, index: IndexId, key: &[Value]) -> Result<Vec<Row>, DatabaseError> {
        self.read_all(index.table(), index.key_columns(key)?, key)
    }

    fn scan(&self, table: TableId) -> Result<Vec<Row>, DatabaseError> {
        self.read_all(table, &[], &[])
    }
}

/// The name of an opened database in SQL.
fn database_name(position: usize) -> String {
    if position == 0 {
        "main".to_owned()
    } else {
        format!("db_{position}")
    }
}

fn open_error(path: &Path) -> impl FnOnce(rusqlite::Error) -> DatabaseError {
    move |source| DatabaseError::Open {
        path: path.to_owned(),
        source: source.into(),
    }
}

fn connect(files: &[PathBuf], vfs: Option<&str>) -> Result<Connection, DatabaseError> {
    let main = files.first().map(PathBuf::as_path).unwrap_or(Path::new(""));
    // Attached databases are opened with the same flags, so they are read-only
    // too, and missing files are not created.
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = match vfs {
        Some(vfs) => Connection::open_with_flags_and_vfs(main, flags, vfs),
        None => Connection::open_with_flags(main, flags),
    }
    .map_err(open_error(main))?;
    connection.set_prepared_statement_cache_capacity(CACHED_STATEMENTS);
    for (position, file) in files.iter().enumerate().skip(1) {
        let name = database_name(position);
        let path = file.to_str().ok_or_else(|| DatabaseError::Open {
            path: file.clone(),
            source: "the path is not UTF-8".into(),
        })?;
        connection
            .execute(&format!("ATTACH DATABASE ? AS {name}"), [path])
            .map_err(open_error(file))?;
    }
    Ok(connection)
}

fn tables(connection: &Connection, database: &str) -> rusqlite::Result<Vec<TableId>> {
    let sql = format!("SELECT name FROM {database}.sqlite_master WHERE type = 'table'");
    let mut statement = connection.prepare(&sql)?;
    let mut tables = Vec::new();
    for name in statement.query_map([], |row| row.get::<_, String>(0))? {
        tables.extend(TableId::from_name(&name?));
    }
    Ok(tables)
}

/// The major and minor layout version, or `None` if one is missing.
fn layout(connection: &Connection, database: &str) -> rusqlite::Result<Option<(i64, i64)>> {
    let sql = format!(
        "SELECT CAST(a.value AS INTEGER), CAST(b.value AS INTEGER) \
         FROM {database}.metadata a, {database}.metadata b \
         WHERE a.key = 'DATABASE.LAYOUT.VERSION.MAJOR' \
         AND b.key = 'DATABASE.LAYOUT.VERSION.MINOR'"
    );
    let mut statement = connection.prepare(&sql)?;
    let mut rows = statement.query([])?;
    rows.next()?
        .map(|row| Ok((row.get(0)?, row.get(1)?)))
        .transpose()
}

fn check_layout(
    path: &Path,
    is_main: bool,
    layout: Option<(i64, i64)>,
    main_layout: Option<(i64, i64)>,
) -> Result<(), DatabaseError> {
    let Some((major, minor)) = layout else {
        return if is_main {
            Err(DatabaseError::MissingLayout {
                path: path.to_owned(),
            })
        } else {
            Ok(())
        };
    };
    let (expected_major, expected_minor) = main_layout.unwrap_or((LAYOUT_MAJOR, LAYOUT_MINOR));
    let is_accepted =
        major == expected_major && (minor == expected_minor || is_main && minor > expected_minor);
    if is_accepted {
        return Ok(());
    }
    Err(DatabaseError::UnsupportedLayout {
        path: path.to_owned(),
        major,
        minor,
        expected_major,
        expected_minor,
    })
}

impl ToSql for Value {
    fn to_sql(&self, target: Assign<'_>) -> rusqlite::Result<()> {
        match self {
            Self::Null => Null.to_sql(target),
            Self::Integer(value) => value.to_sql(target),
            Self::Real(value) => value.to_sql(target),
            Self::Text(value) => str::to_sql(value, target),
        }
    }
}

impl TryFrom<ValueRef<'_>> for Value {
    type Error = rusqlite::Error;

    fn try_from(value: ValueRef<'_>) -> Result<Self, rusqlite::Error> {
        Ok(match value {
            ValueRef::Null => Self::Null,
            ValueRef::Integer(value) => Self::Integer(value),
            ValueRef::Real(value) => Self::Real(value),
            ValueRef::Text(_) | ValueRef::Blob(_) => Self::text(value.as_str()?),
        })
    }
}
