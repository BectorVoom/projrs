// Upstream: PROJ/src/iso19111/io.cpp

//! Reads objects from WKT.

mod catalog;
mod coordinate_metadata;
mod coordinate_system;
mod crs;
mod datum;
mod operation;
mod projection;
mod property;

use std::fmt;

use super::grammar;
use super::{WktDialect, WktNode};
use crate::catalog::NameCatalog;
use crate::catalog::lookup::Lookup;
use crate::conversion::{
    ConcatenatedOperation, Conversion, CoordinateOperation, ProjBasedOperation, Transformation,
};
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
    /// Coordinate metadata: a CRS with an epoch.
    CoordinateMetadata(crate::coordinate_metadata::CoordinateMetadata),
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
    /// A point motion: a transformation with the same source and target CRS.
    PointMotion(Transformation),
    /// Several operations, one after the other.
    ConcatenatedOperation(ConcatenatedOperation),
    /// A conversion used backwards. Its names start with `Inverse of`.
    InverseConversion(CoordinateOperation),
    /// A transformation whose method holds a PROJ string.
    ProjBased(ProjBasedOperation),
    /// An identifier.
    Identifier(Identifier),
}

/// An object with all that a reader that is not strict found wrong with the
/// text.
#[derive(Clone, Debug, PartialEq)]
pub struct ReadReport {
    /// The object.
    pub value: WktObject,
    /// The problems with the contents.
    pub warnings: Vec<ParseError>,
    /// The first place where the text does not follow the grammar of WKT.
    pub grammar_errors: Vec<ParseError>,
    /// What [`Conversion::validate_parameters`] says about the conversion of a
    /// projected or derived CRS, or about an operation.
    pub parameter_problems: Vec<String>,
}

/// Upstream's `pj_obj_create`: the radius is positive, and the squared
/// eccentricity is at least 0 and less than 1.
fn has_possible_ellipsoid(object: &WktObject) -> bool {
    let WktObject::Crs(crs) = object else {
        return true;
    };
    crs.geodetic_crs().is_none_or(|crs| {
        let ellipsoid = crs.ellipsoid();
        let e2 = ellipsoid.squared_eccentricity();
        ellipsoid.semi_major_axis().si_value() > 0.0 && (0.0..1.0).contains(&e2)
    })
}

/// Upstream adds these to the warnings of `proj_create_from_wkt`.
fn parameter_problems(object: &WktObject) -> Vec<String> {
    let conversion = match object {
        WktObject::Crs(crs) => match crs {
            Crs::Geodetic(crs) => crs.conversion(),
            Crs::Projected(crs) => Some(crs.conversion()),
            Crs::DerivedProjected(crs) => Some(crs.conversion()),
            Crs::Vertical(crs) => crs.conversion(),
            Crs::Temporal(crs) => crs.conversion(),
            Crs::Engineering(crs) => crs.conversion(),
            Crs::Parametric(crs) => crs.conversion(),
            Crs::Compound(_) | Crs::Bound(_) => None,
        },
        WktObject::Conversion(conversion) => return conversion.validate_parameters(),
        WktObject::InverseConversion(operation) => {
            return operation
                .as_conversion()
                .map_or_else(Vec::new, Conversion::validate_parameters);
        }
        WktObject::ProjBased(operation) => {
            return operation.as_conversion().validate_parameters();
        }
        WktObject::Transformation(operation) | WktObject::PointMotion(operation) => {
            return operation.validate_parameters();
        }
        _ => None,
    };
    conversion.map_or_else(Vec::new, |conversion| conversion.validate_parameters())
}

/// Reads WKT.
#[derive(Clone, Copy)]
pub struct WktReader<'a> {
    is_strict: bool,
    unsets_identifiers: bool,
    catalog: Option<&'a dyn NameCatalog>,
}

impl fmt::Debug for WktReader<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WktReader")
            .field("is_strict", &self.is_strict)
            .field("unsets_identifiers", &self.unsets_identifiers)
            .field("has_catalog", &self.catalog.is_some())
            .finish()
    }
}

impl Default for WktReader<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a> WktReader<'a> {
    /// Creates a strict reader without a catalog.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            is_strict: true,
            unsets_identifiers: true,
            catalog: None,
        }
    }

    /// Sets the catalog that gives official names, and definitions that a text
    /// leaves out.
    #[must_use]
    pub const fn with_catalog(mut self, catalog: &'a dyn NameCatalog) -> Self {
        self.catalog = Some(catalog);
        self
    }

    /// Sets whether an identifier is removed from a geographic CRS whose axes
    /// or units differ from those of the catalog. The default is `true`, as in
    /// upstream's `setUnsetIdentifiersIfIncompatibleDef`.
    #[must_use]
    pub const fn with_unset_identifiers(mut self, unsets_identifiers: bool) -> Self {
        self.unsets_identifiers = unsets_identifiers;
        self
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
    /// it does not describe a possible object. A strict reader also refuses a
    /// text that does not follow the grammar of WKT.
    pub fn read(&self, text: &str) -> Result<Outcome<WktObject>, ParseError> {
        let ReadReport {
            value, warnings, ..
        } = self.report_without_parameters(text, self.is_strict)?;
        Ok(Outcome { value, warnings })
    }

    /// As [`Self::read`], and also tells where the text does not follow the
    /// grammar and which parameters are wrong, as upstream's
    /// `proj_create_from_wkt` does.
    ///
    /// # Errors
    /// As [`Self::read`]. A CRS whose ellipsoid cannot be calculated with is an
    /// error too.
    pub fn read_with_report(&self, text: &str) -> Result<ReadReport, ParseError> {
        let mut report = self.report_without_parameters(text, true)?;
        // Upstream's C function refuses a CRS that it cannot calculate with.
        if !has_possible_ellipsoid(&report.value) {
            return Err(ParseError::wkt(0, ParseErrorKind::InvalidValue));
        }
        report.parameter_problems = parameter_problems(&report.value);
        Ok(report)
    }

    /// Only a strict reader and a report need the grammar check.
    fn report_without_parameters(
        &self,
        text: &str,
        checks_grammar: bool,
    ) -> Result<ReadReport, ParseError> {
        let dialect = WktDialect::guess(text);
        let is_esri_dialect = dialect == Some(WktDialect::Wkt1Esri);
        // Esri has no parameter with this name in projections that others use.
        let is_esri = is_esri_dialect && text.contains("PARAMETER[\"X_Scale\",");
        let lookup = self.catalog.map(Lookup::new);
        let mut state = State {
            lookup: lookup.as_ref(),
            unsets_identifiers: self.unsets_identifiers,
            is_strict: self.is_strict,
            warnings: Vec::new(),
            is_esri,
            may_be_esri: is_esri_dialect && !is_esri,
            towgs84: None,
            horizontal_grids: None,
            compound_geographic: None,
        };
        let value = state.document(text);
        let warnings = state.warnings;
        if lookup.and_then(Lookup::into_failure).is_some() {
            return Err(ParseError::wkt(0, ParseErrorKind::CatalogFailed));
        }
        let value = value?;
        // Upstream checks the grammar after it has made the object.
        let version = dialect.map(|dialect| match dialect {
            WktDialect::Wkt1Gdal | WktDialect::Wkt1Esri => grammar::Version::One,
            WktDialect::Wkt2_2015 | WktDialect::Wkt2_2019 => grammar::Version::Two,
        });
        let mut grammar_errors = Vec::new();
        if let Some(version) = version
            && checks_grammar
            && let Err(position) = grammar::check(text, version)
        {
            let problem = ParseError::wkt(position, ParseErrorKind::Grammar);
            if self.is_strict {
                return Err(problem);
            }
            grammar_errors.push(problem);
        }
        Ok(ReadReport {
            value,
            warnings,
            grammar_errors,
            parameter_problems: Vec::new(),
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
struct State<'a> {
    lookup: Option<&'a Lookup<'a>>,
    unsets_identifiers: bool,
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

impl State<'_> {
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
            let source = self.lookup.map(|lookup| lookup as _);
            let crs = CompoundCrs::new_or_3d(ObjectProperties::new(name), components, source);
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
        if node.value().eq_ignore_ascii_case("COORDINATEMETADATA") {
            return self
                .coordinate_metadata(node)
                .map(WktObject::CoordinateMetadata);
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
            "COORDINATEOPERATION" => {
                let operation = self.transformation(node)?;
                match checked(node, operation::proj_based(&operation))? {
                    Some(based) => WktObject::ProjBased(based),
                    None => WktObject::Transformation(operation),
                }
            }
            "POINTMOTIONOPERATION" => WktObject::PointMotion(self.point_motion(node)?),
            "CONCATENATEDOPERATION" => WktObject::ConcatenatedOperation(self.concatenated(node)?),
            "CONVERSION" => {
                let conversion =
                    self.conversion(node, &UnitOfMeasure::METRE, &UnitOfMeasure::DEGREE)?;
                let operation = CoordinateOperation::from_written_conversion(conversion);
                match checked(node, operation)? {
                    CoordinateOperation::Conversion(operation) => {
                        WktObject::Conversion(operation.conversion().clone())
                    }
                    inverse => WktObject::InverseConversion(inverse),
                }
            }
            "ID" | "AUTHORITY" => WktObject::Identifier(
                property::identifier(None, node, self.lookup)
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
