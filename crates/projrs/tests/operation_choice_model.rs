//! The choice between several operations, compared with the model in
//! `docs/design/quint/operation_choice.qnt`.

#![allow(clippy::unwrap_used)]

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};

use projrs::testing::candidates::{Candidate, Candidates, Extent, LongitudeAxis};
use projrs::{Coord, IoUnits, Operation, TransformError};
use serde::Deserialize;

const RUNS: &str = include_str!("../../../tests/data/models/operation_choice.json");
const POINT: Coord = Coord::from_xy(1.0, 1.0);

#[derive(Deserialize)]
struct Model {
    rules: BTreeSet<String>,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Case {
    only_best: bool,
    candidates: Vec<Facts>,
    tried: Vec<usize>,
    chosen: Option<usize>,
    rules: BTreeSet<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
#[expect(clippy::struct_excessive_bools, reason = "the facts of the model")]
struct Facts {
    covers: bool,
    accuracy: f64,
    area: f64,
    is_unnamed: bool,
    is_offshore: bool,
    is_priority: bool,
    is_usable: bool,
    needs_grid: bool,
    works: bool,
}

/// Writes down that it was called.
#[derive(Debug)]
struct Recorder {
    index: usize,
    works: bool,
    calls: Arc<Mutex<Vec<usize>>>,
}

impl Operation for Recorder {
    fn forward(&self, coord: Coord) -> Result<Coord, TransformError> {
        self.calls.lock().unwrap().push(self.index);
        if self.works {
            Ok(coord)
        } else {
            Err(TransformError::OutsideDomain)
        }
    }

    fn inverse(&self, coord: Coord) -> Result<Coord, TransformError> {
        self.forward(coord)
    }

    fn has_inverse(&self) -> bool {
        true
    }

    fn input_units(&self) -> IoUnits {
        IoUnits::Any
    }

    fn output_units(&self) -> IoUnits {
        IoUnits::Any
    }
}

fn extent(covers: bool) -> Extent {
    let start = if covers { 0.0 } else { 5.0 };
    Extent {
        min: [start; 2],
        max: [start + 2.0; 2],
        longitude: LongitudeAxis::None,
        to_degrees: None,
    }
}

/// The names that lead to the facts.
fn area_name(facts: &Facts) -> &'static str {
    match (facts.is_unnamed, facts.is_offshore) {
        (true, false) => "unknown",
        (false, true) => "Tunisia - offshore",
        (false, false) => "Tunisia",
        (true, true) => unreachable!("an area without a name is not offshore"),
    }
}

fn candidate(index: usize, facts: &Facts, calls: &Arc<Mutex<Vec<usize>>>) -> Candidate {
    let operation = Recorder {
        index,
        works: facts.works,
        calls: Arc::clone(calls),
    };
    Candidate {
        name: if facts.is_priority {
            "Inverse of GDA94 to WGS 84 (1)".to_owned()
        } else {
            format!("operation {index}")
        },
        operation: facts
            .is_usable
            .then(|| Arc::new(operation) as Arc<dyn Operation>),
        needs_grid: facts.needs_grid,
        accuracy: facts.accuracy,
        area_name: area_name(facts).to_owned(),
        area: facts.area,
        source: extent(facts.covers),
        target: extent(facts.covers),
    }
}

#[test]
fn choices_match_the_model() {
    let model: Model = serde_json::from_str(RUNS).unwrap();
    let mut covered = BTreeSet::new();
    for (number, case) in model.cases.iter().enumerate() {
        for is_forward in [true, false] {
            let calls = Arc::new(Mutex::new(Vec::new()));
            let facts = case.candidates.iter().enumerate();
            let candidates = Candidates {
                list: facts
                    .map(|(index, facts)| candidate(index, facts, &calls))
                    .collect(),
                only_best: case.only_best,
            };
            let result = candidates.transform(is_forward, POINT);

            // The model says that the fallback is chosen even if it fails.
            let expected = case.chosen.filter(|index| case.candidates[*index].works);
            let used = result.ok().map(|(index, _)| index);
            assert_eq!(used, expected, "case {number}");
            // An operation that cannot be created is tried but not called.
            let mut expected_calls = case.tried.clone();
            expected_calls.retain(|index| case.candidates[*index].is_usable);
            if case.chosen != case.tried.last().copied() || expected.is_none() {
                expected_calls.extend(case.chosen);
            }
            assert_eq!(*calls.lock().unwrap(), expected_calls, "case {number}");
        }
        covered.extend(case.rules.iter().cloned());
    }
    assert_eq!(covered, model.rules, "every rule of the model has a case");
}

#[test]
fn longitudes_can_have_other_turns() {
    let mut area = Extent {
        min: [170.0, -10.0],
        max: [180.0, 10.0],
        longitude: LongitudeAxis::First,
        to_degrees: None,
    };
    for longitude in [175.0, -185.0, 535.0] {
        assert!(area.contains(Coord::from_xy(longitude, 0.0)), "{longitude}");
        assert!(!area.contains(Coord::from_xy(longitude, 11.0)));
        assert!(!area.contains(Coord::from_xy(0.0, longitude)));
    }
    assert!(!area.contains(Coord::from_xy(-175.0, 0.0)));
    // Upstream does not normalize longitudes below -540°.
    assert!(!area.contains(Coord::from_xy(-545.0, 0.0)));
    assert!(!area.contains(Coord::NAN));

    area.longitude = LongitudeAxis::None;
    assert!(!area.contains(Coord::from_xy(-185.0, 0.0)));

    area.min.swap(0, 1);
    area.max.swap(0, 1);
    area.longitude = LongitudeAxis::Second;
    assert!(area.contains(Coord::from_xy(0.0, -185.0)));
}
