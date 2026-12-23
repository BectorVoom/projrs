//! The parts of remote files that are kept on disk.

// Upstream: PROJ/test/unit/test_network.cpp

#![cfg(feature = "sqlite")]
#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use projrs_core::chunk_store::{ChunkStore, FileProperties};
use projrs_db::chunk_database::ChunkDatabase;
use rusqlite::Connection;
use tempfile::TempDir;

const URL: &str = "https://foo/my.tif";
const CHUNK: usize = 16384;
const START: i64 = 1_000_000;

struct Fixture {
    folder: TempDir,
    time: Arc<AtomicI64>,
}

impl Fixture {
    fn new() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
            time: Arc::new(AtomicI64::new(START)),
        }
    }

    fn path(&self) -> PathBuf {
        self.folder.path().join("new_folder/cache.db")
    }

    /// Opens the file with the limits of upstream: no more than `chunks`, and one day.
    fn open(&self, chunks: Option<u64>) -> ChunkDatabase {
        let time = Arc::clone(&self.time);
        let limit = chunks.map(|count| count * CHUNK as u64);
        ChunkDatabase::new(self.path(), limit, Some(Duration::from_secs(86400)))
            .with_clock(Arc::new(move || time.load(Ordering::Relaxed)))
    }

    fn count(&self, table: &str) -> i64 {
        let connection = Connection::open(self.path()).unwrap();
        let sql = format!("SELECT COUNT(*) FROM {table}");
        connection.query_row(&sql, [], |row| row.get(0)).unwrap()
    }
}

fn properties(etag: &str) -> FileProperties {
    FileProperties {
        size: 10_000_000,
        last_modified: "some_date".to_owned(),
        etag: etag.to_owned(),
    }
}

fn content(number: u64, size: usize) -> Vec<u8> {
    (0..size)
        .map(|i| ((number as usize + i) % 251) as u8)
        .collect()
}

/// Which of the first chunks are there. The order of use does not change.
fn known(fixture: &Fixture, url: &str) -> Vec<u64> {
    let connection = Connection::open(fixture.path()).unwrap();
    let sql = "SELECT offset / 16384 FROM chunks WHERE url = ? ORDER BY offset";
    let mut statement = connection.prepare(sql).unwrap();
    let rows = statement
        .query_map([url], |row| row.get::<_, i64>(0))
        .unwrap();
    rows.map(|number| number.unwrap() as u64).collect()
}

// Upstream: test_network.cpp networking.cache_basic
#[test]
fn chunks_are_there_after_opening_again() {
    let fixture = Fixture::new();
    let cache = fixture.open(None);
    assert_eq!(cache.properties(URL), None);
    assert_eq!(cache.chunk(URL, 0), None);
    cache.put_properties(URL, &properties("a"));
    assert_eq!(cache.chunk(URL, 0), None);
    cache.put_chunk(URL, 0, &content(0, CHUNK));
    cache.put_chunk(URL, 1, &content(1, 100));

    let cache = fixture.open(None);
    assert_eq!(cache.properties(URL), Some(properties("a")));
    assert_eq!(cache.chunk(URL, 0), Some(content(0, CHUNK)));
    assert_eq!(cache.chunk(URL, 1), Some(content(1, 100)));
    assert_eq!(cache.chunk("https://foo/other.tif", 0), None);
    // New content replaces the old one, with its size.
    cache.put_chunk(URL, 1, &content(9, 200));
    assert_eq!(cache.chunk(URL, 1), Some(content(9, 200)));
    cache.check().unwrap();
    assert_eq!(fixture.count("chunks"), 2);
}

// Upstream: test_network.cpp networking.cache_saturation
#[test]
fn a_new_chunk_replaces_the_oldest_one() {
    let fixture = Fixture::new();
    let cache = fixture.open(Some(3));
    cache.put_properties(URL, &properties("a"));
    for number in 0..3 {
        cache.put_chunk(URL, number, &content(number, CHUNK));
    }
    // Now 1 is the oldest one, and then 2.
    cache.chunk(URL, 0).unwrap();
    cache.put_chunk(URL, 3, &content(3, CHUNK));
    assert_eq!(known(&fixture, URL), [0, 2, 3]);
    cache.check().unwrap();
    // Use the one in the middle of the list.
    cache.chunk(URL, 0).unwrap();
    cache.check().unwrap();
    cache.put_chunk(URL, 4, &content(4, CHUNK));
    assert_eq!(known(&fixture, URL), [0, 3, 4]);
    for table in ["chunk_data", "chunks", "linked_chunks"] {
        assert_eq!(fixture.count(table), 3);
    }
    for number in [0, 3, 4] {
        assert_eq!(cache.chunk(URL, number), Some(content(number, CHUNK)));
    }
    cache.check().unwrap();
}

// Upstream: test_network.cpp networking.cache_ttl
#[test]
fn old_properties_are_not_used() {
    let fixture = Fixture::new();
    let cache = fixture.open(None);
    cache.put_properties(URL, &properties("a"));
    cache.put_chunk(URL, 0, &content(0, CHUNK));
    fixture.time.store(START + 86400, Ordering::Relaxed);
    assert_eq!(cache.properties(URL), Some(properties("a")));
    fixture.time.store(START + 86401, Ordering::Relaxed);
    assert_eq!(cache.properties(URL), None);
    // Without a time to live they never get old.
    let forever = ChunkDatabase::new(fixture.path(), None, None);
    assert_eq!(forever.properties(URL), Some(properties("a")));

    // The server says that nothing has changed, so the chunk can be used.
    cache.put_properties(URL, &properties("a"));
    assert_eq!(cache.properties(URL), Some(properties("a")));
    assert_eq!(cache.chunk(URL, 0), Some(content(0, CHUNK)));
}

#[test]
fn chunks_of_a_changed_file_are_forgotten() {
    let fixture = Fixture::new();
    let cache = fixture.open(None);
    let other = "https://foo/other.tif";
    for url in [URL, other] {
        cache.put_properties(url, &properties("a"));
        for number in 0..2 {
            cache.put_chunk(url, number, &content(number, CHUNK));
        }
    }
    cache.put_properties(URL, &properties("b"));
    cache.check().unwrap();
    assert_eq!(cache.properties(URL), Some(properties("b")));
    assert!(known(&fixture, URL).is_empty());
    assert_eq!(known(&fixture, other), [0, 1]);
    // Their rows are used again.
    for number in 0..3 {
        cache.put_chunk(URL, number, &content(7, CHUNK));
        cache.check().unwrap();
    }
    assert_eq!(known(&fixture, URL), [0, 1, 2]);
    assert_eq!(known(&fixture, other), [0, 1]);
    assert_eq!(fixture.count("chunks"), 5);
}

// Upstream: test_network.cpp networking.cache_lock
#[test]
fn another_process_can_have_the_lock() {
    let fixture = Fixture::new();
    let cache = fixture.open(None);
    cache.put_properties(URL, &properties("a"));

    let other = Connection::open(fixture.path()).unwrap();
    other.execute_batch("BEGIN EXCLUSIVE").unwrap();
    let start = Instant::now();
    assert_eq!(cache.properties(URL), None);
    let waited = start.elapsed().as_secs_f64();
    assert!((1.0..4.0).contains(&waited), "{waited} s");
    // The lock is free soon enough.
    std::thread::scope(|scope| {
        let waiting = scope.spawn(|| cache.properties(URL));
        std::thread::sleep(Duration::from_millis(200));
        other.execute_batch("COMMIT").unwrap();
        assert_eq!(waiting.join().unwrap(), Some(properties("a")));
    });
    // Nothing keeps the file locked between two uses.
    other.execute_batch("BEGIN EXCLUSIVE; COMMIT").unwrap();
}

// Upstream: test_network.cpp networking.proj_grid_cache_clear
#[test]
fn clearing_removes_the_file() {
    let fixture = Fixture::new();
    let cache = fixture.open(None);
    cache.clear().unwrap();
    cache.put_properties(URL, &properties("a"));
    assert!(fixture.path().exists());
    cache.clear().unwrap();
    assert!(!fixture.path().exists());
    assert_eq!(cache.properties(URL), None);
}

#[test]
fn a_damaged_file_keeps_nothing() {
    let fixture = Fixture::new();
    std::fs::create_dir_all(fixture.path().parent().unwrap()).unwrap();
    std::fs::write(fixture.path(), content(0, 5000)).unwrap();
    let cache = fixture.open(None);
    cache.put_properties(URL, &properties("a"));
    cache.put_chunk(URL, 0, &content(0, CHUNK));
    assert_eq!((cache.properties(URL), cache.chunk(URL, 0)), (None, None));
    assert!(cache.check().is_err());
    cache.clear().unwrap();
    cache.put_properties(URL, &properties("a"));
    assert_eq!(cache.properties(URL), Some(properties("a")));
}

#[test]
fn impossible_chunks_are_ignored() {
    let fixture = Fixture::new();
    let cache = fixture.open(None);
    cache.put_properties(URL, &properties("a"));
    for number in [u64::MAX, u64::MAX / CHUNK as u64] {
        cache.put_chunk(URL, number, &content(0, CHUNK));
        assert_eq!(cache.chunk(URL, number), None);
    }
    cache.put_chunk(URL, 0, &content(0, CHUNK + 1));
    assert_eq!(cache.chunk(URL, 0), None);
    assert_eq!(fixture.count("chunks"), 0);
}

#[test]
fn the_chunk_that_was_used_last_can_be_forgotten() {
    let fixture = Fixture::new();
    let cache = fixture.open(None);
    let other = "https://foo/other.tif";
    cache.put_properties(other, &properties("a"));
    cache.put_properties(URL, &properties("a"));
    cache.put_chunk(other, 0, &content(1, CHUNK));
    cache.put_chunk(URL, 0, &content(2, CHUNK));
    cache.put_properties(URL, &properties("b"));
    cache.check().unwrap();
    // The next chunk uses the free row.
    cache.put_chunk(URL, 0, &content(3, CHUNK));
    cache.check().unwrap();
    assert_eq!(cache.chunk(URL, 0), Some(content(3, CHUNK)));
    assert_eq!(cache.chunk(other, 0), Some(content(1, CHUNK)));
    assert_eq!(fixture.count("chunks"), 2);
}

#[test]
fn threads_and_databases_share_a_file() {
    let fixture = Fixture::new();
    let shared = fixture.open(None);
    std::thread::scope(|scope| {
        for thread in 0..4_u64 {
            let (fixture, shared) = (&fixture, &shared);
            scope.spawn(move || {
                // Half of the threads have a database of their own.
                let own = (thread % 2 == 0).then(|| fixture.open(None));
                let cache = own.as_ref().unwrap_or(shared);
                let url = format!("https://foo/{thread}.tif");
                cache.put_properties(&url, &properties("a"));
                for number in 0..4 {
                    cache.put_chunk(&url, number, &content(thread, CHUNK));
                    assert_eq!(cache.chunk(&url, number), Some(content(thread, CHUNK)));
                }
            });
        }
    });
    shared.check().unwrap();
    assert_eq!(fixture.count("chunks"), 16);
}

#[test]
fn whole_files_are_remembered() {
    let fixture = Fixture::new();
    let cache = fixture.open(None);
    assert_eq!(cache.download(URL).unwrap(), None);
    cache.put_download(URL, &properties("a")).unwrap();
    let download = cache.download(URL).unwrap().unwrap();
    assert_eq!(
        (download.properties, download.is_expired),
        (properties("a"), false)
    );
    fixture.time.store(START + 86401, Ordering::Relaxed);
    assert!(cache.download(URL).unwrap().unwrap().is_expired);
    cache.put_download(URL, &properties("b")).unwrap();
    let download = cache.download(URL).unwrap().unwrap();
    assert_eq!(
        (download.properties, download.is_expired),
        (properties("b"), false)
    );
    // They are not mixed with files that are read in parts.
    assert_eq!(cache.properties(URL), None);
}
