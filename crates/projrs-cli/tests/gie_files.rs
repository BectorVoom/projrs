// Upstream: PROJ/test/CMakeLists.txt

//! Runs upstream's `.gie` and `.gigs` files with `gie`. Nothing may be skipped, except
//! files that need the server of PROJ, which run with `PROJRS_TEST_NETWORK=1`.

#![allow(clippy::unwrap_used)]

mod data_directory;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use data_directory::data_directory;

/// Files that need grids from the server.
const NETWORK_FILES: &[&str] = &["epsg_grid.gie", "nkg.gie", "tinshift_gpkg_network.gie"];

fn files() -> Vec<PathBuf> {
    let test = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../PROJ/test");
    let mut files = Vec::new();
    for folder in ["gie", "gigs"] {
        for entry in fs::read_dir(test.join(folder)).unwrap() {
            let path = entry.unwrap().path();
            // Files that end in `.failing` are known failures of upstream.
            if path.extension().is_some_and(|end| end == "gie") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

/// Runs files, and returns the output of each that does not end well.
fn run(files: &[PathBuf], uses_network: bool) -> Vec<String> {
    let run = |file: &PathBuf| {
        let user = tempfile::tempdir().unwrap();
        let output = Command::new(env!("CARGO_BIN_EXE_gie"))
            .arg(file)
            .env("PROJ_DATA", data_directory("gie_files"))
            .env("PROJ_USER_WRITABLE_DIRECTORY", user.path())
            .env("PROJ_NETWORK", if uses_network { "ON" } else { "OFF" })
            .output()
            .unwrap();
        let text = String::from_utf8(output.stdout).unwrap();
        let is_complete = text.contains(" 0 tests skipped,  0 tests failed.\n");
        let is_good = output.status.success() && is_complete && output.stderr.is_empty();
        let errors = String::from_utf8_lossy(&output.stderr);
        (!is_good).then(|| format!("{text}{errors}"))
    };
    std::thread::scope(|scope| {
        let runs: Vec<_> = files
            .iter()
            .map(|file| scope.spawn(move || run(file)))
            .collect();
        let runs = runs.into_iter().filter_map(|run| run.join().unwrap());
        runs.collect()
    })
}

fn needs_network(file: &Path) -> bool {
    NETWORK_FILES.iter().any(|name| file.ends_with(name))
}

#[test]
fn every_file_passes() {
    let files: Vec<_> = files()
        .into_iter()
        .filter(|file| !needs_network(file))
        .collect();
    assert!(files.len() > 30, "{files:?}");
    let problems = run(&files, false);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn files_with_grids_from_the_server_pass() {
    let files: Vec<_> = files()
        .into_iter()
        .filter(|file| needs_network(file))
        .collect();
    assert_eq!(files.len(), NETWORK_FILES.len());
    if std::env::var_os("PROJRS_TEST_NETWORK").is_none() {
        return;
    }
    let problems = run(&files, true);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}
