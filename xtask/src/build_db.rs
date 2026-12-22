// Upstream: PROJ/data/generate_proj_db.cmake

//! Builds `proj.db` from the SQL files in `PROJ/data/sql`, and the compact catalog
//! from `proj.db`.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail, ensure};
use projrs_db::compact;
use projrs_db::sqlite::SqliteRows;
use rusqlite::Connection;

use crate::repository_root;

/// The compact catalog is written next to the database.
const CATALOG_NAME: &str = "projrs.catalog";
/// The copy of the compact catalog that is compiled into binaries.
const EMBEDDED_CATALOG: &str = "crates/projrs-data/data/projrs.catalog";
const METADATA_INSERT: &str = "INSERT INTO \"metadata\"";

/// Builds the database at `output`, or at `target/proj.db`, and the compact
/// catalog next to it. Without `output`, it also writes the copy that the
/// feature `embedded-db` compiles in.
///
/// # Errors
/// Fails if the SQL files changed without a new checksum, or cannot be run.
pub fn run(output: Option<PathBuf>) -> Result<()> {
    let is_default = output.is_none();
    let output = output.unwrap_or_else(|| repository_root().join("target/proj.db"));
    let expected = fs::read_to_string(sql_directory().join("proj.db.sql.expected.md5"))?;
    let found = sql_md5()?;
    ensure!(
        found == expected.trim(),
        "the SQL files have the checksum {found}, but upstream expects {}",
        expected.trim()
    );
    build(&output)?;
    println!("wrote {}", output.display());
    let catalog = output.with_file_name(CATALOG_NAME);
    build_catalog(&output, &catalog)?;
    println!("wrote {}", catalog.display());
    if is_default {
        let embedded = repository_root().join(EMBEDDED_CATALOG);
        if write_if_changed(&embedded, &fs::read(&catalog)?)? {
            println!("wrote {}", embedded.display());
        }
    }
    Ok(())
}

/// Writes a file, unless it has this content already: a new time would compile
/// the crate that includes it again.
fn write_if_changed(output: &Path, content: &[u8]) -> Result<bool> {
    if fs::read(output).is_ok_and(|old| old == content) {
        return Ok(false);
    }
    replace_file(output, |temporary| Ok(fs::write(temporary, content)?))?;
    Ok(true)
}

/// Builds the compact catalog from a database that this version of `PROJ/` gives.
///
/// # Errors
/// Fails if the database cannot be read, or the output cannot be written.
pub fn build_catalog(database: &Path, output: &Path) -> Result<()> {
    let rows = SqliteRows::open(database, &[])?;
    let file = compact::encode(&rows, sql_digest()?.0)?;
    replace_file(output, |temporary| Ok(fs::write(temporary, &file)?))
}

/// Builds the database. An existing file is replaced only if that succeeds.
///
/// # Errors
/// Fails if the SQL files cannot be read or run.
pub fn build(output: &Path) -> Result<()> {
    let mut sql = upstream_sql()?.replace("${PROJ_VERSION}", &proj_version()?);
    // Without a zero byte at the end, SQLite copies all of the remaining text for
    // every statement, which takes 20 seconds.
    sql.push('\0');
    replace_file(output, |temporary| write_database(temporary, &sql))
}

/// Writes a file under another name, and renames it only if that succeeds.
fn replace_file(output: &Path, write: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    let directory = match output.parent() {
        Some(parent) if parent != Path::new("") => parent,
        _ => Path::new("."),
    };
    fs::create_dir_all(directory)?;
    let file_name = output.file_name().context("the output needs a file name")?;
    let temporary = directory.join(format!(
        ".{}.{}",
        file_name.to_string_lossy(),
        std::process::id()
    ));
    let result = write(&temporary)
        .and_then(|()| fs::rename(&temporary, output).context("cannot replace the file"));
    if result.is_err() {
        // The first error matters more than one from cleaning up.
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn write_database(path: &Path, sql: &str) -> Result<()> {
    if path.exists() {
        fs::remove_file(path)?;
    }
    let connection = Connection::open(path)?;
    // The result is thrown away after an error, so a journal has no use.
    connection.execute_batch("PRAGMA journal_mode = OFF; PRAGMA synchronous = OFF;")?;
    connection.execute_batch(sql)?;
    connection.close().map_err(|(_, error)| error)?;
    SqliteRows::open(path, &[])?;
    Ok(())
}

/// The checksum that upstream keeps in `proj.db.sql.expected.md5`.
///
/// # Errors
/// Fails if the SQL files cannot be read.
pub fn sql_md5() -> Result<String> {
    Ok(format!("{:x}", sql_digest()?))
}

fn sql_digest() -> Result<md5::Digest> {
    Ok(md5::compute(without_metadata(&upstream_sql()?)))
}

/// Removes the rest of every line that inserts metadata, so that new version
/// numbers do not change the checksum.
#[must_use]
pub fn without_metadata(sql: &str) -> String {
    let mut result = String::with_capacity(sql.len());
    let mut rest = sql;
    while let Some(start) = rest.find(METADATA_INSERT) {
        let (before, insert) = rest.split_at(start);
        result.push_str(before);
        rest = insert.split_once('\n').map_or("", |(_, after)| after);
    }
    result + rest
}

fn sql_directory() -> PathBuf {
    repository_root().join("PROJ/data/sql")
}

fn upstream_sql() -> Result<String> {
    let list = fs::read_to_string(repository_root().join("PROJ/data/sql_filelist.cmake"))?;
    let mut sql = String::new();
    for file in sql_files(&list)? {
        let path = sql_directory().join(&file);
        sql += &fs::read_to_string(&path)
            .with_context(|| format!("cannot read {}", path.display()))?;
    }
    Ok(sql)
}

/// The SQL files in the order in which upstream runs them without
/// `PROJ_DB_EXTRA_VALIDATION`. `list` is the text of `sql_filelist.cmake`.
///
/// # Errors
/// Fails if the list uses a `CMake` command that this function does not know.
pub fn sql_files(list: &str) -> Result<Vec<String>> {
    let text: String = list
        .lines()
        .map(|line| line.split('#').next().unwrap_or_default())
        .collect::<Vec<_>>()
        .join("\n");
    let mut variables: HashMap<String, Vec<String>> = HashMap::new();
    // Whether the lines inside each open `if` are used.
    let mut conditions: Vec<bool> = Vec::new();
    let mut rest = text.trim();
    while !rest.is_empty() {
        let (name, after) = rest.split_once('(').context("expected a command")?;
        let (arguments, after) = after.split_once(')').context("expected `)`")?;
        rest = after.trim_start();
        let words: Vec<&str> = arguments.split_whitespace().collect();
        let is_used = conditions.iter().all(|condition| *condition);
        match (name.trim(), words.as_slice()) {
            ("if", ["PROJ_DB_EXTRA_VALIDATION"]) => conditions.push(false),
            ("if", ["NOT", "PROJ_DB_EXTRA_VALIDATION"]) => conditions.push(true),
            ("else", []) => {
                let condition = conditions.last_mut().context("`else` without `if`")?;
                *condition = !*condition;
            }
            ("endif", []) => {
                conditions.pop().context("`endif` without `if`")?;
            }
            ("set" | "list", _) if !is_used => {}
            ("set", ["SQL_DIR", _]) => {}
            ("set", [variable, items @ ..]) => {
                let items = expand(items, &variables)?;
                variables.insert((*variable).to_owned(), items);
            }
            ("list", ["APPEND", variable, items @ ..]) => {
                let mut items = expand(items, &variables)?;
                variables
                    .entry((*variable).to_owned())
                    .or_default()
                    .append(&mut items);
            }
            (name, words) => bail!("unknown command `{name}` with {words:?}"),
        }
    }
    variables
        .remove("SQL_FILES")
        .context("the list does not set SQL_FILES")
}

fn expand(items: &[&str], variables: &HashMap<String, Vec<String>>) -> Result<Vec<String>> {
    let mut files = Vec::new();
    for item in items {
        if let Some(file) = item
            .strip_prefix("\"${SQL_DIR}/")
            .and_then(|item| item.strip_suffix('"'))
        {
            files.push(file.to_owned());
        } else {
            let values = item
                .strip_prefix("${")
                .and_then(|item| item.strip_suffix('}'))
                .and_then(|name| variables.get(name))
                .with_context(|| format!("unknown item `{item}`"))?;
            files.extend(values.iter().cloned());
        }
    }
    Ok(files)
}

fn proj_version() -> Result<String> {
    let header = fs::read_to_string(repository_root().join("PROJ/src/proj.h"))?;
    let part = |name: &str| {
        header
            .lines()
            .find_map(|line| line.strip_prefix("#define ")?.strip_prefix(name))
            .map(str::trim)
            .with_context(|| format!("PROJ/src/proj.h does not define {name}"))
    };
    Ok(format!(
        "{}.{}.{}",
        part("PROJ_VERSION_MAJOR")?,
        part("PROJ_VERSION_MINOR")?,
        part("PROJ_VERSION_PATCH")?
    ))
}
