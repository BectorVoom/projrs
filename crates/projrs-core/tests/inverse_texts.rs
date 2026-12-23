// Upstream: PROJ/test/unit/test_operation.cpp

//! Upstream's tests for the WKT and PROJJSON of inverses.

#![allow(clippy::panic, clippy::unwrap_used)]

use std::sync::Arc;

use projrs_core::conversion::{
    Conversion, ConversionOperation, CoordinateOperation, HelmertConvention, OperationMethod,
    OperationParameter, OperationParameterValue, ParameterValue, ProjBasedOperation,
    TimeDependentHelmert, Transformation,
};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::metadata::{Identifier, PositionalAccuracy};
use projrs_core::object::{Criterion, ObjectProperties};
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::projjson::ProjJsonOptions;
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::user_input::{UserInputReader, UserObject};
use projrs_core::wkt::{WktExport, WktObject, WktOptions, WktReader, WktVersion};

fn ends() -> [Arc<Crs>; 2] {
    [GeodeticCrs::epsg_4269(), GeodeticCrs::epsg_4326()].map(|crs| Arc::new(Crs::Geodetic(crs)))
}

fn inverse_of(transformation: Transformation) -> CoordinateOperation {
    CoordinateOperation::Transformation(transformation)
        .inverse()
        .unwrap()
}

fn wkt(operation: &CoordinateOperation) -> String {
    operation
        .to_wkt(&WktOptions::new(WktVersion::Wkt2_2015))
        .unwrap()
}

fn proj(operation: &CoordinateOperation) -> String {
    operation.to_proj_string(&ProjStringOptions::new()).unwrap()
}

#[track_caller]
fn contains(text: &str, parts: &[&str]) {
    for part in parts {
        assert!(text.contains(part), "{part} not in {text}");
    }
}

fn helmert(convention: HelmertConvention, values: [f64; 7]) -> Transformation {
    let [source, target] = ends();
    let properties = ObjectProperties::new("");
    Transformation::helmert(properties, source, target, convention, &values).unwrap()
}

// The WKT that upstream checks for methods with 7 parameters.
#[test]
fn approximate_inverse_of_seven_parameters() {
    use HelmertConvention::{CoordinateFrame, PositionVector};
    for (convention, values, method, id, rotations) in [
        (
            PositionVector,
            [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
            "Position Vector transformation (geog2D domain)",
            "ID[\"EPSG\",9606]]",
            ["-4", "-5", "-6"],
        ),
        (
            CoordinateFrame,
            [1.0, 2.0, 3.0, -4.0, -5.0, -6.0, 7.0],
            "Coordinate Frame rotation (geog2D domain)",
            "ID[\"EPSG\",9607]]",
            ["4", "5", "6"],
        ),
    ] {
        let text = wkt(&inverse_of(helmert(convention, values)));
        let [x, y, z] = rotations;
        contains(
            &text,
            &[
                "Transformation from WGS 84 to NAD83 (approx. inversion)",
                method,
                id,
                "\"X-axis translation\",-1",
                "\"Y-axis translation\",-2",
                "\"Z-axis translation\",-3",
                &format!("\"X-axis rotation\",{x}"),
                &format!("\"Y-axis rotation\",{y}"),
                &format!("\"Z-axis rotation\",{z}"),
                "\"Scale difference\",-7",
            ],
        );
    }
}

// The WKT that upstream checks for methods with 15 parameters.
#[test]
fn approximate_inverse_of_fifteen_parameters() {
    use HelmertConvention::{CoordinateFrame, PositionVector};
    let parameters = TimeDependentHelmert {
        values: [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0],
        rates: [0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7],
        reference_epoch: 2018.5,
    };
    for (convention, method, id) in [
        (
            PositionVector,
            "Time-dependent Position Vector tfm (geog2D)",
            "ID[\"EPSG\",1054]]",
        ),
        (
            CoordinateFrame,
            "Time-dependent Coordinate Frame rotation (geog2D)",
            "ID[\"EPSG\",1057]]",
        ),
    ] {
        let [source, target] = ends();
        let properties = ObjectProperties::new("");
        let forward = Transformation::time_dependent_helmert(
            properties,
            source,
            target,
            convention,
            &parameters,
        );
        let text = wkt(&inverse_of(forward.unwrap()));
        contains(
            &text,
            &[
                "Transformation from WGS 84 to NAD83 (approx. inversion)",
                method,
                id,
                "\"X-axis translation\",-1",
                "\"Y-axis translation\",-2",
                "\"Z-axis translation\",-3",
                "\"X-axis rotation\",-4",
                "\"Y-axis rotation\",-5",
                "\"Z-axis rotation\",-6",
                "\"Scale difference\",-7",
                "\"Rate of change of X-axis translation\",-0.1",
                "\"Rate of change of Y-axis translation\",-0.2",
                "\"Rate of change of Z-axis translation\",-0.3",
                "\"Rate of change of X-axis rotation\",-0.4",
                "\"Rate of change of Y-axis rotation\",-0.5",
                "\"Rate of change of Z-axis rotation\",-0.6",
                "\"Rate of change of Scale difference\",-0.7",
                "\"Parameter reference epoch\",2018.5",
            ],
        );
    }
}

// Upstream: test_operation.cpp operation.transformation_inverse
#[test]
fn inverse_that_uses_the_same_values() {
    let named = ObjectProperties::new;
    let properties = named("my operation").with_id(Identifier::new("my codeSpace", "my code"));
    let [target, source] = ends();
    let value = OperationParameterValue {
        parameter: OperationParameter::new(named("paramName")),
        value: ParameterValue::FileName("foo.bin".into()),
    };
    let forward = Transformation::new(
        named("my transformation").with_id(Identifier::new("my codeSpace", "my code")),
        source,
        target,
        OperationMethod::new(properties),
        vec![value],
    )
    .with_accuracy(PositionalAccuracy::new("0.1"));
    let inverse = inverse_of(forward.clone());
    assert_eq!(
        inverse.inverse().unwrap(),
        CoordinateOperation::Transformation(forward)
    );
    assert_eq!(wkt(&inverse), include_str!("operation_texts/inverse.wkt"));
    let options = ProjStringOptions::new();
    assert!(inverse.to_proj_string(&options).is_err());
}

// Upstream: test_operation.cpp operation.transformation_inverse_helmert_json_export
#[test]
fn inverse_of_a_helmert_is_read_again() {
    let values = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
    let inverse = inverse_of(helmert(HelmertConvention::PositionVector, values));
    let json = inverse.to_projjson(&ProjJsonOptions::new()).unwrap();
    let strings =
        [json, wkt(&inverse)].map(|text| match UserInputReader::new().read(&text).unwrap() {
            UserObject::Transformation(read) => proj(&CoordinateOperation::Transformation(read)),
            other => panic!("{other:?}"),
        });
    assert_eq!(strings[0], strings[1]);
    let expected = "+proj=helmert +x=-1 +y=-2 +z=-3 +rx=-4 +ry=-5 +rz=-6 +s=-7 \
                    +convention=position_vector";
    contains(&strings[0], &[expected]);
}

// Upstream: test_operation.cpp operation.conversion_inverse
#[test]
fn inverse_conversion_is_read_as_an_inverse() {
    let degrees = |value| Measure::new(value, UnitOfMeasure::DEGREE);
    let metres = |value| Measure::new(value, UnitOfMeasure::METRE);
    let conversion = Conversion::transverse_mercator(
        ObjectProperties::new(""),
        degrees(1.0),
        degrees(2.0),
        Measure::new(3.0, UnitOfMeasure::SCALE_UNITY),
        metres(4.0),
        metres(5.0),
    )
    .unwrap();
    let forward = CoordinateOperation::Conversion(ConversionOperation::new(conversion));
    let inverse = forward.inverse().unwrap();
    assert_eq!(inverse.inverse().unwrap(), forward);
    assert!(inverse.is_equivalent_to(&inverse.clone(), Criterion::Strict));
    assert!(forward.is_equivalent_to(&forward.clone(), Criterion::Strict));
    let written = wkt(&inverse);
    assert_eq!(
        written,
        include_str!("operation_texts/inverse_conversion.wkt")
    );
    let expected = "+proj=pipeline +step +inv +proj=tmerc +lat_0=1 +lon_0=2 +k=3 +x_0=4 +y_0=5";
    assert_eq!(proj(&inverse), expected);

    let WktObject::InverseConversion(read) = WktReader::new().read(&written).unwrap().value else {
        panic!("not an inverse");
    };
    assert_eq!(wkt(&read), written);
    assert_eq!(proj(&read), expected);
    let json = read.to_projjson(&ProjJsonOptions::new()).unwrap();
    let UserObject::Operation(read) = UserInputReader::new().read(&json).unwrap() else {
        panic!("not an inverse");
    };
    assert_eq!(read.to_projjson(&ProjJsonOptions::new()).unwrap(), json);
    assert_eq!(proj(&read), expected);
}

// Upstream: projbasedoperation.cpp PROJBasedOperation::inverse
#[test]
fn inverse_of_a_proj_string_holds_the_inverted_string() {
    let [source, target] = ends();
    let properties = ObjectProperties::new("");
    let text = "+proj=pipeline +step +proj=utm +zone=31 +ellps=WGS84";
    let forward = ProjBasedOperation::new(properties, text, source, target).unwrap();
    let inverse = CoordinateOperation::ProjBased(forward).inverse().unwrap();
    let inverted = proj(&inverse);
    let written = wkt(&inverse);
    contains(
        &written,
        &[
            "COORDINATEOPERATION[\"Inverse of PROJ-based coordinate operation\"",
            &format!("METHOD[\"PROJ-based operation method: {inverted}\""),
        ],
    );
    let json = inverse.to_projjson(&ProjJsonOptions::new()).unwrap();
    contains(&json, &["\"type\": \"Transformation\"", &inverted]);
}
