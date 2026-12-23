// Upstream: PROJ/test/unit/test_io.cpp

//! Upstream's tests for operations from WKT and PROJJSON.

#![allow(clippy::panic, clippy::unwrap_used)]

use std::sync::Arc;

use projrs_core::conversion::{
    ConcatenatedOperation, CoordinateOperation, OperationMethod, OperationParameter,
    OperationParameterValue, ParameterValue, Transformation,
};
use projrs_core::crs::{Crs, GeodeticCrs};
use projrs_core::metadata::{Identifier, PositionalAccuracy};
use projrs_core::object::ObjectProperties;
use projrs_core::proj_string::{ProjStringExport, ProjStringOptions};
use projrs_core::projjson::{ProjJsonObject, ProjJsonOptions, ProjJsonReader};
use projrs_core::user_input::{UserInputReader, UserObject};
use projrs_core::wkt::{WktExport, WktObject, WktOptions, WktReader, WktVersion};

fn object(text: &str) -> WktObject {
    WktReader::new().read(text).unwrap().value
}

#[track_caller]
fn chain(text: &str) -> ConcatenatedOperation {
    match object(text) {
        WktObject::ConcatenatedOperation(chain) => chain,
        other => panic!("{other:?}"),
    }
}

fn wkt(object: &impl WktExport) -> String {
    object
        .to_wkt(&WktOptions::new(WktVersion::Wkt2_2019))
        .unwrap()
}

fn proj(operation: &ConcatenatedOperation) -> String {
    CoordinateOperation::Concatenated(operation.clone())
        .to_proj_string(&ProjStringOptions::new())
        .unwrap()
}

fn step(name: &str, source: GeodeticCrs, target: GeodeticCrs) -> Transformation {
    let named = ObjectProperties::new;
    let value = OperationParameterValue {
        parameter: OperationParameter::new(named("paramName")),
        value: ParameterValue::FileName("foo.bin".into()),
    };
    Transformation::new(
        named(name),
        Arc::new(Crs::Geodetic(source)),
        Arc::new(Crs::Geodetic(target)),
        OperationMethod::new(named("operationMethodName")),
        vec![value],
    )
}

fn first_step() -> Transformation {
    step(
        "transf_1",
        GeodeticCrs::epsg_4326(),
        GeodeticCrs::epsg_4807(),
    )
}

// Upstream: test_io.cpp wkt_parse.CONCATENATEDOPERATION
#[test]
fn a_written_chain_is_read_again() {
    let first = first_step();
    let second = step(
        "transf_2",
        GeodeticCrs::epsg_4807(),
        GeodeticCrs::epsg_4979(),
    );
    let properties = ObjectProperties::new("name")
        .with_id(Identifier::new("codeSpace", "code"))
        .with_remarks("my remarks");
    let steps = [first.clone(), second.clone()]
        .map(CoordinateOperation::Transformation)
        .to_vec();
    let accuracy = PositionalAccuracy::new("0.1");
    let input = ConcatenatedOperation::new(properties, steps, vec![accuracy]).unwrap();

    let read = chain(&wkt(&input));
    assert_eq!(read.properties().name(), "name");
    assert!(read.version().is_none());
    let [id] = read.properties().identifiers() else {
        panic!("not one identifier");
    };
    assert_eq!((id.code_space(), id.code()), (Some("codeSpace"), "code"));
    let [a, b] = read.operations() else {
        panic!("not two steps");
    };
    assert_eq!(a.properties().name(), "transf_1");
    assert_eq!(b.properties().name(), "transf_2");
    let name = |crs: &Arc<Crs>| crs.properties().name().to_owned();
    assert_eq!(name(read.source_crs()), name(first.source_crs()));
    assert_eq!(name(read.target_crs()), name(second.target_crs()));
}

// Upstream: test_io.cpp wkt_parse.invalid_CONCATENATEDOPERATION
#[test]
fn chains_that_cannot_be_read() {
    let refused = |text: &str| assert!(WktReader::new().read(text).is_err(), "{text}");
    // No step.
    refused("CONCATENATEDOPERATION[\"name\"]");

    let first = first_step();
    let (source, target) = (wkt(first.source_crs()), wkt(first.target_crs()));
    let text = |steps: String| {
        format!(
            "CONCATENATEDOPERATION[\"name\",\n    SOURCECRS[{source}],\n    \
             TARGETCRS[{target}],\n{steps}    ID[\"codeSpace\",\"code\"],\n    \
             REMARK[\"my remarks\"]]"
        )
    };
    // One single step.
    refused(&text(format!("    STEP[{}],\n", wkt(&first))));
    // Empty steps.
    refused(&text("    STEP[],\n    STEP[],\n".into()));
    // Steps that are no operations.
    refused(&text(format!("    STEP[{source}],\n    STEP[{source}],\n")));
}

// Upstream: test_io.cpp wkt_parse.CONCATENATEDOPERATION_with_conversion_and_conversion
#[test]
fn chain_of_two_conversions() {
    let text = include_str!("operation_texts/conversion_and_conversion.wkt");
    let read = chain(text);
    assert_eq!(
        proj(&read),
        "+proj=pipeline +step +inv +proj=utm +zone=31 +ellps=WGS84 \
         +step +proj=utm +zone=32 +ellps=WGS84"
    );
    assert_eq!(wkt(&CoordinateOperation::Concatenated(read)), text);
}

// Upstream: test_io.cpp wkt_parse.CONCATENATEDOPERATION_with_conversion_coordinateoperation_conversion
#[test]
fn chain_with_a_transformation_between_conversions() {
    let text = include_str!("operation_texts/conversion_operation_conversion.wkt");
    let read = chain(text);
    assert_eq!(read.version(), Some("my version"));
    assert_eq!(
        proj(&read),
        "+proj=pipeline +step +inv +proj=utm +zone=11 +ellps=clrk66 \
         +step +proj=hgridshift +grids=conus +step +proj=utm \
         +zone=11 +ellps=WGS84"
    );
    assert_eq!(wkt(&CoordinateOperation::Concatenated(read)), text);
}

// Upstream: test_io.cpp wkt_parse.CONCATENATEDOPERATION_with_conversion_coordinateoperation_to_inverse_conversion
#[test]
fn chain_with_a_transformation_used_backwards() {
    let read = chain(include_str!(
        "operation_texts/conversion_operation_inverse.wkt"
    ));
    assert_eq!(
        proj(&read),
        "+proj=pipeline +step +inv +proj=utm +zone=11 +ellps=WGS84 \
         +step +inv +proj=hgridshift +grids=conus +step \
         +proj=utm +zone=11 +ellps=clrk66"
    );
}

// Upstream: test_io.cpp wkt_parse.CONCATENATEDOPERATION_with_inverse_conversion_of_compound
#[test]
fn chain_from_a_compound_crs() {
    let read = chain(include_str!(
        "operation_texts/inverse_conversion_of_compound.wkt"
    ));
    assert_eq!(
        proj(&read),
        "+proj=pipeline \
         +step +inv +proj=sterea +lat_0=52.1561605555556 \
         +lon_0=5.38763888888889 +k=0.9999079 +x_0=155000 +y_0=463000 \
         +ellps=bessel \
         +step +proj=hgridshift +grids=nl_nsgi_rdtrans2018.tif \
         +step +proj=vgridshift +grids=nl_nsgi_nlgeo2018.tif \
         +multiplier=1 \
         +step +proj=unitconvert +xy_in=rad +xy_out=deg \
         +step +proj=axisswap +order=2,1"
    );
}

// Upstream: test_io.cpp wkt_parse.conversion_proj_based
#[test]
fn conversion_that_a_proj_string_describes() {
    let text = "CONVERSION[\"PROJ-based coordinate operation\",\n    \
                METHOD[\"PROJ-based operation method: +proj=merc\"]]";
    let WktObject::Conversion(conversion) = object(text) else {
        panic!("not a conversion");
    };
    let written = conversion
        .to_proj_string(&ProjStringOptions::new())
        .unwrap();
    assert_eq!(written, "+proj=merc");
}

// Upstream: test_io.cpp json_import.concatenated_operation
#[test]
fn chain_as_projjson() {
    let text = include_str!("operation_texts/concatenated.json");
    let ProjJsonObject::ConcatenatedOperation(read) =
        ProjJsonReader::new().read(text).unwrap().value
    else {
        panic!("not a chain");
    };
    let written = CoordinateOperation::Concatenated(read)
        .to_projjson(&ProjJsonOptions::new().with_schema("foo"))
        .unwrap();
    assert_eq!(written, text);
}

#[test]
fn chains_in_user_input_and_bad_steps() {
    let text = include_str!("operation_texts/concatenated.json");
    let read = UserInputReader::new().read(text).unwrap();
    assert!(
        matches!(
            read,
            UserObject::Operation(CoordinateOperation::Concatenated(_))
        ),
        "{read:?}"
    );
    // A step that is no operation.
    let bad = text.replacen("\"type\": \"Conversion\"", "\"type\": \"Axis\"", 3);
    assert!(ProjJsonReader::new().read(&bad).is_err());

    // A chain is only in WKT 2 of 2019.
    let read = CoordinateOperation::Concatenated(chain(include_str!(
        "operation_texts/conversion_and_conversion.wkt"
    )));
    for version in [WktVersion::Wkt2_2015, WktVersion::Wkt1Gdal] {
        assert!(read.to_wkt(&WktOptions::new(version)).is_err());
    }
}
