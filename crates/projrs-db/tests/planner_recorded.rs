// Upstream: PROJ/test/unit/test_operationfactory.cpp

//! Every search for operations in upstream's unit tests of the planner.
//!
//! `cargo xtask gen-reference` runs these unit tests with a recorder, which
//! writes the CRSs and the options of each search, and the operations that
//! upstream finds. Names, accuracies, areas, PROJ strings, and the order must be
//! the same. If upstream refuses a search, any error is accepted.

#![allow(clippy::unwrap_used)]

mod planner;
mod proj_db;

use std::path::Path;
use std::sync::Arc;

use projrs_core::catalog::{AuthorityCode, OperationCatalog};
use projrs_core::conversion::CoordinateOperation;
use projrs_core::crs::Crs;
use projrs_core::metadata::Extent;
use projrs_core::proj_string::writer::{ProjStringExport, ProjStringOptions};
use projrs_core::projjson::ProjJsonReader;
use projrs_ops::planner::{
    ExtentUse, GridUse, IntermediateUse, OperationPlanner, PlannerBuilder, SpatialCriterion,
};
use sha2::{Digest, Sha256};

const REFERENCE: &str = "../../tests/data/reference/searches";

/// As in `xtask/src/searches.rs`.
const MOST_OPERATIONS: usize = 3;

/// One search of upstream's tests.
struct Search<'a> {
    test: &'a str,
    source: &'a str,
    target: &'a str,
    options: &'a str,
    operations: Vec<&'a str>,
}

fn searches(text: &str) -> Vec<Search<'_>> {
    let records = text
        .split("\n# ")
        .map(|record| record.trim_start_matches("# "));
    records
        .map(|record| {
            let mut lines = record.lines();
            Search {
                test: lines.next().unwrap(),
                source: lines.next().unwrap().strip_prefix("< ").unwrap(),
                target: lines.next().unwrap().strip_prefix("> ").unwrap(),
                options: lines.next().unwrap().strip_prefix("@ ").unwrap(),
                operations: lines.collect(),
            }
        })
        .collect()
}

fn read(catalog: &Arc<dyn OperationCatalog>, text: &str) -> Result<Crs, String> {
    if text.starts_with('{') {
        let reader = ProjJsonReader::new().with_catalog(&**catalog);
        let parsed = reader.read_crs(text).map_err(|error| error.to_string())?;
        Ok(parsed.value)
    } else {
        Ok(planner::crs(catalog, text))
    }
}

/// The planner with the options of `CoordinateOperationContext`.
fn planner_with(catalog: &Arc<dyn OperationCatalog>, options: &str) -> OperationPlanner {
    let mut planner: PlannerBuilder = OperationPlanner::builder();
    let mut over = Vec::new();
    for option in options.split(' ') {
        let (key, value) = option.split_once('=').unwrap();
        let number = || value.parse::<f64>().unwrap();
        planner = match (key, value) {
            ("catalog", "-") => planner,
            ("catalog", authority) => planner.catalog(Arc::clone(catalog)).authority(authority),
            ("area", _) => {
                let box_: Vec<f64> = value.split(',').map(|part| part.parse().unwrap()).collect();
                let [west, south, east, north] = box_[..] else {
                    unreachable!("{value}");
                };
                planner.area_of_interest(Extent::from_bounds(west, south, east, north).unwrap())
            }
            ("accuracy", _) => planner.desired_accuracy(number()),
            ("extent", _) => planner.extent_use(match value {
                "0" => ExtentUse::None,
                "1" => ExtentUse::Both,
                "2" => ExtentUse::Intersection,
                _ => ExtentUse::Smallest,
            }),
            ("spatial", _) => planner.spatial_criterion(match value {
                "0" => SpatialCriterion::StrictContainment,
                _ => SpatialCriterion::PartialIntersection,
            }),
            ("grids", _) => planner.grid_use(match value {
                "0" => GridUse::Sorting,
                "1" => GridUse::DiscardMissing,
                "2" => GridUse::Ignore,
                _ => GridUse::KnownAvailable,
            }),
            ("intermediate", _) => planner.intermediate_use(match value {
                "0" => IntermediateUse::Always,
                "1" => IntermediateUse::IfNoDirect,
                _ => IntermediateUse::Never,
            }),
            ("names", _) => planner.use_proj_grid_names(value == "1"),
            ("superseded", _) => planner.discard_superseded(value == "0"),
            ("ballpark", _) => planner.allow_ballpark(value == "1"),
            ("over", _) => {
                over.push(value.parse::<AuthorityCode>().unwrap());
                planner
            }
            ("from", _) => planner.source_epoch(number()),
            ("to", _) => planner.target_epoch(number()),
            _ => unreachable!("{option}"),
        };
    }
    planner.intermediates(over).build()
}

/// A number as `%.17g` in C.
fn number(value: f64) -> String {
    let scientific = format!("{value:.16e}");
    let exponent: i32 = scientific.split_once('e').unwrap().1.parse().unwrap();
    let digits = usize::try_from(16 - exponent).unwrap();
    let text = format!("{value:.digits$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}

fn area(operation: &CoordinateOperation) -> String {
    let extent = operation
        .domains()
        .first()
        .and_then(|domain| domain.domain_of_validity());
    match extent.and_then(|extent| extent.geographic_elements().first()) {
        Some(area) => [area.west(), area.south(), area.east(), area.north()]
            .map(number)
            .join(","),
        None => "-".to_owned(),
    }
}

/// The line that the recorder writes for an operation.
fn describe(operation: &CoordinateOperation) -> String {
    let accuracy = operation.accuracies().first();
    let ballpark = operation.has_ballpark_transformation();
    let text = operation.to_proj_string(&ProjStringOptions::new());
    [
        operation.properties().name(),
        accuracy.map_or("-", |accuracy| accuracy.value()),
        if ballpark { "ballpark" } else { "-" },
        &area(operation),
        text.as_deref().unwrap_or("-"),
    ]
    .map(|field| field.replace('\n', "\\n"))
    .join("\t")
}

fn run(catalog: &Arc<dyn OperationCatalog>, search: &Search<'_>) -> Result<Vec<String>, String> {
    let source = read(catalog, search.source)?;
    let target = read(catalog, search.target)?;
    let found = planner_with(catalog, search.options)
        .operations(&source, &target)
        .map_err(|error| error.to_string())?;
    let mut lines: Vec<String> = found.iter().map(describe).collect();
    // The references have the first operations, and a hash of all.
    if lines.len() > MOST_OPERATIONS {
        let digest = Sha256::digest(lines.join("\n"));
        let digest: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
        let count = lines.len();
        lines.truncate(MOST_OPERATIONS);
        lines.push(format!("= {count} {digest}"));
    }
    Ok(lines)
}

fn check(part: usize) {
    let catalog: Arc<dyn OperationCatalog> = Arc::new(proj_db::sqlite());
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(REFERENCE)
        .join(format!("part-{part}.txt"));
    let text = std::fs::read_to_string(path).unwrap();
    let mut differences = Vec::new();
    for search in searches(&text) {
        let upstream_fails = search
            .operations
            .first()
            .is_some_and(|line| line.starts_with("! "));
        let result = match run(&catalog, &search) {
            Ok(actual) if actual == search.operations => continue,
            Err(_) if upstream_fails => continue,
            result => result,
        };
        differences.push(format!(
            "{} [{}]\n  from {:.200}\n  to {:.200}\n  upstream {:#?}\n  projrs {result:#?}",
            search.test, search.options, search.source, search.target, search.operations,
        ));
    }
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

#[test]
fn searches_of_part_1() {
    check(1);
}

#[test]
fn searches_of_part_2() {
    check(2);
}

#[test]
fn searches_of_part_3() {
    check(3);
}

#[test]
fn searches_of_part_4() {
    check(4);
}

#[test]
fn searches_of_part_5() {
    check(5);
}

#[test]
fn searches_of_part_6() {
    check(6);
}
