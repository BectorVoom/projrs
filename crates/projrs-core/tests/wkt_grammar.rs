//! The second check of a WKT text, and the problems of parameters.

#![allow(clippy::panic, clippy::unwrap_used)]

use projrs_core::ParseErrorKind;
use projrs_core::conversion::{
    Conversion, OperationMethod, OperationParameter, OperationParameterValue, ParameterValue,
};
use projrs_core::object::ObjectProperties;
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::wkt::{WktReader, upstream_error, upstream_grammar_error, upstream_warning};

const ELLIPSOID: &str = r#"ELLIPSOID["x",6378137,298"#;

/// Where the grammar refuses a text, if it does.
#[track_caller]
fn grammar_error(text: &str) -> Option<usize> {
    let report = WktReader::new()
        .with_strict(false)
        .read_with_report(text)
        .unwrap();
    assert_eq!(report.warnings, [], "{text}");
    let strict = WktReader::new().read(text);
    let position = report.grammar_errors.first().map(|error| {
        assert_eq!(error.kind(), ParseErrorKind::Grammar);
        assert_eq!(strict, Err(error.clone()), "{text}");
        error.position()
    });
    assert_eq!(strict.is_ok(), position.is_none(), "{text}");
    position
}

#[test]
fn the_order_and_number_of_nodes_matter_to_a_strict_reader() {
    assert_eq!(grammar_error(&format!("{ELLIPSOID}]")), None);
    let unit = r#"LENGTHUNIT["metre",1]"#;
    assert_eq!(grammar_error(&format!("{ELLIPSOID},{unit}]")), None);
    // Two units: the second one is where the text stops to fit.
    let text = format!("{ELLIPSOID},{unit},{unit}]");
    assert_eq!(grammar_error(&text), text.rfind("LENGTHUNIT"));
    // Text where a number belongs is not found before the grammar is checked.
    let text = format!(r#"{ELLIPSOID},ID["EPSG",7030],{unit}]"#);
    assert_eq!(grammar_error(&text), text.find("LENGTHUNIT"));
    // Keywords ignore case, and both kinds of brackets count.
    assert_eq!(grammar_error(r#"ellipsoid("x",6378137,298)"#), None);
}

#[test]
fn a_parameter_name_that_differs_is_a_problem() {
    let named = |name: &str| OperationParameterValue {
        parameter: OperationParameter::new(ObjectProperties::new(name)),
        value: ParameterValue::Measure(Measure::new(0.0, UnitOfMeasure::DEGREE)),
    };
    let conversion = Conversion::new(
        ObjectProperties::new("x"),
        OperationMethod::new(ObjectProperties::new("transverse mercator")),
        vec![
            named("latitude of natural origin"),
            named("Longitude of natural origin"),
            named("Scale factor at natural origin"),
            named("False easting"),
            named("False northing"),
            named("Other"),
        ],
    );
    assert_eq!(
        conversion.validate_parameters(),
        [
            "Method name transverse mercator is equivalent to official Transverse Mercator but not strictly equal",
            "Parameter name latitude of natural origin is equivalent to official Latitude of natural origin but not strictly equal",
            "Parameter Other found but not expected for this method",
        ]
    );
    let unknown = Conversion::new(
        ObjectProperties::new("x"),
        OperationMethod::new(ObjectProperties::new("no such method")),
        Vec::new(),
    );
    assert_eq!(
        unknown.validate_parameters(),
        ["Unknown method no such method"]
    );
}

// Upstream: PROJ/test/cli/test_projinfo.yaml, "Testing non compliant WKT1".
#[test]
fn problems_have_the_texts_of_upstream() {
    let text = r#"GEOGCS["WGS 84",DATUM["WGS_1984",SPHEROID["WGS 84",6378137,298.257223563]],UNIT["degree",0.0174532925199433]]"#;
    let report = WktReader::new()
        .with_strict(false)
        .read_with_report(text)
        .unwrap();
    let warnings: Vec<_> = report
        .warnings
        .iter()
        .filter_map(|problem| upstream_warning(text, problem))
        .collect();
    assert_eq!(warnings, ["GEOGCS should have a PRIMEM node"]);
    assert_eq!(
        upstream_grammar_error(text).unwrap(),
        concat!(
            "Parsing error : syntax error, unexpected UNIT, expecting PRIMEM. ",
            "Error occurred around:\n",
            "HEROID[\"WGS 84\",6378137,298.257223563]],UNIT[\"degree\",0.0174532925199433]]\n",
            "                                        ^"
        )
    );
}

#[test]
fn text_after_the_end_is_only_a_grammar_problem() {
    let text = r#"GEOGCS["a",DATUM["b",SPHEROID["c",6378137,298]],PRIMEM["g",0],UNIT["degree",0.0174532925199433]]]"#;
    let report = WktReader::new()
        .with_strict(false)
        .read_with_report(text)
        .unwrap();
    let warnings = report.warnings.iter();
    assert!(
        warnings
            .filter_map(|problem| upstream_warning(text, problem))
            .next()
            .is_none()
    );
    let message = upstream_grammar_error(text).unwrap();
    assert!(
        message
            .starts_with("Parsing error : syntax error, unexpected ']', expecting end of string. "),
        "{message}"
    );
}

#[test]
fn errors_have_the_texts_of_upstream() {
    for (text, expected) in [
        (
            r#"GEOGCS["a",DATUM["b",SPHEROID["c",6378137]],PRIMEM["g",0],UNIT["degree",0.0174532925199433]]"#,
            "not enough children in SPHEROID node",
        ),
        (
            r#"GEOGCS["a",SPHEROID["c",6378137,1]]"#,
            "Missing DATUM or ENSEMBLE node",
        ),
    ] {
        let error = WktReader::new()
            .with_strict(false)
            .read_with_report(text)
            .unwrap_err();
        assert_eq!(upstream_error(text, &error), expected);
    }
}
