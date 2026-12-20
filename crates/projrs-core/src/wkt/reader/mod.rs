// Upstream: PROJ/src/iso19111/io.cpp

//! Reads objects from WKT.

mod coordinate_system;
mod crs;
mod datum;
mod operation;
mod projection;
mod property;

use super::{WktDialect, WktNode};
use crate::conversion::{Conversion, Transformation};
use crate::crs::{CompoundCrs, Crs, GeodeticCrs};
use crate::datum::{Datum, DatumEnsemble, EllipsoidDefinition};
use crate::metadata::Identifier;
use crate::number_format::parse_number;
use crate::object::ObjectProperties;
use crate::unit::UnitOfMeasure;
use crate::{CoreError, Outcome, ParseError, ParseErrorKind};

type Read<T> = Result<T, ParseError>;

/// An object that was read from WKT.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[allow(clippy::large_enum_variant)] // There are never many of these at a time.
pub enum WktObject {
    /// A CRS.
    Crs(Crs),
    /// A datum.
    Datum(Datum),
    /// A datum ensemble.
    DatumEnsemble(DatumEnsemble),
    /// An ellipsoid.
    Ellipsoid(EllipsoidDefinition),
    /// A conversion.
    Conversion(Conversion),
    /// A transformation.
    Transformation(Transformation),
    /// An identifier.
    Identifier(Identifier),
}

/// Reads WKT.
#[derive(Clone, Debug)]
pub struct WktReader {
    is_strict: bool,
}

impl Default for WktReader {
    fn default() -> Self {
        Self { is_strict: true }
    }
}

impl WktReader {
    /// Creates a strict reader.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets whether small problems are errors. Otherwise they become warnings.
    /// The default is `true`.
    #[must_use]
    pub const fn with_strict(mut self, is_strict: bool) -> Self {
        self.is_strict = is_strict;
        self
    }

    /// Reads an object.
    ///
    /// # Errors
    /// Returns an error with the place in the text if the text is not WKT, or if
    /// it does not describe a possible object.
    pub fn read(&self, text: &str) -> Result<Outcome<WktObject>, ParseError> {
        let is_esri_dialect = WktDialect::guess(text) == Some(WktDialect::Wkt1Esri);
        // Esri has no parameter with this name in projections that others use.
        let is_esri = is_esri_dialect && text.contains("PARAMETER[\"X_Scale\",");
        let mut state = State {
            is_strict: self.is_strict,
            warnings: Vec::new(),
            is_esri,
            may_be_esri: is_esri_dialect && !is_esri,
            towgs84: None,
            horizontal_grids: None,
            compound_geographic: None,
        };
        let value = state.document(text)?;
        Ok(Outcome {
            value,
            warnings: state.warnings,
        })
    }

    /// Reads a CRS.
    ///
    /// # Errors
    /// As [`Self::read`]. Other objects are an error too.
    pub fn read_crs(&self, text: &str) -> Result<Outcome<Crs>, ParseError> {
        let Outcome { value, warnings } = self.read(text)?;
        match value {
            WktObject::Crs(value) => Ok(Outcome { value, warnings }),
            _ => Err(ParseError::wkt(0, ParseErrorKind::UnexpectedContent)),
        }
    }
}

/// What is known about the text while it is read.
struct State {
    is_strict: bool,
    warnings: Vec<ParseError>,
    /// The text comes from Esri software.
    is_esri: bool,
    /// The text may come from Esri software.
    may_be_esri: bool,
    /// The values of `TOWGS84`, until the CRS around them is complete.
    towgs84: Option<[f64; 7]>,
    /// The horizontal grids, until the CRS around them is complete.
    horizontal_grids: Option<String>,
    /// The first geographic CRS of the compound CRS that is being read.
    compound_geographic: Option<GeodeticCrs>,
}

impl State {
    fn document(&mut self, text: &str) -> Read<WktObject> {
        let (root, end) = WktNode::parse_at(text, 0)?;
        // Two nodes of WKT 1 may belong together without a common node.
        let next = text.get(end..).and_then(|rest| {
            let rest = rest.trim_ascii_start().strip_prefix(',')?;
            let rest = rest.trim_ascii_start();
            Some((rest, text.len() - rest.len()))
        });
        let second = |keyword: &str| {
            next.filter(|(rest, _)| {
                rest.get(..keyword.len())
                    .is_some_and(|start| start.eq_ignore_ascii_case(keyword))
            })
            .map(|(_, start)| WktNode::parse_at(text, start).map(|(node, _)| node))
            .transpose()
        };
        if root.is_one_of(&["DATUM", "GEODETICDATUM", "TRF"]) {
            let meridian = match second("PRIMEM")? {
                Some(node) => Some(self.prime_meridian(&node, &UnitOfMeasure::DEGREE)?),
                None => None,
            };
            let datum = self.geodetic_datum(&root, meridian.as_ref(), None)?;
            if meridian.is_none() {
                self.check_end(text, end)?;
            }
            return Ok(WktObject::Datum(Datum::Geodetic(datum)));
        }
        if root.is_one_of(&["GEOGCS", "PROJCS"])
            && let Some(node) = second("VERTCS")?
            && let Some(horizontal) = self.crs(&root)?
        {
            let vertical = self.vertical_crs(&node)?;
            let name = format!(
                "{} + {}",
                horizontal.properties().name(),
                vertical.properties().name()
            );
            let components = vec![horizontal.into(), vertical.into()];
            let crs = CompoundCrs::new_or_3d(ObjectProperties::new(name), components, None);
            return checked(&root, crs).map(WktObject::Crs);
        }
        let object = self.object(&root)?;
        self.check_end(text, end)?;
        Ok(object)
    }

    /// Reports text after the object.
    fn check_end(&mut self, text: &str, end: usize) -> Read<()> {
        let rest = text.get(end..).unwrap_or_default();
        if rest.trim_ascii().is_empty() {
            return Ok(());
        }
        self.report(ParseError::wkt(end, ParseErrorKind::TrailingText))
    }

    fn object(&mut self, node: &WktNode) -> Read<WktObject> {
        if let Some(crs) = self.crs(node)? {
            return Ok(WktObject::Crs(crs));
        }
        let keyword = node.value().to_ascii_uppercase();
        Ok(match keyword.as_str() {
            "ENSEMBLE" => {
                let is_geodetic = node.child("ELLIPSOID").is_some();
                WktObject::DatumEnsemble(self.ensemble(node, None, is_geodetic)?)
            }
            "VDATUM" | "VERT_DATUM" | "VERTICALDATUM" | "VRF" => {
                WktObject::Datum(Datum::Vertical(self.vertical_datum(node, None)?))
            }
            "TDATUM" | "TIMEDATUM" => WktObject::Datum(Datum::Temporal(self.temporal_datum(node)?)),
            "EDATUM" | "ENGINEERINGDATUM" => {
                WktObject::Datum(Datum::Engineering(self.engineering_datum(node)?))
            }
            "PDATUM" | "PARAMETRICDATUM" => {
                WktObject::Datum(Datum::Parametric(self.parametric_datum(node)?))
            }
            "ELLIPSOID" | "SPHEROID" => WktObject::Ellipsoid(self.ellipsoid(node)?),
            "COORDINATEOPERATION" => WktObject::Transformation(self.transformation(node)?),
            "CONVERSION" => WktObject::Conversion(self.conversion(
                node,
                &UnitOfMeasure::METRE,
                &UnitOfMeasure::DEGREE,
            )?),
            "ID" | "AUTHORITY" => WktObject::Identifier(
                property::identifier(None, node)
                    .ok_or_else(|| error(node, ParseErrorKind::NotEnoughChildren))?,
            ),
            _ => return Err(error(node, ParseErrorKind::UnknownKeyword)),
        })
    }

    /// Reports a problem that only a strict reader refuses.
    fn warn(&mut self, node: &WktNode, kind: ParseErrorKind) -> Read<()> {
        self.report(error(node, kind))
    }

    fn report(&mut self, problem: ParseError) -> Read<()> {
        if self.is_strict {
            return Err(problem);
        }
        self.warnings.push(problem);
        Ok(())
    }
}

const fn error(node: &WktNode, kind: ParseErrorKind) -> ParseError {
    ParseError::wkt(node.position(), kind)
}

/// Adds the place in the text to an error of the object model.
fn checked<T>(node: &WktNode, result: Result<T, CoreError>) -> Read<T> {
    result.map_err(|problem| error(node, ParseErrorKind::Object(problem)))
}

fn number(node: &WktNode) -> Read<f64> {
    parse_number(node.value()).ok_or_else(|| error(node, ParseErrorKind::InvalidNumber))
}

/// The first of some children, which must exist.
fn required<'a>(node: &'a WktNode, keywords: &[&'static str]) -> Read<&'a WktNode> {
    node.child_of(keywords).ok_or_else(|| {
        let keyword = keywords.first().copied().unwrap_or_default();
        error(node, ParseErrorKind::MissingNode { keyword })
    })
}

/// The only child of a node, or `None` if there is not exactly one.
fn only_child(node: &WktNode) -> Option<&WktNode> {
    match node.children() {
        [child] => Some(child),
        _ => None,
    }
}

/// The text of the only child of a child.
fn child_text<'a>(node: &'a WktNode, keyword: &str) -> Option<&'a str> {
    Some(only_child(node.child(keyword)?)?.text())
}

/// The value of a node such as `EXTENSION["PROJ4","..."]`.
fn extension<'a>(node: &'a WktNode, name: &str) -> Option<&'a str> {
    match node.child("EXTENSION")?.children() {
        [key, value] if key.text().eq_ignore_ascii_case(name) => Some(value.text()),
        _ => None,
    }
}
