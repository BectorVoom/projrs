// Upstream: PROJ/src/iso19111/io.cpp

//! Reads objects from PROJJSON.

mod crs;
mod datum;
mod member;
mod operation;

use serde_json::Value;

use crate::conversion::{Conversion, Transformation};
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
}

/// Reads PROJJSON.
#[derive(Clone, Debug, Default)]
pub struct ProjJsonReader {}

impl ProjJsonReader {
    /// Creates a reader.
    #[must_use]
    pub const fn new() -> Self {
        Self {}
    }

    /// Reads an object.
    ///
    /// # Errors
    /// Returns an error if the text is not JSON, or if it does not describe a
    /// possible object. Only the first kind of error has a position in the text.
    pub fn read(&self, text: &str) -> Result<Outcome<ProjJsonObject>, ParseError> {
        let json: Value = serde_json::from_str(text).map_err(|problem| {
            let position = byte_position(text, problem.line(), problem.column());
            ParseError::new(TextFormat::ProjJson, position, ParseErrorKind::InvalidJson)
        })?;
        let json = json
            .as_object()
            .ok_or_else(|| error(ParseErrorKind::UnexpectedContent))?;
        let mut state = State {
            warnings: Vec::new(),
        };
        let value = state.object(json)?;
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

struct State {
    warnings: Vec<ParseError>,
}

impl State {
    fn object(&mut self, json: &Object) -> Read<ProjJsonObject> {
        let kind = text(json, "type")?;
        if let Some(crs) = self.crs_of_kind(json, kind)? {
            return Ok(ProjJsonObject::Crs(crs));
        }
        if let Some(datum) = datum::datum_of_kind(json, kind, None)? {
            return Ok(ProjJsonObject::Datum(datum));
        }
        Ok(match kind {
            "DatumEnsemble" => ProjJsonObject::DatumEnsemble(datum::ensemble(json)?),
            "Ellipsoid" => ProjJsonObject::Ellipsoid(datum::ellipsoid(json)?),
            "PrimeMeridian" => ProjJsonObject::PrimeMeridian(datum::prime_meridian(json)?),
            "CoordinateSystem" => ProjJsonObject::CoordinateSystem(self.coordinate_system(json)?),
            "Axis" => ProjJsonObject::Axis(datum::axis(json)?),
            "Conversion" => ProjJsonObject::Conversion(operation::conversion(json)?),
            "Transformation" => ProjJsonObject::Transformation(self.transformation(json)?),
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
