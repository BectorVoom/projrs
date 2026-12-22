//! The second check of a WKT text, and the problems of parameters.

#![allow(clippy::panic, clippy::unwrap_used)]

use projrs_core::ParseErrorKind;
use projrs_core::conversion::{
    Conversion, OperationMethod, OperationParameter, OperationParameterValue, ParameterValue,
};
use projrs_core::object::ObjectProperties;
use projrs_core::unit::{Measure, UnitOfMeasure};
use projrs_core::wkt::WktReader;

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
