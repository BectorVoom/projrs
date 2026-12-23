// Upstream: PROJ/data/CMakeLists.txt

//! A folder like the one that upstream's build makes for its tests.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Files of `PROJ/data`, with their names in the folder.
const FILES: &[(&str, &str)] = &[
    ("GL27", "GL27"),
    ("nad27", "nad27"),
    ("nad83", "nad83"),
    ("ITRF2000", "ITRF2000"),
    ("proj.ini", "proj.ini"),
    ("tests/alaska", "alaska"),
    ("tests/BETA2007.gsb", "BETA2007.gsb"),
    ("tests/conus", "conus"),
    ("tests/MD", "MD"),
    ("tests/ntf_r93.gsb", "ntf_r93.gsb"),
    ("tests/ntv1_can.dat", "ntv1_can.dat"),
    ("tests/egm96_15_downsampled.gtx", "egm96_15.gtx"),
    ("tests/ntv2_0_downsampled.gsb", "ntv2_0.gsb"),
    ("tests/conus", "dir with space/myconus"),
];

/// The folder, built once for each version of a test program.
///
/// Nextest runs each test in its own process, so a lock decides which one
/// builds.
pub fn data_directory(program: &str) -> &'static PathBuf {
    static DIRECTORY: OnceLock<PathBuf> = OnceLock::new();
    DIRECTORY.get_or_init(|| {
        let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(program);
        fs::create_dir_all(&directory).unwrap();
        let lock = fs::File::create(directory.join("lock")).unwrap();
        lock.lock().unwrap();
        let executable = std::env::current_exe().unwrap();
        let compiled = executable.metadata().unwrap().modified().unwrap();
        let stamp = compiled
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder = directory.join(stamp.to_string());
        // The database is written last, so it shows that the folder is complete.
        let database = folder.join("proj.db");
        if !database.exists() {
            for entry in fs::read_dir(&directory).unwrap() {
                let old = entry.unwrap().path();
                if old.is_dir() {
                    fs::remove_dir_all(old).unwrap();
                }
            }
            fs::create_dir_all(folder.join("dir with space")).unwrap();
            fs::create_dir_all(folder.join("tests")).unwrap();
            let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../PROJ/data");
            for (from, to) in FILES {
                fs::copy(source.join(from), folder.join(to)).unwrap();
            }
            for entry in fs::read_dir(source.join("tests")).unwrap() {
                let entry = entry.unwrap();
                fs::copy(entry.path(), folder.join("tests").join(entry.file_name())).unwrap();
            }
            let unfinished = folder.join("unfinished.db");
            xtask::build_db::build(&unfinished).unwrap();
            fs::rename(unfinished, database).unwrap();
        }
        folder
    })
}
