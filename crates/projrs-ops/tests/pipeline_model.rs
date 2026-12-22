//! Pipelines, compared with the models in `docs/design/quint/pipeline.qnt` and
//! `docs/design/lean/Projrs/Pipeline.lean`.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;

use projrs_core::{Coord, IoUnits, Operation};
use projrs_ops::{OperationError, ProjOperation};
use serde::Deserialize;

const RUNS: &str = include_str!("../../../tests/data/models/pipeline.json");
const UNITS: &str = include_str!("../../../tests/data/models/units.txt");

#[derive(Deserialize)]
struct Model {
    rules: BTreeSet<String>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    definition: String,
    runs: Vec<Run>,
    rules: BTreeSet<String>,
}

#[derive(Deserialize)]
struct Run {
    forward: bool,
    start: [f64; 2],
    result: Option<[f64; 2]>,
}

#[test]
fn runs_match_the_model() {
    let model: Model = serde_json::from_str(RUNS).unwrap();
    let mut covered = BTreeSet::new();
    for case in &model.cases {
        let pipeline = ProjOperation::new(&case.definition).unwrap();
        for run in &case.runs {
            let start = Coord::from_xy(run.start[0], run.start[1]);
            let result = if run.forward {
                pipeline.forward(start)
            } else {
                pipeline.inverse(start)
            };
            let context = format!("{} from {:?}: {result:?}", case.definition, run.start);
            match (&result, run.result) {
                (Ok(coord), Some([x, y])) => {
                    let distance = (coord.x - x).abs().max((coord.y - y).abs());
                    assert!(distance < 1e-12, "{context}, expected {x} {y}");
                }
                (Err(_), None) => {}
                _ => unreachable!("{context}, expected {:?}", run.result),
            }
        }
        covered.extend(case.rules.iter().cloned());
    }
    assert_eq!(covered, model.rules, "every rule of the model has a case");
}

fn step(kind: char) -> &'static str {
    match kind {
        'a' => " step proj=axisswap order=2,1",
        'l' => " step proj=longlat",
        'm' => " step proj=merc",
        'M' => " step proj=merc inv",
        'c' => " step proj=cart",
        'C' => " step proj=cart inv",
        _ => unreachable!("unknown step {kind}"),
    }
}

const fn unit_name(units: IoUnits) -> &'static str {
    match units {
        IoUnits::Radians => "radians",
        IoUnits::Projected => "projected",
        IoUnits::Cartesian => "cartesian",
        _ => "any",
    }
}

#[test]
fn units_match_the_model() {
    let mut count = 0;
    for line in UNITS.lines().filter(|line| !line.starts_with('#')) {
        let (steps, expected) = line.split_once(' ').unwrap();
        let definition: String = steps.chars().map(step).collect();
        let actual = match ProjOperation::new(&format!("proj=pipeline{definition}")) {
            Ok(pipeline) => format!(
                "{} {}",
                unit_name(pipeline.input_units()),
                unit_name(pipeline.output_units())
            ),
            Err(OperationError::MismatchedUnits { step }) => format!("mismatch {step}"),
            Err(error) => error.to_string(),
        };
        assert_eq!(actual, expected, "{steps}");
        count += 1;
    }
    assert_eq!(count, 6 + 36 + 216 + 1296);
}
