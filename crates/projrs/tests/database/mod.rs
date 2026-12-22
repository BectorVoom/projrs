//! The catalog for tests.

#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::OnceLock;

/// The real database, built once for this test program. Each program needs its
/// own name.
///
/// Nextest runs each test in its own process, so a lock decides which one
/// builds. The build time of the program is part of the name, so a newer
/// program never uses an older file.
pub fn database(program: &str) -> &'static PathBuf {
    static DATABASE: OnceLock<PathBuf> = OnceLock::new();
    DATABASE.get_or_init(|| {
        let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(program);
        std::fs::create_dir_all(&directory).unwrap();
        let lock = std::fs::File::create(directory.join("lock")).unwrap();
        lock.lock().unwrap();
        let executable = std::env::current_exe().unwrap();
        let compiled = executable.metadata().unwrap().modified().unwrap();
        let stamp = compiled
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder = directory.join(stamp.to_string());
        let path = folder.join("proj.db");
        if !path.exists() {
            for entry in std::fs::read_dir(&directory).unwrap() {
                let old = entry.unwrap().path();
                if old.is_dir() {
                    std::fs::remove_dir_all(old).unwrap();
                }
            }
            std::fs::create_dir_all(&folder).unwrap();
            xtask::build_db::build(&path).unwrap();
            xtask::build_db::build_catalog(&path, &folder.join("projrs.catalog")).unwrap();
        }
        path
    })
}
