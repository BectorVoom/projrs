// Upstream: PROJ/src/iso19111/io.cpp

//! Reads objects from PROJJSON.

mod catalog;
mod coordinate_metadata;
mod crs;
mod datum;
mod member;
mod operation;

use std::fmt;

use serde_json::Value;

use crate::catalog::NameCatalog;
use crate::catalog::lookup::Lookup;
use crate::conversion::{ConcatenatedOperation, Conversion, CoordinateOperation, Transformation};
use crate::coordinate_system::{Axis, CoordinateSystem};
use crate::crs::Crs;
use crate::datum::{Datum, DatumEnsemble, EllipsoidDefinition, PrimeMeridian};
use crate::{CoreError, Outcome, ParseError, ParseErrorKind, TextFormat};
use member::{Object, text};

type Read<T> = Result<T, ParseError>;

/// An object that was read from PROJJSON.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
#[allow(clippy::large_enum_variant)] // There are never many of these at a time.
pub enum ProjJsonObject {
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
    /// A prime meridian.
    PrimeMeridian(PrimeMeridian),
    /// A coordinate system.
    CoordinateSystem(CoordinateSystem),
    /// An axis.
    Axis(Axis),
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
}

/// Reads PROJJSON.
#[derive(Clone, Copy, Default)]
pub struct ProjJsonReader<'a> {
    catalog: Option<&'a dyn NameCatalog>,
}

impl fmt::Debug for ProjJsonReader<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProjJsonReader")
            .field("has_catalog", &self.catalog.is_some())
            .finish()
    }
}

impl<'a> ProjJsonReader<'a> {
    /// Creates a reader without a catalog.
    #[must_use]
    pub const fn new() -> Self {
        Self { catalog: None }
    }

    /// Sets the catalog that gives definitions that a text leaves out.
    #[must_use]
    pub const fn with_catalog(mut self, catalog: &'a dyn NameCatalog) -> Self {
        self.catalog = Some(catalog);
        self
    }

    /// Reads an object.
    ///
    /// # Errors
    /// Returns an error if the text is not JSON, or if it does not describe a
    /// possible object. Only the first kind of error has a position in the text.
    pub fn read(&self, text: &str) -> Result<Outcome<ProjJsonObject>, ParseError> {
        let mut json: Value = serde_json::from_str(text).map_err(|problem| {
            let position = byte_position(text, problem.line(), problem.column());
            ParseError::new(TextFormat::ProjJson, position, ParseErrorKind::InvalidJson)
        })?;
        let lookup = self.catalog.map(Lookup::new);
        if let Some(lookup) = &lookup {
            catalog::use_versioned_authorities(&mut json, lookup);
        }
        let json = json
            .as_object()
            .ok_or_else(|| error(ParseErrorKind::UnexpectedContent))?;
        let mut state = State {
            lookup: lookup.as_ref(),
            warnings: Vec::new(),
        };
        let value = state.object(json);
        let warnings = state.warnings;
        if lookup.and_then(Lookup::into_failure).is_some() {
            return Err(error(ParseErrorKind::CatalogFailed));
        }
        Ok(Outcome {
            value: value?,
            warnings,
        })
    }

    /// Reads a CRS.
    ///
    /// # Errors
    /// As [`Self::read`]. Other objects are an error too.
    pub fn read_crs(&self, text: &str) -> Result<Outcome<Crs>, ParseError> {
        let Outcome { value, warnings } = self.read(text)?;
        match value {
            ProjJsonObject::Crs(value) => Ok(Outcome { value, warnings }),
            _ => Err(error(ParseErrorKind::UnexpectedContent)),
        }
    }
}

/// The byte position of a line and column that both start at 1.
fn byte_position(text: &str, line: usize, column: usize) -> usize {
    let lines = text.split_inclusive('\n').take(line.saturating_sub(1));
    let start: usize = lines.map(str::len).sum();
    (start + column.saturating_sub(1)).min(text.len())
}

struct State<'a> {
    lookup: Option<&'a Lookup<'a>>,
    warnings: Vec<ParseError>,
}

impl State<'_> {
    fn object(&mut self, json: &Object) -> Read<ProjJsonObject> {
        let kind = text(json, "type")?;
        if kind == "CoordinateMetadata" {
            return self
                .coordinate_metadata(json)
                .map(ProjJsonObject::CoordinateMetadata);
        }
        if let Some(crs) = self.crs_of_kind(json, kind)? {
            return Ok(ProjJsonObject::Crs(crs));
        }
        if let Some(datum) = datum::datum_of_kind(json, kind, None, self.lookup)? {
            return Ok(ProjJsonObject::Datum(datum));
        }
        Ok(match kind {
            "DatumEnsemble" => ProjJsonObject::DatumEnsemble(datum::ensemble(json, self.lookup)?),
            "Ellipsoid" => ProjJsonObject::Ellipsoid(datum::ellipsoid(json, self.lookup)?),
            "PrimeMeridian" => ProjJsonObject::PrimeMeridian(datum::prime_meridian(json)?),
            "CoordinateSystem" => ProjJsonObject::CoordinateSystem(self.coordinate_system(json)?),
            "Axis" => ProjJsonObject::Axis(datum::axis(json)?),
            "Conversion" => {
                let conversion = operation::conversion(json, self.lookup)?;
                let operation = CoordinateOperation::from_written_conversion(conversion);
                match checked(operation)? {
                    CoordinateOperation::Conversion(operation) => {
                        ProjJsonObject::Conversion(operation.conversion().clone())
                    }
                    inverse => ProjJsonObject::InverseConversion(inverse),
                }
            }
            "Transformation" => ProjJsonObject::Transformation(self.transformation(json)?),
            "PointMotionOperation" => ProjJsonObject::PointMotion(self.point_motion(json)?),
            "ConcatenatedOperation" => {
                ProjJsonObject::ConcatenatedOperation(self.concatenated(json)?)
            }
            _ => return Err(error(ParseErrorKind::UnknownType)),
        })
    }
}

/// An error about the contents. `serde_json` does not tell where they are.
const fn error(kind: ParseErrorKind) -> ParseError {
    ParseError::new(TextFormat::ProjJson, 0, kind)
}

/// Changes an error of the object model.
fn checked<T>(result: Result<T, CoreError>) -> Read<T> {
    result.map_err(|problem| error(ParseErrorKind::Object(problem)))
}
