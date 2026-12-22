// Upstream: PROJ/src/iso19111/operation/coordinateoperationfactory.cpp

//! The operations between 500 fixed pairs of CRSs, compared with upstream.
//!
//! `cargo xtask gen-reference` writes the expected names and PROJ strings for
//! the pairs in `tests/data/crs_pairs.txt`. They need no grids. The names, the
//! strings, and the order must be the same.

#![allow(clippy::unwrap_used)]

mod planner;
mod proj_db;

use std::path::Path;
use std::sync::Arc;

use planner::{between, builder};
use projrs_core::catalog::OperationCatalog;
use projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions};
use projrs_ops::planner::{GridUse, SpatialCriterion};

const REFERENCE: &str = "../../tests/data/reference/plans";

struct Pair {
    source: String,
    target: String,
    operations: Vec<String>,
}

/// The pairs of one file. The tests share them, so that they can run at the
/// same time.
fn pairs(part: usize) -> Vec<Pair> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(REFERENCE)
        .join(format!("part-{part}.txt"));
    let mut pairs: Vec<Pair> = Vec::new();
    for line in std::fs::read_to_string(path).unwrap().lines() {
        if let Some(header) = line.strip_prefix("# ") {
            let mut fields = header.split('\t').map(str::to_owned);
            pairs.push(Pair {
                source: fields.next().unwrap(),
                target: fields.next().unwrap(),
                operations: Vec::new(),
            });
        } else {
            pairs.last_mut().unwrap().operations.push(line.to_owned());
        }
    }
    pairs
}

fn differences(catalog: &Arc<dyn OperationCatalog>, pairs: &[Pair]) -> Vec<String> {
    let planner = builder(catalog, "")
        .spatial_criterion(SpatialCriterion::PartialIntersection)
        .grid_use(GridUse::Ignore);
    let mut differences = Vec::new();
    for pair in pairs {
        let actual: Vec<String> = between(catalog, planner.clone(), &pair.source, &pair.target)
            .iter()
            .map(|operation| {
                let text = operation.to_proj_string(&ProjStringOptions::new());
                let text = text.unwrap_or_else(|_| "-".to_owned());
                format!("{}\t{text}", operation.properties().name())
            })
            .collect();
        if actual != pair.operations {
            differences.push(format!(
                "{} to {}\n  expected {:#?}\n  got {actual:#?}",
                pair.source, pair.target, pair.operations
            ));
        }
    }
    differences
}

#[track_caller]
fn check_part(catalog: &Arc<dyn OperationCatalog>, part: usize) {
    let pairs = pairs(part);
    assert_eq!(pairs.len(), 125);
    let differences = differences(catalog, &pairs);
    assert!(
        differences.is_empty(),
        "{} pairs differ:\n{}",
        differences.len(),
        differences.join("\n")
    );
}

fn check_sqlite(part: usize) {
    let catalog: Arc<dyn OperationCatalog> = Arc::new(proj_db::sqlite());
    check_part(&catalog, part);
}

#[test]
fn crs_pairs_match_upstream_part_1() {
    check_sqlite(1);
}

#[test]
fn crs_pairs_match_upstream_part_2() {
    check_sqlite(2);
}

#[test]
fn crs_pairs_match_upstream_part_3() {
    check_sqlite(3);
}

#[test]
fn crs_pairs_match_upstream_part_4() {
    check_sqlite(4);
}

/// The compact catalog holds the same rows, so a part of the pairs is enough.
#[test]
fn crs_pairs_match_upstream_with_the_compact_catalog() {
    let catalog: Arc<dyn OperationCatalog> = Arc::new(proj_db::compact());
    check_part(&catalog, 1);
}
