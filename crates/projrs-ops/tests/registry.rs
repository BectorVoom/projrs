//! The list of operations is the same as upstream's.

#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The names and descriptions of the `PROJ_HEAD` lines of a source text.
fn heads(text: &str) -> impl Iterator<Item = (String, String)> {
    text.split("\nPROJ_HEAD(").skip(1).map(|entry| {
        let (name, rest) = entry.split_once(',').unwrap();
        let description = rest.split('"').nth(1).unwrap();
        (name.trim().to_owned(), description.to_owned())
    })
}

fn upstream_source() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../PROJ/src")
}

#[test]
fn every_upstream_operation_is_registered() {
    let text = std::fs::read_to_string(upstream_source().join("pj_list.h")).unwrap();
    let upstream: BTreeSet<_> = heads(&text).map(|(name, _)| name).collect();
    assert_eq!(upstream.len(), 192);
    let ours: BTreeSet<_> = projrs_ops::operations()
        .map(|operation| operation.name.to_owned())
        .chain(["pipeline".to_owned()])
        .collect();
    assert_eq!(ours, upstream);
}

/// `proj -l` prints the descriptions of the source files. Some in `pj_list.h` differ.
#[test]
fn descriptions_are_those_of_the_source_files() {
    let pipeline = std::fs::read_to_string(upstream_source().join("pipeline.cpp")).unwrap();
    let mut upstream: BTreeMap<_, _> = heads(&pipeline).collect();
    for directory in ["projections", "conversions", "transformations"] {
        for entry in std::fs::read_dir(upstream_source().join(directory)).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|extension| extension == "cpp") {
                upstream.extend(heads(&std::fs::read_to_string(path).unwrap()));
            }
        }
    }
    let different: Vec<_> = projrs_ops::operations()
        .filter(|operation| {
            upstream
                .get(operation.name)
                .is_none_or(|description| description != operation.description)
        })
        .map(|operation| (operation.name, operation.description))
        .collect();
    assert!(different.is_empty(), "{different:#?}");
}

#[test]
fn no_name_is_registered_twice() {
    let mut names: Vec<_> = projrs_ops::operations().map(|entry| entry.name).collect();
    let count = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), count);
}
