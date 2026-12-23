// Upstream: PROJ/src/iso19111/io.cpp
// Upstream: PROJ/src/wkt_parser.cpp

//! The texts that upstream's WKT parser gives for what it finds wrong.

use super::{WktDialect, grammar};
use crate::{ParseError, ParseErrorKind};

/// Upstream's text for a warning that a [`super::WktReader`] found in `text`.
///
/// A kind that upstream has no text for is described as the error itself does.
/// Returns `None` for what upstream does not warn about.
#[must_use]
pub fn upstream_warning(text: &str, problem: &ParseError) -> Option<String> {
    let rest = text.get(problem.position()..).unwrap_or_default();
    let end = rest
        .find(|letter: char| !letter.is_ascii_alphanumeric() && letter != '_')
        .unwrap_or(rest.len());
    let node = rest.get(..end).unwrap_or_default();
    Some(match problem.kind() {
        // Upstream's grammar check reports this.
        ParseErrorKind::TrailingText => return None,
        ParseErrorKind::MissingNode { keyword } => format!("{node} should have a {keyword} node"),
        ParseErrorKind::NotEnoughChildren => format!("not enough children in {node} node"),
        ParseErrorKind::InvalidNumber if rest.starts_with("\"inf\"") => {
            "Inverse flattening = \"inf\" is not conformant, but understood".to_owned()
        }
        ParseErrorKind::InvalidValue if rest.to_ascii_uppercase().starts_with("UNKNOWN") => {
            "UNKNOWN is not a valid direction name.".to_owned()
        }
        ParseErrorKind::MissingUnit => {
            let is_angular = ["GEOGCS", "GEOGCRS", "GEOGRAPHICCRS"]
                .iter()
                .any(|name| node.eq_ignore_ascii_case(name));
            let unit = if is_angular { "degree" } else { "metre" };
            format!("buildCS: missing UNIT in {node}. Assuming {unit}")
        }
        ParseErrorKind::DifferentAxisUnits => {
            "All axis of a CartesianCS must have the same unit".to_owned()
        }
        ParseErrorKind::IncompatibleIdentifier => "Coordinate system of GeographicCRS in the WKT \
             definition is different from the one of the authority. Unsetting the identifier to \
             avoid confusion"
            .to_owned(),
        ParseErrorKind::MissingScaleFactor => "The WKT string lacks a value for Scale factor at \
             natural origin. Default it to 1."
            .to_owned(),
        kind => kind.to_string(),
    })
}

/// Upstream's text for the error that made a [`super::WktReader`] refuse
/// `text`.
///
/// A kind that upstream has no text for is described by its own.
#[must_use]
pub fn upstream_error(text: &str, error: &ParseError) -> String {
    match error.kind() {
        ParseErrorKind::MissingUnit => "buildCS: missing UNIT".to_owned(),
        ParseErrorKind::MissingNode {
            keyword: "ENSEMBLE",
        } => "Missing DATUM or ENSEMBLE node".to_owned(),
        ParseErrorKind::NotEnoughChildren => {
            upstream_warning(text, error).unwrap_or_else(|| error.kind().to_string())
        }
        kind => kind.to_string(),
    }
}

/// Upstream's text for the first place where `text` does not follow the grammar
/// of its WKT version, or `None` if it does or is no WKT.
#[must_use]
pub fn upstream_grammar_error(text: &str) -> Option<String> {
    let version = match WktDialect::guess(text)? {
        WktDialect::Wkt1Gdal | WktDialect::Wkt1Esri => grammar::Version::One,
        WktDialect::Wkt2_2015 | WktDialect::Wkt2_2019 => grammar::Version::Two,
    };
    grammar::message(text, version)
}
