// Upstream: PROJ/test/unit/test_factory.cpp

//! Parts of operations, for the tests.

#![allow(dead_code, clippy::panic)]

use projrs_core::conversion::{
    ConcatenatedOperation, Conversion, CoordinateOperation, ParameterValue, Transformation,
};
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::wkt::{WktExport, WktOptions, WktVersion};
use projrs_db::object_builder::ObjectCatalog;

use crate::proj_db::Rows;

pub fn build(catalog: &ObjectCatalog<Rows>, code: &str) -> CoordinateOperation {
    catalog.coordinate_operation("EPSG", code, false).unwrap()
}

#[track_caller]
pub fn transformation(operation: CoordinateOperation) -> Transformation {
    match operation {
        CoordinateOperation::Transformation(transformation) => transformation,
        other => panic!("{other:?}"),
    }
}

#[track_caller]
pub fn concatenated(operation: CoordinateOperation) -> ConcatenatedOperation {
    match operation {
        CoordinateOperation::Concatenated(concatenated) => concatenated,
        other => panic!("{other:?}"),
    }
}

#[track_caller]
pub fn conversion(operation: &CoordinateOperation) -> &Conversion {
    match operation {
        CoordinateOperation::Conversion(conversion) => conversion.conversion(),
        other => panic!("{other:?}"),
    }
}

pub fn proj_string(operation: &CoordinateOperation) -> String {
    operation.to_proj_string(&ProjStringOptions::new()).unwrap()
}

pub fn wkt(transformation: &Transformation) -> String {
    transformation
        .to_wkt(&WktOptions::new(WktVersion::Wkt2_2019))
        .unwrap()
}

/// The values of the parameters with these codes, in the given units.
pub fn numbers(transformation: &Transformation, codes: &[i32]) -> Vec<f64> {
    codes
        .iter()
        .map(|code| match transformation.value(*code) {
            Some(ParameterValue::Measure(measure)) => measure.value(),
            other => panic!("{code}: {other:?}"),
        })
        .collect()
}

pub fn file(transformation: &Transformation, code: i32) -> &str {
    match transformation.value(code) {
        Some(ParameterValue::FileName(name)) => name,
        other => panic!("{code}: {other:?}"),
    }
}
