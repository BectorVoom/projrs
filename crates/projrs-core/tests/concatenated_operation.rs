// Upstream: PROJ/test/unit/test_operation.cpp

//! Operations that are chains of other operations.

#![allow(clippy::panic, clippy::unwrap_used)]

use std::sync::Arc;

use projrs_core::conversion::{
    ConcatenatedOperation, CoordinateOperation, OperationMethod, OperationParameter,
    OperationParameterValue, ParameterValue, Transformation,
};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::metadata::PositionalAccuracy;
use projrs_core::object::{Criterion, ObjectProperties};

fn step(source: GeodeticCrs, target: GeodeticCrs) -> CoordinateOperation {
    let named = ObjectProperties::new;
    let value = OperationParameterValue {
        parameter: OperationParameter::new(named("paramName")),
        value: ParameterValue::FileName("foo.bin".into()),
    };
    CoordinateOperation::Transformation(Transformation::new(
        named("transformationName"),
        Arc::new(Crs::Geodetic(source)),
        Arc::new(Crs::Geodetic(target)),
        OperationMethod::new(named("operationMethodName")),
        vec![value],
    ))
}

fn first() -> CoordinateOperation {
    step(GeodeticCrs::epsg_4326(), GeodeticCrs::epsg_4807())
}

fn second() -> CoordinateOperation {
    step(GeodeticCrs::epsg_4807(), GeodeticCrs::epsg_4979())
}

fn chain(name: &str, steps: Vec<CoordinateOperation>) -> ConcatenatedOperation {
    let accuracy = PositionalAccuracy::new("0.1");
    ConcatenatedOperation::new(ObjectProperties::new(name), steps, vec![accuracy]).unwrap()
}

fn crs_name(crs: Option<&Arc<Crs>>) -> &str {
    crs.unwrap().properties().name()
}

#[test]
fn a_chain_and_its_inverse() {
    let forward = CoordinateOperation::Concatenated(chain("name", vec![first(), second()]));
    assert_eq!(forward.accuracies().len(), 1);
    let inverse = forward.inverse().unwrap();
    assert_eq!(inverse.properties().name(), "Inverse of name");
    assert_eq!(
        crs_name(inverse.source_crs()),
        crs_name(forward.target_crs())
    );
    assert_eq!(
        crs_name(inverse.target_crs()),
        crs_name(forward.source_crs())
    );
    let CoordinateOperation::Concatenated(inverse) = inverse else {
        panic!("not a chain: {inverse:?}");
    };
    let names: Vec<_> = inverse
        .operations()
        .iter()
        .map(|step| step.properties().name().to_owned())
        .collect();
    assert_eq!(names, ["Inverse of transformationName"; 2]);
}

#[test]
fn chains_with_other_steps_differ() {
    let there = first();
    let back = there.inverse().unwrap();
    let is_same = |a: Vec<CoordinateOperation>, b: Vec<CoordinateOperation>| {
        let [a, b] = [a, b].map(|steps| CoordinateOperation::Concatenated(chain("", steps)));
        a.is_equivalent_to(&b, Criterion::Equivalent)
    };
    let round = vec![there.clone(), back.clone()];
    assert!(is_same(round.clone(), round.clone()));
    assert!(!is_same(round.clone(), vec![back.clone(), there.clone()]));
    assert!(!is_same(round, vec![there.clone(), back, there]));
}

#[test]
fn steps_must_fit_together() {
    let create = |steps| ConcatenatedOperation::new(ObjectProperties::new("name"), steps, vec![]);
    assert!(create(vec![first(), first()]).is_err());
    assert!(create(vec![first()]).is_err());
}

#[test]
fn a_computed_name_follows_the_steps() {
    let computed = chain("a + b", vec![first(), second()]).with_computed_name();
    let inverse = CoordinateOperation::Concatenated(computed)
        .inverse()
        .unwrap();
    assert_eq!(
        inverse.properties().name(),
        "Inverse of transformationName + Inverse of transformationName"
    );
}
