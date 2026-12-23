//! The memory that a scan of a large grid needs.
//!
//! This is the only test here, so nothing else uses memory in the process.

#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::float_cmp)]

use std::fs::File;
use std::io::Write;
use std::sync::Arc;

use projrs_core::file_system::{Access, FileSystem, StdFileSystem};
use projrs_grids::{BlockCache, GridError, GridFile, GridFiles, GridKind, LocalFile, Vertical};

const MEBIBYTE: u64 = 1024 * 1024;
const LIMIT: u64 = 32 * MEBIBYTE;
const WIDTH: u64 = 8192;
const HEIGHT: u64 = 10 * LIMIT / (WIDTH * 4);

struct Files(tempfile::TempDir, Arc<BlockCache>);

impl GridFiles for Files {
    fn open(&self, name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        let path = self.0.path().join(name);
        let file = StdFileSystem.open(&path, Access::Read).unwrap();
        Ok(Arc::new(LocalFile::new(name.to_owned(), file)))
    }

    fn cache(&self) -> &Arc<BlockCache> {
        &self.1
    }
}

/// The largest memory that the process has had, in bytes.
fn peak() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let line = status.lines().find(|line| line.starts_with("VmHWM:"));
    let number = line.unwrap().split_whitespace().nth(1).unwrap();
    number.parse::<u64>().unwrap() * 1024
}

#[test]
fn a_scan_stays_within_the_limit_of_the_cache() {
    let files = Files(
        tempfile::tempdir().unwrap(),
        Arc::new(BlockCache::new(LIMIT)),
    );
    let mut file = File::create(files.0.path().join("large.gtx")).unwrap();
    for number in [-80.0, -170.0, 0.01, 0.04_f64] {
        file.write_all(&number.to_be_bytes()).unwrap();
    }
    for count in [HEIGHT, WIDTH] {
        let count = u32::try_from(count).unwrap();
        file.write_all(&count.to_be_bytes()).unwrap();
    }
    // The values are 0, and the file system does not store them.
    file.set_len(40 + WIDTH * HEIGHT * 4).unwrap();

    let set = Vertical::open(&files, "large.gtx").unwrap();
    let grid = &set.grids()[0];
    let values = grid.values().unwrap();
    let before = peak();
    for _ in 0..2 {
        for y in 0..grid.height() {
            assert_eq!(values.value_at(y % grid.width(), y).unwrap(), 0.0);
        }
    }
    let used = peak() - before;
    assert!(used <= LIMIT + 64 * MEBIBYTE, "{used} bytes");
    // The rest of the limit is too small for one more row.
    assert!(files.cache().bytes() <= LIMIT);
    assert!(files.cache().bytes() > LIMIT - WIDTH * 4 - 1024);
}
