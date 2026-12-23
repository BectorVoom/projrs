// Upstream: PROJ/src/networkfilemanager.cpp

//! Remote files that are kept on disk.
//!
//! The tables are those of upstream, so both libraries can use the same file. Each use
//! opens the file, locks it, and closes it again, so that other processes do not have
//! to wait for long. A chunk is found by its address, and a linked list has the chunks
//! in the order of their last use.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use projrs_core::chunk_store::{CHUNK_BYTES, ChunkStore, FileProperties};
use rusqlite::{Connection, ErrorCode, OptionalExtension, Row, params};

use crate::DatabaseError;

/// The address of chunks that nobody needs. Their rows are used again.
const INVALIDATED: &str = "invalidated";

const LAYOUT: &str = "
CREATE TABLE properties(
    url TEXT PRIMARY KEY NOT NULL,
    lastChecked TIMESTAMP NOT NULL,
    fileSize INTEGER NOT NULL,
    lastModified TEXT,
    etag TEXT);
CREATE TABLE downloaded_file_properties(
    url TEXT PRIMARY KEY NOT NULL,
    lastChecked TIMESTAMP NOT NULL,
    fileSize INTEGER NOT NULL,
    lastModified TEXT,
    etag TEXT);
CREATE TABLE chunk_data(
    id INTEGER PRIMARY KEY AUTOINCREMENT CHECK (id > 0),
    data BLOB NOT NULL);
CREATE TABLE chunks(
    id INTEGER PRIMARY KEY AUTOINCREMENT CHECK (id > 0),
    url TEXT NOT NULL,
    offset INTEGER NOT NULL,
    data_id INTEGER NOT NULL,
    data_size INTEGER NOT NULL,
    CONSTRAINT fk_chunks_url FOREIGN KEY (url) REFERENCES properties(url),
    CONSTRAINT fk_chunks_data FOREIGN KEY (data_id) REFERENCES chunk_data(id));
CREATE INDEX idx_chunks ON chunks(url, offset);
CREATE TABLE linked_chunks(
    id INTEGER PRIMARY KEY AUTOINCREMENT CHECK (id > 0),
    chunk_id INTEGER NOT NULL,
    prev INTEGER,
    next INTEGER,
    CONSTRAINT fk_links_chunkid FOREIGN KEY (chunk_id) REFERENCES chunks(id),
    CONSTRAINT fk_links_prev FOREIGN KEY (prev) REFERENCES linked_chunks(id),
    CONSTRAINT fk_links_next FOREIGN KEY (next) REFERENCES linked_chunks(id));
CREATE INDEX idx_linked_chunks_chunk_id ON linked_chunks(chunk_id);
CREATE TABLE linked_chunks_head_tail(
    head INTEGER,
    tail INTEGER,
    CONSTRAINT lht_head FOREIGN KEY (head) REFERENCES linked_chunks(id),
    CONSTRAINT lht_tail FOREIGN KEY (tail) REFERENCES linked_chunks(id));
INSERT INTO linked_chunks_head_tail VALUES (NULL, NULL);";

/// Gives the seconds since 1970.
type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// A database file with parts of remote files.
pub struct ChunkDatabase {
    path: PathBuf,
    max_bytes: Option<u64>,
    time_to_live: Option<Duration>,
    clock: Clock,
    /// Lets the threads of this process take turns without the pauses that waiting for
    /// other processes needs.
    turn: Mutex<()>,
}

/// A file that was loaded as a whole.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Download {
    /// What the server said about the file.
    pub properties: FileProperties,
    /// Whether it is time to ask the server again.
    pub is_expired: bool,
}

impl ChunkDatabase {
    /// Uses the database at `path`. It is created when something is kept.
    ///
    /// If the chunks take `max_bytes`, a new one replaces the one that was not used for
    /// the longest time. After `time_to_live`, properties are not given back any more, so
    /// that the server is asked. `None` is no limit.
    #[must_use]
    pub fn new(path: PathBuf, max_bytes: Option<u64>, time_to_live: Option<Duration>) -> Self {
        Self {
            path,
            max_bytes,
            time_to_live,
            clock: Arc::new(|| {
                let now = SystemTime::now().duration_since(UNIX_EPOCH);
                now.map_or(0, |time| i64::try_from(time.as_secs()).unwrap_or(i64::MAX))
            }),
            turn: Mutex::new(()),
        }
    }

    /// Takes the time from another clock, which gives the seconds since 1970.
    #[must_use]
    pub fn with_clock(mut self, clock: Clock) -> Self {
        self.clock = clock;
        self
    }

    /// The database file.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// What is known about a file that was loaded as a whole.
    ///
    /// # Errors
    /// Returns an error if the database cannot be used.
    pub fn download(&self, url: &str) -> Result<Option<Download>, DatabaseError> {
        self.run(|connection| {
            let row = known_properties(connection, "downloaded_file_properties", url)?;
            Ok(row.map(|(checked, properties)| Download {
                properties,
                is_expired: self.is_expired(checked),
            }))
        })
    }

    /// Remembers a file that was loaded as a whole, or that the server was just asked
    /// about.
    ///
    /// # Errors
    /// Returns an error if the database cannot be used.
    pub fn put_download(
        &self,
        url: &str,
        properties: &FileProperties,
    ) -> Result<(), DatabaseError> {
        self.run(|connection| {
            self.write_properties(connection, "downloaded_file_properties", url, properties)
        })
    }

    /// Removes the database file. Without a file, nothing happens.
    ///
    /// # Errors
    /// Returns an error if the file cannot be removed.
    pub fn clear(&self) -> Result<(), DatabaseError> {
        if !self.path.exists() {
            return Ok(());
        }
        // Wait until no other process uses it. A file that is no database can go too.
        let _ = self.run(|_| Ok(()));
        std::fs::remove_file(&self.path).map_err(|error| self.failure(error))
    }

    /// Checks that the tables fit to each other.
    ///
    /// # Errors
    /// Returns an error if they do not, or if the database cannot be used.
    pub fn check(&self) -> Result<(), DatabaseError> {
        self.run(find_problem)?
            .map_or(Ok(()), |problem| Err(self.failure(problem)))
    }

    fn failure(
        &self,
        source: impl Into<Box<dyn std::error::Error + Send + Sync>>,
    ) -> DatabaseError {
        DatabaseError::Open {
            path: self.path.clone(),
            source: source.into(),
        }
    }

    /// Does something while no one else can use the file. After an error, the file is as
    /// it was before.
    fn run<T>(
        &self,
        action: impl FnOnce(&Connection) -> rusqlite::Result<T>,
    ) -> Result<T, DatabaseError> {
        let _turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder).map_err(|error| self.failure(error))?;
        }
        let work = || {
            let connection = Connection::open(&self.path)?;
            connection.busy_timeout(Duration::ZERO)?;
            // Chunks that nobody needs have an address without properties.
            connection.pragma_update(None, "foreign_keys", "OFF")?;
            lock(&connection)?;
            let result = action(&connection)?;
            connection.execute_batch("COMMIT")?;
            Ok(result)
        };
        work().map_err(|error: rusqlite::Error| self.failure(error))
    }

    fn is_expired(&self, last_checked: i64) -> bool {
        self.time_to_live.is_some_and(|time| {
            let time = i64::try_from(time.as_secs()).unwrap_or(i64::MAX);
            (self.clock)() > last_checked.saturating_add(time)
        })
    }

    fn write_properties(
        &self,
        connection: &Connection,
        table: &str,
        url: &str,
        properties: &FileProperties,
    ) -> rusqlite::Result<()> {
        let text = |text: &str| Some(text.to_owned()).filter(|text| !text.is_empty());
        let sql = format!(
            "INSERT INTO {table}(url, lastChecked, fileSize, lastModified, etag) \
             VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT(url) DO UPDATE SET \
             lastChecked = ?2, fileSize = ?3, lastModified = ?4, etag = ?5"
        );
        let values = params![
            url,
            (self.clock)(),
            i64::try_from(properties.size).unwrap_or(i64::MAX),
            text(&properties.last_modified),
            text(&properties.etag),
        ];
        connection.execute(&sql, values)?;
        Ok(())
    }

    /// A row that a new chunk can replace, with its data: one that nobody needs, or the
    /// oldest one if there is no space.
    fn old_row(&self, connection: &Connection) -> rusqlite::Result<Option<(i64, i64)>> {
        let oldest = connection
            .query_row(
                "SELECT c.id, c.data_id, c.url FROM chunks c JOIN linked_chunks l \
                 ON l.chunk_id = c.id WHERE l.id = (SELECT tail FROM linked_chunks_head_tail)",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get::<_, String>(2)?)),
            )
            .optional()?;
        let Some((chunk, data, url)) = oldest else {
            return Ok(None);
        };
        let count: u64 = connection.query_row("SELECT COUNT(*) FROM chunks", [], |row| {
            Ok(u64::try_from(row.get::<_, i64>(0)?).unwrap_or(0))
        })?;
        let is_full = self
            .max_bytes
            .is_some_and(|limit| count.saturating_mul(CHUNK_BYTES) >= limit);
        Ok((is_full || url == INVALIDATED).then_some((chunk, data)))
    }

    fn write_chunk(
        &self,
        connection: &Connection,
        url: &str,
        offset: i64,
        content: &[u8],
    ) -> rusqlite::Result<()> {
        let size = content.len();
        // All rows have the same size, so that they can be used again.
        let mut padded = content.to_vec();
        padded.resize(CHUNK_BYTES as usize, 0);

        let known = connection
            .query_row(
                "SELECT id, data_id FROM chunks WHERE url = ? AND offset = ?",
                params![url, offset],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        let row = match known {
            Some(row) => Some(row),
            None => self.old_row(connection)?,
        };
        if let Some((chunk, data)) = row {
            connection.execute(
                "UPDATE chunk_data SET data = ? WHERE id = ?",
                params![padded, data],
            )?;
            connection.execute(
                "UPDATE chunks SET url = ?, offset = ?, data_size = ? WHERE id = ?",
                params![url, offset, size as i64, chunk],
            )?;
            return Link::of(connection, chunk)?.move_to_head(connection);
        }
        connection.execute("INSERT INTO chunk_data(data) VALUES (?)", [padded])?;
        connection.execute(
            "INSERT INTO chunks(url, offset, data_id, data_size) VALUES (?, ?, ?, ?)",
            params![url, offset, connection.last_insert_rowid(), size as i64],
        )?;
        let chunk = connection.last_insert_rowid();
        connection.execute("INSERT INTO linked_chunks(chunk_id) VALUES (?)", [chunk])?;
        let link = connection.last_insert_rowid();
        connection.execute(
            "UPDATE linked_chunks_head_tail SET head = ?1, tail = ?1 WHERE head IS NULL",
            [link],
        )?;
        Link::of(connection, chunk)?.move_to_head(connection)
    }
}

impl std::fmt::Debug for ChunkDatabase {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ChunkDatabase")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

impl ChunkStore for ChunkDatabase {
    fn chunk(&self, url: &str, number: u64) -> Option<Vec<u8>> {
        let offset = offset_of(number)?;
        let read = self.run(|connection| {
            let found = connection
                .query_row(
                    "SELECT chunks.id, data, data_size FROM chunks JOIN chunk_data \
                     ON chunk_data.id = data_id WHERE url = ? AND offset = ?",
                    params![url, offset],
                    |row| {
                        Ok((
                            row.get(0)?,
                            row.get::<_, Vec<u8>>(1)?,
                            row.get::<_, i64>(2)?,
                        ))
                    },
                )
                .optional()?;
            let Some((chunk, mut data, size)) = found else {
                return Ok(None);
            };
            let Some(size) = usize::try_from(size)
                .ok()
                .filter(|size| *size <= data.len())
            else {
                return Ok(None);
            };
            data.truncate(size);
            Link::of(connection, chunk)?.move_to_head(connection)?;
            Ok(Some(data))
        });
        read.ok()?
    }

    fn put_chunk(&self, url: &str, number: u64, content: &[u8]) {
        if content.len() as u64 > CHUNK_BYTES {
            return;
        }
        if let Some(offset) = offset_of(number) {
            let _ = self.run(|connection| self.write_chunk(connection, url, offset, content));
        }
    }

    fn properties(&self, url: &str) -> Option<FileProperties> {
        let known = self.run(|connection| known_properties(connection, "properties", url));
        let (checked, properties) = known.ok()??;
        (!self.is_expired(checked)).then_some(properties)
    }

    fn put_properties(&self, url: &str, properties: &FileProperties) {
        let _ = self.run(|connection| {
            let known = known_properties(connection, "properties", url)?;
            if known.is_some_and(|(_, known)| known != *properties) {
                forget_chunks(connection, url)?;
            }
            self.write_properties(connection, "properties", url, properties)
        });
    }
}

/// Locks the file against other processes, and creates the tables if there are none.
fn lock(connection: &Connection) -> rusqlite::Result<()> {
    // Everything here can be loaded again, so do not wait for the disk. This setting needs
    // the lock for a moment, too.
    let start = "PRAGMA synchronous = OFF; BEGIN EXCLUSIVE";
    // The pauses are more than a second together.
    for attempt in 0.. {
        match connection.execute_batch(start) {
            Err(error)
                if error.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) && attempt < 30 =>
            {
                std::thread::sleep(Duration::from_millis(match attempt {
                    0..10 => 5,
                    10..20 => 10,
                    _ => 100,
                }));
            }
            Err(error) => return Err(error),
            Ok(()) => break,
        }
    }
    // `table_exists` would answer with what the connection knew before it had the lock.
    let count = "SELECT count(*) FROM sqlite_master WHERE name = 'properties'";
    if connection.query_row(count, [], |row| row.get::<_, i64>(0))? > 0 {
        return Ok(());
    }
    connection.execute_batch(LAYOUT)
}

fn offset_of(number: u64) -> Option<i64> {
    i64::try_from(number.checked_mul(CHUNK_BYTES)?).ok()
}

/// When the server was last asked about a file, and what it said.
fn known_properties(
    connection: &Connection,
    table: &str,
    url: &str,
) -> rusqlite::Result<Option<(i64, FileProperties)>> {
    let read = |row: &Row<'_>| {
        let size = u64::try_from(row.get::<_, i64>(1)?).unwrap_or(0);
        let text = |column| row.get(column).map(Option::<String>::unwrap_or_default);
        let properties = FileProperties {
            size,
            last_modified: text(2)?,
            etag: text(3)?,
        };
        Ok((row.get(0)?, properties))
    };
    let sql =
        format!("SELECT lastChecked, fileSize, lastModified, etag FROM {table} WHERE url = ?");
    connection.query_row(&sql, [url], read).optional()
}

/// Marks the chunks of a file, and moves them to where rows are used again.
fn forget_chunks(connection: &Connection, url: &str) -> rusqlite::Result<()> {
    let mut statement = connection.prepare("SELECT id FROM chunks WHERE url = ?")?;
    let chunks = statement.query_map([url], |row| row.get(0))?;
    for chunk in chunks.collect::<rusqlite::Result<Vec<i64>>>()? {
        Link::of(connection, chunk)?.move_to_tail(connection)?;
    }
    connection.execute(
        "UPDATE chunks SET url = ?, offset = -1, data_size = 0 WHERE url = ?",
        [INVALIDATED, url],
    )?;
    Ok(())
}

/// The place of a chunk in the list.
struct Link {
    id: i64,
    previous: Option<i64>,
    next: Option<i64>,
    head: Option<i64>,
    tail: Option<i64>,
}

impl Link {
    fn of(connection: &Connection, chunk: i64) -> rusqlite::Result<Self> {
        connection.query_row(
            "SELECT id, prev, next, head, tail FROM linked_chunks, linked_chunks_head_tail \
             WHERE chunk_id = ?",
            [chunk],
            |row| {
                Ok(Self {
                    id: row.get(0)?,
                    previous: row.get(1)?,
                    next: row.get(2)?,
                    head: row.get(3)?,
                    tail: row.get(4)?,
                })
            },
        )
    }

    /// Joins the neighbours, so that the link is no longer between them.
    fn cut(&self, connection: &Connection) -> rusqlite::Result<()> {
        set_next(connection, self.previous, self.next)?;
        set_previous(connection, self.next, self.previous)
    }

    /// Makes this the chunk that was used last.
    fn move_to_head(&self, connection: &Connection) -> rusqlite::Result<()> {
        let id = Some(self.id);
        if id == self.head {
            return Ok(());
        }
        self.cut(connection)?;
        set_previous(connection, self.head, id)?;
        set_previous(connection, id, None)?;
        set_next(connection, id, self.head)?;
        let tail = if id == self.tail {
            self.previous
        } else {
            self.tail
        };
        set_ends(connection, id, tail)
    }

    /// Makes this the chunk that is replaced first.
    fn move_to_tail(&self, connection: &Connection) -> rusqlite::Result<()> {
        let id = Some(self.id);
        if id == self.tail {
            return Ok(());
        }
        self.cut(connection)?;
        set_next(connection, self.tail, id)?;
        set_previous(connection, id, self.tail)?;
        set_next(connection, id, None)?;
        let head = if id == self.head {
            self.next
        } else {
            self.head
        };
        set_ends(connection, head, id)
    }
}

fn set_next(connection: &Connection, link: Option<i64>, next: Option<i64>) -> rusqlite::Result<()> {
    let sql = "UPDATE linked_chunks SET next = ? WHERE id = ?";
    connection.execute(sql, [next, link]).map(|_| ())
}

fn set_previous(
    connection: &Connection,
    link: Option<i64>,
    previous: Option<i64>,
) -> rusqlite::Result<()> {
    let sql = "UPDATE linked_chunks SET prev = ? WHERE id = ?";
    connection.execute(sql, [previous, link]).map(|_| ())
}

fn set_ends(connection: &Connection, head: Option<i64>, tail: Option<i64>) -> rusqlite::Result<()> {
    let sql = "UPDATE linked_chunks_head_tail SET head = ?, tail = ?";
    connection.execute(sql, [head, tail]).map(|_| ())
}

/// The first thing that is wrong in the tables.
fn find_problem(connection: &Connection) -> rusqlite::Result<Option<&'static str>> {
    for (sql, problem) in [
        (
            "SELECT 1 FROM chunk_data WHERE id NOT IN (SELECT data_id FROM chunks)",
            "there is data without a chunk",
        ),
        (
            "SELECT 1 FROM chunks WHERE id NOT IN (SELECT chunk_id FROM linked_chunks)",
            "there is a chunk without a place in the list",
        ),
        (
            "SELECT 1 FROM chunks WHERE url <> 'invalidated' \
             AND url NOT IN (SELECT url FROM properties)",
            "there is a chunk of an unknown file",
        ),
    ] {
        if connection.prepare(sql)?.exists([])? {
            return Ok(Some(problem));
        }
    }
    let (head, tail) = connection.query_row(
        "SELECT head, tail FROM linked_chunks_head_tail",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    let mut statement = connection.prepare("SELECT id, prev, next FROM linked_chunks")?;
    let links = statement.query_map([], |row| Ok((row.get(0)?, (row.get(1)?, row.get(2)?))))?;
    let mut links: std::collections::HashMap<i64, (Option<i64>, Option<i64>)> =
        links.collect::<rusqlite::Result<_>>()?;
    let mut previous = None;
    let mut current: Option<i64> = head;
    while let Some(id) = current {
        // Each link can be visited once, so a circle ends here too.
        match links.remove(&id) {
            Some((back, next)) if back == previous => {
                previous = current;
                current = next;
            }
            _ => return Ok(Some("the list is broken")),
        }
    }
    Ok((previous != tail || !links.is_empty()).then_some("the list is broken"))
}
