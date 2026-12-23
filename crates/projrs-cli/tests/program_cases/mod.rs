//! Runs a program and compares what it writes.

#![allow(clippy::unwrap_used)]

use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

use crate::data_directory::data_directory;

/// The program, its arguments, its input, the exit code, the output, and the
/// error output.
pub type Case = (
    &'static str,
    &'static [&'static str],
    &'static str,
    i32,
    &'static str,
    &'static str,
);

/// The files that some cases read.
const FILES: &[(&str, &[u8])] = &[
    ("a.txt", b"12 55\n3 4\n"),
    ("b.txt", b"\xef\xbb\xbf12 55\n# x\n1 2 3"),
    ("def.txt", b"+proj=merc +ellps=GRS80\n"),
];

fn path_of(program: &str) -> &'static str {
    match program {
        "cct" => env!("CARGO_BIN_EXE_cct"),
        "cs2cs" => env!("CARGO_BIN_EXE_cs2cs"),
        "geod" => env!("CARGO_BIN_EXE_geod"),
        "invgeod" => env!("CARGO_BIN_EXE_invgeod"),
        "invproj" => env!("CARGO_BIN_EXE_invproj"),
        _ => env!("CARGO_BIN_EXE_proj"),
    }
}

/// Runs all cases, and reports those that differ.
pub fn check(test: &str, cases: &[Case]) {
    let folder = tempfile::tempdir().unwrap();
    for (name, content) in FILES {
        fs::write(folder.path().join(name), content).unwrap();
    }
    let mut failures = Vec::new();
    for &(program, arguments, input, code, output, errors) in cases {
        let mut child = Command::new(path_of(program))
            .args(arguments)
            .current_dir(folder.path())
            .env("PROJ_DATA", data_directory(test))
            .env_remove("PROJ_LIB")
            .env_remove("PROJ_DEBUG")
            .env_remove("PROJ_NETWORK")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // A program that ends early does not read its input.
        let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
        let result = child.wait_with_output().unwrap();
        let actual = (
            result.status.code(),
            String::from_utf8_lossy(&result.stdout).into_owned(),
            String::from_utf8_lossy(&result.stderr).into_owned(),
        );
        if actual != (Some(code), output.to_owned(), errors.to_owned()) {
            failures.push(format!(
                "{program} {arguments:?} {input:?}\n  expected {:?}\n  actual {actual:?}",
                (code, output, errors)
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} cases differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}
