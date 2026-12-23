//! Files that change while they are read, compared with the model in
//! `docs/design/quint/remote_file.qnt`.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use projrs_core::{DEG_TO_RAD, TransformError};
use projrs_grids::{BlockCache, GridError, GridFile, GridFiles, GridList, Vertical};
use serde::Deserialize;

const RUNS: &str = include_str!("../../../tests/data/models/remote_file.json");
const HEADER_SIZE: usize = 40;

#[derive(Deserialize)]
struct Model {
    rules: BTreeSet<String>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    /// Whether a read that sees another version fails.
    fails_after_change: bool,
    /// The reads before which the server gets a new version.
    changes: Vec<usize>,
    points: Vec<Point>,
    rules: BTreeSet<String>,
}

#[derive(Deserialize)]
struct Point {
    /// The version that gave the result, or -1.
    result: i32,
    opens: usize,
}

/// A GTX file with two rows. All nodes have the number of the version, so a mix of
/// versions gives a number between them.
fn file_content(version: usize) -> Vec<u8> {
    let mut content = Vec::new();
    for number in [0.0, 0.0, 1.0, 1.0_f64] {
        content.extend(number.to_be_bytes());
    }
    for count in [2, 2_i32] {
        content.extend(count.to_be_bytes());
    }
    let value = f32::from(u16::try_from(version).unwrap());
    for _ in 0..4 {
        content.extend(value.to_be_bytes());
    }
    content
}

#[derive(Debug)]
struct Server {
    changes: Vec<usize>,
    reads: AtomicUsize,
    /// Whether a read that sees another version fails instead of giving its bytes.
    fails_after_change: bool,
}

impl Server {
    /// The version after the changes before a read.
    fn version(&self, is_included: impl Fn(usize) -> bool) -> usize {
        1 + self.changes.iter().filter(|at| is_included(**at)).count()
    }
}

#[derive(Debug)]
struct RemoteFile {
    server: Arc<Server>,
    version: usize,
    has_changed: AtomicBool,
}

impl GridFile for RemoteFile {
    fn name(&self) -> &'static str {
        "remote.gtx"
    }

    fn size(&self) -> Result<u64, GridError> {
        Ok(file_content(1).len() as u64)
    }

    fn read_at(&self, offset: u64, buffer: &mut [u8]) -> Result<usize, GridError> {
        let start = usize::try_from(offset).unwrap();
        // The header is read when the file is opened, which is one step of the model.
        let version = if start < HEADER_SIZE {
            self.version
        } else {
            let read = self.server.reads.fetch_add(1, Ordering::Relaxed);
            self.server.version(|at| at <= read)
        };
        if version != self.version {
            self.has_changed.store(true, Ordering::Relaxed);
            if self.server.fails_after_change {
                return Err(GridError::Network {
                    name: self.name().to_owned(),
                    reason: "changed".to_owned(),
                });
            }
        }
        buffer.copy_from_slice(&file_content(version)[start..start + buffer.len()]);
        Ok(buffer.len())
    }

    fn has_changed(&self) -> bool {
        self.has_changed.load(Ordering::Relaxed)
    }
}

struct Files {
    server: Arc<Server>,
    cache: Arc<BlockCache>,
    opens: Mutex<usize>,
}

impl GridFiles for Files {
    fn open(&self, _name: &str) -> Result<Arc<dyn GridFile>, GridError> {
        *self.opens.lock().unwrap() += 1;
        let reads = self.server.reads.load(Ordering::Relaxed);
        Ok(Arc::new(RemoteFile {
            server: Arc::clone(&self.server),
            version: self.server.version(|at| at < reads),
            has_changed: AtomicBool::new(false),
        }))
    }

    fn cache(&self) -> &Arc<BlockCache> {
        &self.cache
    }
}

#[test]
fn changing_files_match_the_model() {
    let model: Model = serde_json::from_str(RUNS).unwrap();
    let mut covered = BTreeSet::new();
    for (number, case) in model.cases.iter().enumerate() {
        let files = Arc::new(Files {
            server: Arc::new(Server {
                changes: case.changes.clone(),
                reads: AtomicUsize::new(0),
                fails_after_change: case.fails_after_change,
            }),
            cache: Arc::default(),
            opens: Mutex::new(0),
        });
        let opener: Arc<dyn GridFiles> = files.clone();
        let grids = GridList::<Vertical>::open(opener, "remote.gtx").unwrap();
        for point in &case.points {
            let place = [0.5 * DEG_TO_RAD, 0.5 * DEG_TO_RAD];
            let expected = if point.result < 0 {
                Err(TransformError::NetworkFailure)
            } else {
                Ok(f64::from(point.result))
            };
            assert_eq!(grids.value_at(place, 1.0), expected, "case {number}");
            assert_eq!(*files.opens.lock().unwrap(), point.opens, "case {number}");
        }
        covered.extend(case.rules.iter().cloned());
    }
    assert_eq!(covered, model.rules, "every rule of the model has a case");
}
